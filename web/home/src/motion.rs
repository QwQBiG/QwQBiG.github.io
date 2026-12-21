//! Pointer effects are local to the current card. A stopped pointer doesn't
//! keep a requestAnimationFrame loop running.
use crate::dom::{by_id, document, listen, window};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    DeviceOrientationEvent, Element, HtmlAnchorElement, HtmlElement, MediaQueryList, MouseEvent,
    PageTransitionEvent, PointerEvent,
};

use ui::{angle, query, relative};

struct Ring {
    el: HtmlElement,
    touch: bool,
    reduced: MediaQueryList,
    active: Cell<bool>,
    scheduled: Cell<bool>,
    pointer: Cell<Option<(i32, i32)>>,
    target: Cell<(f64, f64)>,
    current: Cell<(f64, f64)>,
}
impl Ring {
    fn schedule(self: &Rc<Self>) {
        if self.scheduled.replace(true) {
            return;
        }
        let ring = self.clone();
        let f = Closure::once_into_js(move || {
            ring.scheduled.set(false);
            ring.draw();
        });
        let _ = window().request_animation_frame(f.unchecked_ref());
    }
    fn draw(self: &Rc<Self>) {
        let style = self.el.style();
        if let Some((x, y)) = self.pointer.take() {
            let (dx, dy) = relative(&self.el, x, y);
            self.target.set((-dy * 15., dx * 15.));
        }
        let goal = self.target.get();
        let current = self.current.get();
        let factor = if self.touch { 0.15 } else { 0.10 };
        let ease = |from: f64, to: f64| {
            if (from - to).abs() < 0.01 || self.reduced.matches() {
                to
            } else {
                from + (to - from) * factor
            }
        };
        let next = (ease(current.0, goal.0), ease(current.1, goal.1));
        self.current.set(next);
        let _ = style.set_property("--rotateX", &angle(next.0));
        let _ = style.set_property("--rotateY", &angle(next.1));
        let _ = style.set_property(
            "--translateZ",
            if self.active.get() { "30px" } else { "0px" },
        );
        if next != goal {
            self.schedule();
        }
    }
    fn reset(self: &Rc<Self>) {
        self.active.set(false);
        self.pointer.take();
        self.target.set((0., 0.));
        self.schedule();
    }
}

fn ring(reduced: &MediaQueryList) {
    let el = by_id("interactiveRing");
    let state = Rc::new(Ring {
        el: el.clone(),
        reduced: reduced.clone(),
        touch: query("(pointer:coarse)").matches(),
        active: Cell::default(),
        scheduled: Cell::default(),
        pointer: Cell::default(),
        target: Cell::default(),
        current: Cell::default(),
    });
    for event in ["pointerenter", "pointermove"] {
        let s = state.clone();
        listen(&el, event, move |ev| {
            let p: PointerEvent = ev.unchecked_into();
            if !p.is_primary() || s.reduced.matches() {
                return;
            }
            s.active.set(true);
            s.pointer.set(Some((p.client_x(), p.client_y())));
            s.schedule();
        });
    }
    for event in ["pointerleave", "pointercancel", "pointerup"] {
        let s = state.clone();
        listen(&el, event, move |ev| {
            if event != "pointerup" || ev.unchecked_into::<PointerEvent>().pointer_type() == "touch"
            {
                s.reset();
            }
        });
    }
    let s = state.clone();
    listen(reduced, "change", move |_| s.reset());
    listen(&window(), "deviceorientation", move |e| {
        if state.active.get() || state.reduced.matches() || document().hidden() {
            return;
        }
        let e: DeviceOrientationEvent = e.unchecked_into();
        if let (Some(beta), Some(gamma)) = (e.beta(), e.gamma()) {
            state.target.set((
                (beta * 0.3).clamp(-15., 15.),
                (gamma * 0.3).clamp(-15., 15.),
            ));
            state.schedule();
        }
    });
}

// Nested hover transitions can keep a link clickable after its card fades.
fn set_siblings_inert(inert: bool) {
    let cards = by_id("home-cards").children();
    for i in 0..cards.length() {
        if let Some(card) = cards.item(i)
            && card.id() != "navCard"
        {
            let _ = card.toggle_attribute_with_force("inert", inert);
        }
    }
}

fn reset_nav() {
    let nav = by_id("navCard");
    let _ = nav
        .class_list()
        .remove_2("nav-card-layout-change", "gpu-accelerated");
    let _ = nav.remove_attribute("aria-busy");
    set_siblings_inert(false);
    let _ = by_id("home-cards")
        .style()
        .remove_property("--home-nav-slot-height");
}

