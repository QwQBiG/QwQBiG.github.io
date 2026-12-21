//! A single modal borrows the wall's decoded images, including on a slow swipe.
use crate::{drag, images, photos};
use js_sys::{Array, Object, Promise, Reflect};
use std::{cell::Cell, rc::Rc};
use ui::{document, listen, query, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Animation, Element, Event, FocusOptions, HtmlDialogElement, HtmlElement, KeyboardEvent,
    MouseEvent, PointerEvent,
};

thread_local! {
    static PREVIEW: Option<Rc<Preview>> = Preview::find().map(Rc::new);
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Request {
    index: usize,
    serial: u32,
}

impl Request {
    fn adjacent(self, count: usize, forward: bool) -> Option<usize> {
        (count > 1).then(|| (self.index + if forward { 1 } else { count - 1 }) % count)
    }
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
    // Rapid navigation follows the requested photo, even while the old one is visible.
    requested: Cell<Request>,
    pending: Cell<Option<Request>>,
    shown: Cell<Option<Request>>,
    fade: Cell<Option<Animation>>,
    loading: Cell<Option<LoadingDelay>>,
    touch: Cell<Option<(i32, i32, i32)>>,
    swiped: Cell<bool>,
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
        if view.pending.get().is_none() {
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
            requested: Cell::default(),
            pending: Cell::default(),
            shown: Cell::default(),
            fade: Cell::default(),
            loading: Cell::default(),
            touch: Cell::default(),
            swiped: Cell::default(),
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
        if let Some(request) = self.pending.take() {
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
        let request = Request {
            index,
            serial: self.requested.get().serial.wrapping_add(1),
        };
        self.requested.set(request);
        self.notice("", false);
        if self.shown.get().is_some_and(|shown| shown.index == index) {
            let full = &photos()[index].full;
            if !full.complete() || full.has_attribute("data-decoded") {
                return;
            }
            // Failed candidates must be on the wall before a retry starts.
            self.put_back();
        }
        self.pending.set(Some(request));
        images::promote(index);
        let view = self.clone();
        let callback = Closure::<dyn Fn()>::new(move || {
            if view.pending.get() == Some(request) && view.active() {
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
            if view.pending.get() != Some(request) || !view.active() {
                return;
            }
            let available = images::available(index).await;
            if view.pending.get() != Some(request) || !view.active() {
                return;
            }
            view.loading.take();
            view.pending.take();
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
            if self.requested.get().index == request.index && self.pending.get().is_none() {
                self.notice("Full-size photo unavailable.", true);
            }
            return;
        }
        // Keep the thumbnail under the entire fade, including transparent edges.
        let _ = self.image.set_attribute("data-sharp", "");
        if !query("(prefers-reduced-motion: reduce)").matches()
            && let Some(fade) = drag::animate(&photo.full, &opacity(0), &opacity(1))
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
        for animation in drag::animations(&self.dialog).iter() {
            if let Ok(done) = animation.unchecked_into::<Animation>().finished() {
                finishes.push(&done);
            }
        }
        if finishes.length() == 0 {
            self.dispose();
            return;
        }
        let view = self.clone();
        let request = self.requested.get();
        spawn_local(async move {
            let _ = JsFuture::from(Promise::all_settled(&finishes)).await;
            if view.requested.get() == request && view.dialog.has_attribute("data-closing") {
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
        self.touch.take();
        self.swiped.set(false);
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
            && let Some(entrance) = drag::entrance(target)
            && let Ok(done) = entrance.finished()
        {
            let request = self.requested.get();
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
                    && view.requested.get() == request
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
        if let Some(index) = self.requested.get().adjacent(photos().len(), forward) {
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
                self.swiped.set(false);
                let p: PointerEvent = event.unchecked_into();
                self.touch.set(
                    (p.is_primary()
                        && p.pointer_type() == "touch"
                        && target(&p).is_some_and(|el| !in_controls(&el)))
                    .then(|| (p.pointer_id(), p.client_x(), p.client_y())),
                );
            }
            "pointercancel" => self.touch.set(None),
            "pointerup" => {
                let p: PointerEvent = event.unchecked_into();
                if let Some((id, x, y)) = self.touch.get()
                    && id == p.pointer_id()
                {
                    self.touch.take();
                    if let Some(forward) = swipe(p.client_x() - x, p.client_y() - y) {
                        self.swiped.set(true);
                        self.step(forward);
                    }
                }
            }
            "click" => {
                if self.swiped.get() && event.unchecked_ref::<MouseEvent>().detail() != 0 {
                    return;
                }
                let Some(el) = target(&event) else {
                    return;
                };
                if el.has_attribute("data-photo-retry") {
                    self.select(self.requested.get().index);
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

fn focus(el: &HtmlElement) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = el.focus_with_options(&options);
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

fn swipe(dx: i32, dy: i32) -> Option<bool> {
    (dx.abs() >= 48 && dx.abs() * 2 >= dy.abs() * 3).then_some(dx < 0)
}

#[cfg(test)]
mod tests {
    use super::{Request, swipe};

    #[test]
    fn pager_wraps_in_both_directions_and_skips_singletons() {
        let start = Request::default();
        assert_eq!(start.adjacent(0, true), None);
        assert_eq!(start.adjacent(1, false), None);
        assert_eq!(start.adjacent(7, true), Some(1));
        assert_eq!(start.adjacent(7, false), Some(6));
        let end = Request { index: 6, ..start };
        assert_eq!(end.adjacent(7, true), Some(0));
        assert_eq!(end.adjacent(7, false), Some(5));
    }

    #[test]
    fn paging_requires_an_intentional_horizontal_swipe() {
        assert_eq!(swipe(-48, 32), Some(true));
        assert_eq!(swipe(48, -32), Some(false));
        assert_eq!(swipe(-47, 0), None);
        assert_eq!(swipe(48, 33), None);
        assert_eq!(swipe(0, -90), None);
    }
}
