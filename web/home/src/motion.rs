//! Pointer effects are local to the current card. A stopped pointer doesn't
//! keep a requestAnimationFrame loop running.
use crate::dom::{by_id, document, listen, window};
use std::{
    cell::Cell,
    rc::{Rc, Weak},
};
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
    frame: Closure<dyn FnMut()>,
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

    fn schedule(&self) {
        if !self.visible.get() || self.scheduled.replace(true) {
            return;
        }
        if window()
            .request_animation_frame(self.frame.as_ref().unchecked_ref())
            .is_err()
        {
            self.scheduled.set(false);
        }
    }
    fn draw(&self) {
        if let Some((x, y)) = self.pointer.take() {
            let (dx, dy) = relative(&self.el, x, y);
            self.target.set((-dy * 15., dx * 15.));
        }
        let goal = self.target.get();
        let current = self.current.get();
        let factor = if self.touch { 0.15 } else { 0.10 };
        let reduced = self.reduced.matches();
        let ease = |from: f64, to: f64| {
            if (from - to).abs() < 0.01 || reduced {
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
    fn reset(&self) {
        self.set_active(false);
        self.pointer.take();
        self.target.set((0., 0.));
        self.schedule();
    }
}

fn ring(reduced: &MediaQueryList) {
    let el = by_id("interactiveRing");
    // Reuse one callback across the whole easing sequence. The event
    // listeners own the ring, so its callback needs only a weak reference.
    let state = Rc::new_cyclic(|weak: &Weak<Ring>| {
        let weak = weak.clone();
        Ring {
            frame: Closure::new(move || {
                if let Some(ring) = weak.upgrade() {
                    ring.scheduled.set(false);
                    if ring.visible.get() {
                        ring.draw();
                    }
                }
            }),
            el: el.clone(),
            reduced: reduced.clone(),
            touch: query("(pointer:coarse)").matches(),
            active: Cell::default(),
            visible: Cell::new(true),
            scheduled: Cell::default(),
            pointer: Cell::default(),
            target: Cell::default(),
            current: Cell::default(),
        }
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