fn navigation(reduced: MediaQueryList) {
    let destination = Rc::new(RefCell::new(None::<String>));
    let visit = Rc::new(Cell::new(0_u32));
    let pending = destination.clone();
    let restored = visit.clone();
    listen(&window(), "pageshow", move |event| {
        // Initial pageshow can arrive after a reader has already clicked a link.
        if event
            .dyn_ref::<PageTransitionEvent>()
            .is_some_and(|e| e.persisted())
        {
            restored.set(restored.get().wrapping_add(1));
            pending.borrow_mut().take();
            reset_nav();
        }
    });
    listen(&document(), "click", move |ev| {
        let Some(click) = ev.dyn_ref::<MouseEvent>() else {
            return;
        };
        if click.default_prevented()
            || click.button() != 0
            || click.alt_key()
            || click.ctrl_key()
            || click.shift_key()
            || click.meta_key()
            || reduced.matches()
        {
            return;
        }
        let Some(link) = click
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest("a[href]").ok().flatten())
            .and_then(|t| t.dyn_into::<HtmlAnchorElement>().ok())
        else {
            return;
        };
        let local = link.get_attribute("href").filter(|path| {
            path.starts_with("/timer/")
                || path.starts_with("/cs/")
                || path.starts_with("/poetry/")
                || path.starts_with("/tags/")
                || path.starts_with("/projects/")
                || matches!(
                    path.as_str(),
                    "/series/" | "/archives/" | "/search/" | "/gallery/" | "/about/"
                )
                || path.starts_with("/calendar/")
        });
        if !link.target().is_empty()
            || !(local.is_some() || link.href().starts_with("https://iqwqi.win/"))
        {
            return;
        }
        if let Some(path) = local {
            // Overlap the document request with the existing exit animation.
            // The same HTML serves every timer mode and calendar date. No prefetch on mere scroll.
            let doc = document();
            if doc.get_element_by_id("destination-prefetch").is_none()
                && let Ok(hint) = doc.create_element("link")
            {
                hint.set_id("destination-prefetch");
                let _ = hint.set_attribute("rel", "prefetch");
                let _ = hint.set_attribute("href", path.split('#').next().unwrap_or(&path));
                let _ = doc.body().unwrap().append_child(&hint);
            }
        }
        click.prevent_default();
        if destination.borrow_mut().replace(link.href()).is_some() {
            return;
        }
        let nav = by_id("navCard");
        if query("(width < 924px)").matches() {
            let _ = by_id("home-cards").style().set_property(
                "--home-nav-slot-height",
                &format!("{}px", nav.offset_height()),
            );
        }
        set_siblings_inert(true);
        let _ = nav.set_attribute("aria-busy", "true");
        let _ = nav
            .class_list()
            .add_2("nav-card-layout-change", "gpu-accelerated");
        // A cached page may resume timers scheduled on a previous visit.
        let id = visit.get();
        let current = visit.clone();
        let pending = destination.clone();
        let go = Closure::once_into_js(move || {
            if current.get() == id
                && let Some(url) = pending.borrow_mut().take()
            {
                let _ = window().location().set_href(&url);
            }
        });
        let delay = if query("(pointer: coarse)").matches() {
            650
        } else {
            750
        };
        let _ = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(go.unchecked_ref(), delay);
        let current = visit.clone();
        let restore = Closure::once_into_js(move || {
            if current.get() == id {
                reset_nav();
            }
        });
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(
            restore.unchecked_ref(),
            delay + 3000,
        );
    });
}

// The incoming timer link sets the hash before this document exists. Keep
// the compact first frame from startup, then restore the resting card once.
fn return_home(reduced: &MediaQueryList) {
    let root = document().document_element().unwrap();
    if !root.has_attribute("data-home-return-motion") {
        return;
    }
    if let Ok(history) = window().history() {
        let url = window().location().href().unwrap_or_default();
        if let Some(clean) = url.strip_suffix("#home-return-motion") {
            let _ = history.replace_state_with_url(
                &history.state().unwrap_or_default(),
                "",
                Some(clean),
            );
        }
    }
    if reduced.matches() {
        let _ = root.remove_attribute("data-home-return-motion");
        return;
    }
    let frame = Closure::once_into_js(move || {
        let restore = Closure::once_into_js(move || {
            let nav = by_id("navCard");
            let _ = nav.set_attribute("data-home-return-reset", "");
            let _ = root.remove_attribute("data-home-return-motion");
            let _ = nav.offset_width();
            let _ = nav.remove_attribute("data-home-return-reset");
        });
        let _ = window().request_animation_frame(restore.unchecked_ref());
    });
    let _ = window().request_animation_frame(frame.unchecked_ref());
}

pub fn mount() {
    let reduced = query("(prefers-reduced-motion: reduce)");
    return_home(&reduced);
    ring(&reduced);
    ui::tilt_cards();
    navigation(reduced);
}
