//! Two visible DOM slots. Never reuse the outgoing one while its opacity is changing.
use crate::dom::{document, listen, window};
use crate::wait;
use js_sys::Reflect;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Element, HtmlImageElement};

const EXPRESSIONS: [&str; 4] = ["Smile", "Happy", "Wink", "Shy"];
const FADE_MS: i32 = 220;

#[derive(Clone, Copy, Default)]
struct Cursor {
    requested: usize,
    failed: bool,
    revision: usize,
}

impl Cursor {
    fn advance(mut self, steps: usize) -> Self {
        if !self.failed {
            self.requested = (self.requested + steps) % EXPRESSIONS.len();
        }
        self.failed = false;
        self.revision = self.revision.wrapping_add(1);
        self
    }
}

/// Use the first server-rendered picture as the single source of responsive sizes,
/// filenames and formats. The browser chooses a candidate for the current screen.
struct Sources {
    sizes: String,
    avif: String,
    webp: String,
    fallback: String,
}

impl Sources {
    fn from_smile(image: &HtmlImageElement) -> Option<Self> {
        Some(Self {
            sizes: image.get_attribute("sizes")?,
            avif: image.previous_element_sibling()?.get_attribute("srcset")?,
            webp: image.get_attribute("srcset")?,
            fallback: image.get_attribute("src")?,
        })
    }

    fn apply(&self, image: &HtmlImageElement, index: usize) {
        let name = EXPRESSIONS[index].to_ascii_lowercase();
        // Populate <source> first so AVIF browsers needn't fetch a WebP fallback.
        if let Some(source) = image.previous_element_sibling() {
            let _ = source.set_attribute("sizes", &self.sizes);
            let _ = source.set_attribute("srcset", &self.avif.replace("smile", &name));
        }
        image.set_sizes(&self.sizes);
        image.set_srcset(&self.webp.replace("smile", &name));
        image.set_src(&self.fallback.replace("smile", &name));
    }
}

struct Portrait {
    root: Element,
    button: Element,
    hint: Element,
    status: Element,
    images: [HtmlImageElement; 2],
    sources: Sources,
    warm: [RefCell<Option<HtmlImageElement>>; EXPRESSIONS.len()],
    cursor: Cell<Cursor>,
    displayed: Cell<usize>,
    active: Cell<usize>,
    fading: Cell<bool>,
}

impl Portrait {
    fn find() -> Option<Self> {
        let root = document().query_selector("character-portrait").ok()??;
        let child = |selector| root.query_selector(selector).ok().flatten();
        let first = child("picture:first-of-type img")?.dyn_into().ok()?;
        let second = child("picture:last-of-type img")?.dyn_into().ok()?;
        Some(Self {
            button: child(".portrait-expression-button")?,
            hint: child(".portrait-expression-hint")?,
            status: child(".portrait-status")?,
            sources: Sources::from_smile(&first)?,
            images: [first, second],
            root,
            warm: Default::default(),
            cursor: Cell::default(),
            displayed: Cell::new(0),
            active: Cell::new(0),
            fading: Cell::new(false),
        })
    }

    // Keep decoded responsive images alive. A pointer approaching the button
    // promotes an existing download rather than making a second request.
    fn preload(self: &Rc<Self>, index: usize, urgent: bool) {
        if index == self.displayed.get() {
            return;
        }
        let slot = &self.warm[index];
        if let Some(image) = slot.borrow().as_ref() {
            if urgent {
                let _ = image.set_attribute("fetchpriority", "high");
            }
            return;
        }

        let doc = document();
        let (Ok(picture), Ok(source), Ok(image)) = (
            doc.create_element("picture"),
            doc.create_element("source"),
            HtmlImageElement::new(),
        ) else {
            return;
        };
        let _ = source.set_attribute("type", "image/avif");
        let _ = picture.append_child(&source);
        let _ = picture.append_child(&image);
        let _ = image.set_attribute("decoding", "async");
        let _ = image.set_attribute("fetchpriority", if urgent { "high" } else { "low" });
        self.sources.apply(&image, index);
        slot.replace(Some(image.clone()));
        let this = self.clone();
        spawn_local(async move {
            if !decoded(&image).await {
                this.warm[index].take();
                return;
            }
            // The first tap stays warm. Give the player and reader a head
            // start before downloading the two less likely expressions.
            // A tap bypasses this delay via prepare() and resumes the chain.
            if !urgent && index == 1 && this.cursor.get().revision == 0 {
                wait(1_000).await;
            }
            this.warm_next();
        });
    }

