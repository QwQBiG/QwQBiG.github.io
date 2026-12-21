//! A single modal borrows the wall's decoded images, including on a slow swipe.
mod navigation;

use crate::{animation, images, photos};
use js_sys::{Array, Object, Promise, Reflect};
use navigation::{Gesture, Pager, Request};
use std::{cell::Cell, rc::Rc};
use ui::{document, focus, listen, query, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Animation, Element, Event, HtmlDialogElement, HtmlElement, KeyboardEvent, MouseEvent,
    PointerEvent,
};

thread_local! {
    static PREVIEW: Option<Rc<Preview>> = Preview::find().map(Rc::new);
}

struct LoadingDelay {
    id: i32,
    _callback: Closure<dyn Fn()>,
}

impl Drop for LoadingDelay {
    fn drop(&mut self) {
        window().clear_timeout_with_handle(self.id);
    }
}

struct Preview {
    dialog: HtmlDialogElement,
    image: HtmlElement,
    number: Option<Element>,
    status: Element,
    retry: HtmlElement,
    opener: Cell<Option<usize>>,
    pager: Pager,
    shown: Cell<Option<Request>>,
    fade: Cell<Option<Animation>>,
    loading: Cell<Option<LoadingDelay>>,
    gesture: Cell<Gesture>,
}

// A larger responsive source can fail after the modal is already sharp.
// Restore the thumbnail and allow a retry without closing the current view.
pub(super) fn lost_candidate(index: usize) {
    PREVIEW.with(|preview| {
        let Some(view) = preview else { return };
        if !view.active()
            || !view.image.has_attribute("data-sharp")
            || view.shown.get().is_none_or(|r| r.index != index)
        {
            return;
        }
        if let Some(fade) = view.fade.take() {
            fade.cancel();
        }
        let _ = view.image.remove_attribute("data-sharp");
        view.underlay(index);
        if view.pager.pending().is_none() {
            view.notice("Full-size photo unavailable.", true);
        }
    });
}

pub fn install() {
    PREVIEW.with(|preview| {
        let Some(view) = preview else { return };
        for kind in [
            "click",
            "keydown",
            "pointerdown",
            "pointerup",
            "pointercancel",
            "cancel",
            "close",
        ] {
            let owner = view.clone();
            listen(&view.dialog, kind, move |event| owner.handle(kind, event));
        }
    });
}

/// Leave the ordinary image link active when a native modal isn't available.
pub fn open(index: usize) -> bool {
    PREVIEW.with(|preview| {
        let Some(view) = preview else { return false };
        if view.opener.get().is_some() || index >= photos().len() {
            return false;
        }
        view.opener.set(Some(index));
        view.details(index);
        if view.dialog.show_modal().is_err() {
            view.opener.take();
            return false;
        }
        view.select(index);
        true
    })
}

impl Preview {
    fn find() -> Option<Self> {
        let dialog: HtmlDialogElement = document()
            .query_selector("dialog.gallery-preview")
            .ok()??
            .dyn_into()
            .ok()?;
        if !Reflect::get(&dialog, &"showModal".into())
            .ok()?
            .is_function()
        {
            return None;
        }
        let part = |selector: &str| dialog.query_selector(selector).ok().flatten();
        Some(Self {
            image: part(".gallery-preview-image")?.dyn_into().ok()?,
            number: part("[data-photo-number]"),
            status: part("[data-photo-status]")?,
            retry: part("[data-photo-retry]")?.dyn_into().ok()?,
            dialog,
            opener: Cell::default(),
            pager: Pager::default(),
            shown: Cell::default(),
            fade: Cell::default(),
            loading: Cell::default(),
            gesture: Cell::default(),
        })
    }

    fn active(&self) -> bool {
        self.dialog.open() && !self.dialog.has_attribute("data-closing")
    }

