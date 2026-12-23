//! Pointer effects are local to the current card. A stopped pointer doesn't
//! keep a requestAnimationFrame loop running.
use crate::dom::{by_id, document, listen, window};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{DeviceOrientationEvent, HtmlElement, MediaQueryList, PointerEvent};

use ui::{angle, query, relative};

struct Ring {
    el: HtmlElement,
    touch: bool,
    reduced: MediaQueryList,
    active: Cell<bool>,
    visible: Cell<bool>,
    scheduled: Cell<bool>,
    pointer: Cell<Option<(i32, i32)>>,
    target: Cell<(f64, f64)>,
    current: Cell<(f64, f64)>,
}
impl Ring {
    fn set_active(&self, active: bool) {
        if self.active.replace(active) != active {
            let depth = if active { "30px" } else { "0px" };
            let _ = self.el.style().set_property("--translateZ", depth);
        }
    }

    fn schedule(self: &Rc<Self>) {
        if !self.visible.get() || self.scheduled.replace(true) {
            return;
        }
        let ring = self.clone();
        let f = Closure::once_into_js(move || {
            ring.scheduled.set(false);
            if ring.visible.get() {
                ring.draw();
            }
        });
        let _ = window().request_animation_frame(f.unchecked_ref());
    }
    fn draw(self: &Rc<Self>) {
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
        if next.0 != current.0 {
            let _ = self.el.style().set_property("--rotateX", &angle(next.0));
        }
        if next.1 != current.1 {
            let _ = self.el.style().set_property("--rotateY", &angle(next.1));
        }
        if next != goal {
            self.schedule();
        }
    }
    fn reset(self: &Rc<Self>) {
        self.set_active(false);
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
        visible: Cell::new(true),
        scheduled: Cell::default(),
        pointer: Cell::default(),
        target: Cell::default(),
        current: Cell::default(),
    });
    if let Ok(Some(slot)) = el.closest(".home-portrait-slot") {
        let s = state.clone();
        // Keep the glow moving until the entire shadow has left the viewport.
        crate::observe(&slot.clone(), "128px 0px", move |visible, _| {
            s.visible.set(visible);
            let _ = slot.toggle_attribute_with_force("data-paused", !visible);
            if visible && (s.current.get() != s.target.get() || s.pointer.get().is_some()) {
                s.schedule();
            }
        });
    }
    for event in ["pointerenter", "pointermove"] {
        let s = state.clone();
        listen(&el, event, move |ev| {
            let p: PointerEvent = ev.unchecked_into();
            if !p.is_primary() || s.reduced.matches() {
                return;
            }
            s.set_active(true);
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
        if !state.visible.get()
            || state.active.get()
            || state.reduced.matches()
            || document().hidden()
        {
            return;
        }
        let e: DeviceOrientationEvent = e.unchecked_into();
        if let (Some(beta), Some(gamma)) = (e.beta(), e.gamma()) {
            let goal = (
                (beta * 0.3).clamp(-15., 15.),
                (gamma * 0.3).clamp(-15., 15.),
            );
            if state.target.replace(goal) != goal {
                state.schedule();
            }
        }
    });
}

pub fn mount() {
    let reduced = query("(prefers-reduced-motion: reduce)");
    ring(&reduced);
    ui::tilt_cards();
}