    fn warm_next(self: &Rc<Self>) {
        // A tap owns the incoming slot until the fade finishes. Its
        // completion will restart speculation from the new expression.
        if self.cursor.get().requested != self.displayed.get() || !crate::can_warm_home() {
            return;
        }
        // Decode one responsive candidate at a time, in tap order.
        for step in 1..EXPRESSIONS.len() {
            let index = self.cursor.get().advance(step).requested;
            if index == self.displayed.get() {
                continue;
            }
            let ready = self.warm[index]
                .borrow()
                .as_ref()
                .map(HtmlImageElement::complete);
            match ready {
                Some(true) => continue,
                Some(false) => return,
                None => return self.preload(index, false),
            }
        }
    }

    fn advance(self: &Rc<Self>, steps: usize) {
        let cursor = self.cursor.get().advance(steps);
        self.cursor.set(cursor);
        let _ = self.button.set_attribute("aria-busy", "true");
        if self.fading.get() {
            self.preload(cursor.requested, true);
        } else {
            self.prepare();
        }
    }

    fn prepare(self: &Rc<Self>) {
        let cursor = self.cursor.get();
        if cursor.requested == self.displayed.get() {
            self.announce(false);
            return;
        }
        let next = 1 - self.active.get();
        let image = &self.images[next];
        let _ = image.set_attribute("fetchpriority", "high");
        self.sources.apply(image, cursor.requested);
        let this = self.clone();
        spawn_local(async move {
            let incoming = &this.images[next];
            let loaded = decoded(incoming).await;
            // A newer click can replace a slow download in the hidden slot.
            if cursor.revision != this.cursor.get().revision || !this.root.is_connected() {
                return;
            }
            if !loaded {
                this.cursor.set(Cursor {
                    failed: true,
                    ..cursor
                });
                this.announce(true);
                return;
            }

            let outgoing = &this.images[this.active.replace(next)];
            incoming.set_alt("QwQBiG's character");
            outgoing.set_alt("");
            let _ = incoming.class_list().add_1("is-visible");
            let _ = outgoing.class_list().remove_1("is-visible");
            this.fading.set(true);
            let reduced = window()
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
                .is_some_and(|q| q.matches());
            if !reduced {
                wait(FADE_MS).await;
            }
            this.fading.set(false);
            this.displayed.set(cursor.requested);
            this.announce(false);
            if this.cursor.get().requested != cursor.requested {
                this.prepare();
            } else {
                this.warm_next();
            }
        });
    }

    fn announce(&self, failed: bool) {
        let index = self.displayed.get();
        let name = EXPRESSIONS[index];
        let busy = !failed && self.cursor.get().requested != index;
        let current = format!("Current expression: {name}");
        let (hint, action, status) = if failed {
            (
                "Tap to retry".into(),
                "Image unavailable. Try again",
                "Couldn’t load the next expression. Try again.",
            )
        } else {
            (
                format!("{name} · Tap again"),
                "Change expression",
                current.as_str(),
            )
        };
        let _ = self.root.set_attribute("data-expression", name);
        let _ = self
            .button
            .set_attribute("aria-busy", if busy { "true" } else { "false" });
        let _ = self.button.set_attribute("title", action);
        let _ = self
            .button
            .set_attribute("aria-label", &format!("{current}. {action}"));
        self.hint.set_text_content(Some(&hint));
        self.status.set_text_content(Some(status));
    }
}

async fn decoded(image: &HtmlImageElement) -> bool {
    if Reflect::has(image, &JsValue::from_str("decode")).unwrap_or(false) {
        return JsFuture::from(image.decode()).await.is_ok();
    }
    // Browsers without decode() still need to finish the request before swapping.
    while !image.complete() {
        wait(50).await;
    }
    image.natural_width() > 0
}

pub fn mount() -> Option<impl Fn() + Clone> {
    let portrait = Rc::new(Portrait::find()?);
    let active = portrait.clone();
    listen(&portrait.button, "click", move |_| active.advance(1));
    for event in ["pointerenter", "focus"] {
        let active = portrait.clone();
        listen(&portrait.button, event, move |ev| {
            if crate::preview_intent(&ev) && ui::can_prefetch(ui::Prefetch::Speculative) {
                active.preload(active.cursor.get().advance(1).requested, true);
            }
        });
    }
    let _ = portrait.root.set_attribute("data-ready", "true");
    // The home queue owns speculative work. A real interaction above
    // still starts or promotes the requested expression immediately.
    Some(move || portrait.warm_next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_clicks_wrap_and_failures_repeat() {
        let shy = Cursor::default().advance(3);
        assert_eq!(EXPRESSIONS[shy.requested], "Shy");
        let retry = Cursor {
            failed: true,
            ..shy
        }
        .advance(1);
        assert_eq!(retry.requested, shy.requested);
        assert_ne!(retry.revision, shy.revision);
        assert_eq!(retry.advance(1).requested, 0);
    }
}