    fn details(&self, index: usize) {
        if let Some(number) = &self.number {
            let next = (index + 1).to_string();
            if number.text_content().as_deref() == Some(next.as_str()) {
                return;
            }
            number.set_text_content(Some(&next));
        }
        let photo = &photos()[index];
        let alt = photo.thumb.alt();
        let _ = self.dialog.set_attribute(
            "aria-label",
            if alt.is_empty() {
                "Photo preview"
            } else {
                &alt
            },
        );
        let dimension = |attribute, fallback: u32| {
            photo
                .card
                .get_attribute(attribute)
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|&n| n > 0)
                .unwrap_or(fallback.max(1))
        };
        let w = dimension("data-preview-width", photo.thumb.natural_width());
        let h = dimension("data-preview-height", photo.thumb.natural_height());
        let style = self.image.style();
        let _ = style.set_property("aspect-ratio", &format!("{w} / {h}"));
        let _ = style.set_property("--preview-ratio", &format!("calc({w} / {h})"));
        let _ = style.set_property(
            "--preview-width",
            &format!("min(85vw, {w}px, 92vh * {w} / {h})"),
        );
        let _ = style.set_property(
            "--preview-compact-width",
            &format!("min(95vw, {w}px, 86vh * {w} / {h})"),
        );
    }

    fn cancel_pending(&self) {
        self.loading.take();
        if let Some(request) = self.pager.cancel() {
            images::release(request.index);
        }
    }

    fn notice(&self, message: &str, retry: bool) {
        if !retry && !self.retry.hidden() && focused(&self.retry) {
            focus(&self.image);
        }
        self.retry.set_hidden(!retry);
        self.status.set_text_content(Some(message));
    }

    fn select(self: &Rc<Self>, index: usize) {
        if !self.active() {
            return;
        }
        self.cancel_pending();
        let request = self.pager.select(index);
        self.notice("", false);
        if self.shown.get().is_some_and(|shown| shown.index == index) {
            let full = &photos()[index].full;
            if !full.complete() || full.has_attribute("data-decoded") {
                self.pager.cancel();
                return;
            }
            // Failed candidates must be on the wall before a retry starts.
            self.put_back();
        }
        images::promote(index);
        let view = self.clone();
        let callback = Closure::<dyn Fn()>::new(move || {
            if view.pager.pending() == Some(request) && view.active() {
                view.notice(&format!("Loading photo {}…", index + 1), false);
            }
        });
        if let Ok(id) = window().set_timeout_with_callback_and_timeout_and_arguments_0(
            callback.as_ref().unchecked_ref(),
            200,
        ) {
            self.loading.set(Some(LoadingDelay {
                id,
                _callback: callback,
            }));
        }

        let view = self.clone();
        spawn_local(async move {
            if view.pager.pending() != Some(request) || !view.active() {
                return;
            }
            let available = images::available(index).await;
            if !view.active() || !view.pager.complete(request) {
                return;
            }
            view.loading.take();
            if !available {
                images::release(index);
                view.notice(&format!("Photo {} couldn’t load.", index + 1), true);
                return;
            }
            view.notice("", false);
            view.details(index);
            view.put_back();
            view.shown.set(Some(request));
            view.display(request).await;
        });
    }

    fn underlay(&self, index: usize) {
        let photo = &photos()[index];
        if photo.thumb.complete() && photo.thumb.natural_width() > 0 {
            let src = photo.thumb.current_src();
            let _ = self
                .image
                .style()
                .set_property("background-image", &format!("url(\"{src}\")"));
        }
    }

    async fn display(&self, request: Request) {
        let photo = &photos()[request.index];
        let decoded = photo.full.has_attribute("data-decoded");
        let style = self.image.style();
        if decoded {
            let _ = self.image.set_attribute("data-sharp", "");
        } else {
            self.underlay(request.index);
        }
        let _ = self.image.append_child(&photo.full);
        if decoded {
            return;
        }

        let ready = images::full_ready(request.index).await;
        if self.shown.get() != Some(request) || !self.active() {
            return;
        }
        if !ready {
            if self.pager.current().index == request.index && self.pager.pending().is_none() {
                self.notice("Full-size photo unavailable.", true);
            }
            return;
        }
        // Keep the thumbnail under the entire fade, including transparent edges.
        let _ = self.image.set_attribute("data-sharp", "");
        if !query("(prefers-reduced-motion: reduce)").matches()
            && let Some(fade) = animation::animate(&photo.full, &opacity(0), &opacity(1))
            && let Ok(done) = fade.finished()
        {
            self.fade.set(Some(fade));
            let _ = JsFuture::from(done).await;
            if self.shown.get() != Some(request) || !self.image.has_attribute("data-sharp") {
                return;
            }
            self.fade.take();
        }
        let _ = style.remove_property("background-image");
    }

    fn put_back(&self) {
        let Some(request) = self.shown.take() else {
            return;
        };
        if let Some(fade) = self.fade.take() {
            fade.cancel();
        }
        let photo = &photos()[request.index];
        let _ = photo.holder.append_child(&photo.full);
        let _ = self.image.remove_attribute("data-sharp");
        let _ = self.image.style().remove_property("background-image");
        images::release(request.index);
    }

    fn dismiss(self: &Rc<Self>) {
        if !self.active() {
            return;
        }
        self.loading.take();
        let _ = self.dialog.set_attribute("data-closing", "");
        let finishes = Array::new();
        for animation in animation::animations(&self.dialog).iter() {
            if let Ok(done) = animation.unchecked_into::<Animation>().finished() {
                finishes.push(&done);
            }
        }
        if finishes.length() == 0 {
            self.dispose();
            return;
        }
        let view = self.clone();
        let request = self.pager.current();
        spawn_local(async move {
            let _ = JsFuture::from(Promise::all_settled(&finishes)).await;
            if view.pager.current() == request && view.dialog.has_attribute("data-closing") {
                view.dispose();
            }
        });
    }

    fn dispose(self: &Rc<Self>) {
        let Some(opener) = self.opener.take() else {
            return;
        };
        let index = self.shown.get().map_or(opener, |shown| shown.index);
        self.cancel_pending();
        self.put_back();
        self.gesture.set(Gesture::Idle);
        self.notice("", false);
        if self.dialog.open() {
            self.dialog.close();
        }
        let _ = self.dialog.remove_attribute("data-closing");
        let target = &photos()[index].card;
        focus(target);
        // A quick switch may reach a still-hidden card. Don't steal focus later.
        let source = &photos()[opener].card;
        if index != opener
            && focused(source)
            && let Some(entrance) = animation::entrance(target)
            && let Ok(done) = entrance.finished()
        {
            let request = self.pager.current();
            let view = self.clone();
            let stayed = Rc::new(Cell::new(true));
            let guard = stayed.clone();
            let blur = Closure::<dyn Fn()>::new(move || guard.set(false));
            let _ = source.add_event_listener_with_callback("blur", blur.as_ref().unchecked_ref());
            spawn_local(async move {
                let _ = JsFuture::from(done).await;
                let _ = source
                    .remove_event_listener_with_callback("blur", blur.as_ref().unchecked_ref());
                if stayed.get()
                    && view.pager.current() == request
                    && !view.dialog.open()
                    && target.is_connected()
                    && focused(source)
                {
                    focus(target);
                }
            });
        }
    }

    fn step(self: &Rc<Self>, forward: bool) {
        if let Some(index) = self.pager.current().adjacent(photos().len(), forward) {
            self.select(index);
        }
    }

    fn handle(self: &Rc<Self>, kind: &str, event: Event) {
        match kind {
            "close" if !self.dialog.open() => self.dispose(),
            "cancel" => {
                event.prevent_default();
                self.dismiss();
            }
            "keydown" => {
                let key: KeyboardEvent = event.unchecked_into();
                if key.alt_key() || key.ctrl_key() || key.meta_key() || key.shift_key() {
                    return;
                }
                if matches!(key.key().as_str(), "ArrowLeft" | "ArrowRight") {
                    key.prevent_default();
                    self.step(key.key() == "ArrowRight");
                }
            }
            "pointerdown" => {
                let p: PointerEvent = event.unchecked_into();
                let gesture = if p.is_primary()
                    && p.pointer_type() == "touch"
                    && target(&p).is_some_and(|el| !in_controls(&el))
                {
                    Gesture::Touch {
                        id: p.pointer_id(),
                        x: p.client_x(),
                        y: p.client_y(),
                    }
                } else {
                    Gesture::Idle
                };
                self.gesture.set(gesture);
            }
            "pointercancel" => self.gesture.set(Gesture::Idle),
            "pointerup" => {
                let p: PointerEvent = event.unchecked_into();
                let mut gesture = self.gesture.get();
                let page = gesture.release(p.pointer_id(), p.client_x(), p.client_y());
                self.gesture.set(gesture);
                if let Some(forward) = page {
                    self.step(forward);
                }
            }
            "click" => {
                if self
                    .gesture
                    .get()
                    .suppresses_click(event.unchecked_ref::<MouseEvent>().detail())
                {
                    return;
                }
                let Some(el) = target(&event) else {
                    return;
                };
                if el.has_attribute("data-photo-retry") {
                    self.select(self.pager.current().index);
                } else if let Ok(Some(button)) = el.closest("[data-photo-step]") {
                    self.step(button.get_attribute("data-photo-step").as_deref() == Some("1"));
                } else if el.has_attribute("data-photo-close") || !in_controls(&el) {
                    self.dismiss();
                }
            }
            _ => {}
        }
    }
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn in_controls(el: &Element) -> bool {
    matches!(
        el.closest(".gallery-preview-pager, .gallery-preview-notice"),
        Ok(Some(_))
    )
}

fn focused(el: &HtmlElement) -> bool {
    document()
        .active_element()
        .is_some_and(|active| active.is_same_node(Some(el)))
}

fn opacity(value: u8) -> Object {
    let frame = Object::new();
    let _ = Reflect::set(&frame, &"opacity".into(), &value.into());
    frame
}
