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
    PointerEvent,
};

fn query(rule: &str) -> MediaQueryList {
    window().match_media(rule).unwrap().unwrap()
}

fn relative(el: &HtmlElement, x: i32, y: i32) -> (f64, f64) {
    let r = el.get_bounding_client_rect();
    let axis = |v: i32, origin: f64, length: f64| {
        (2.0 * (v as f64 - origin) / length.max(1.0) - 1.0).clamp(-1.0, 1.0)
    };
    (axis(x, r.left(), r.width()), axis(y, r.top(), r.height()))
}

// Avoid pulling a general floating point formatter into the client.
fn angle(v: f64) -> String {
    let n = (v * 100.).round() as i32;
    let sign = if n < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}deg", n.abs() / 100, n.abs() % 100)
}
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

fn tilt(card: HtmlElement, reduced: MediaQueryList) {
    let Some(glare) = card.query_selector(".glare").unwrap() else {
        return;
    };
    let glare: HtmlElement = glare.unchecked_into();
    let sample = Rc::new(Cell::new(None));
    for event in ["pointerenter", "pointermove"] {
        let next = sample.clone();
        let el = card.clone();
        let reflection = glare.clone();
        let reduced = reduced.clone();
        listen(&card, event, move |ev| {
            let p: PointerEvent = ev.unchecked_into();
            if p.pointer_type() == "touch" || reduced.matches() {
                return;
            }
            if next.replace(Some((p.client_x(), p.client_y()))).is_some() {
                return;
            }
            let (next, el, reflection) = (next.clone(), el.clone(), reflection.clone());
            let frame = Closure::once_into_js(move || {
                let Some((x, y)) = next.take() else {
                    return;
                };
                let (u, v) = relative(&el, x, y);
                let rot = format!(
                    "perspective(1200px) rotateX({}) rotateY({}) scale(1.02)",
                    angle(-10. * v),
                    angle(10. * u)
                );
                let _ = el.style().set_property("transform", &rot);
                let (gx, gy) = (((u + 1.) * 50.) as i32, ((v + 1.) * 50.) as i32);
                let _=reflection.style().set_property("background",&format!("radial-gradient(circle at {gx}% {gy}%,#ffffff99,#ffffff4d 25%,#ffffff1f 50%,transparent 70%)"));
                let _ = reflection.style().set_property("opacity", "1");
            });
            let _ = window().request_animation_frame(frame.unchecked_ref());
        });
    }
    for event in ["pointerleave", "pointercancel", "change"] {
        let (next, el, reflection) = (sample.clone(), card.clone(), glare.clone());
        let target: &web_sys::EventTarget = if event == "change" { &reduced } else { &card };
        listen(target, event, move |_| {
            next.take();
            let _ = el.style().set_property("transform", "perspective(1200px)");
            let _ = reflection.style().remove_property("opacity");
        });
    }
}

fn reset_nav() {
    let nav = by_id("navCard");
    let _ = nav
        .class_list()
        .remove_2("nav-card-layout-change", "gpu-accelerated");
    let _ = nav.remove_attribute("aria-busy");
    let _ = by_id("home-cards")
        .style()
        .remove_property("--home-nav-slot-height");
}

fn navigation(reduced: MediaQueryList) {
    let destination = Rc::new(RefCell::new(None::<String>));
    let pending = destination.clone();
    listen(&window(), "pageshow", move |_| {
        pending.borrow_mut().take();
        reset_nav();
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
        if !link.target().is_empty() || !link.href().starts_with("https://iqwqi.win/") {
            return;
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
        let _ = nav.set_attribute("aria-busy", "true");
        let _ = nav
            .class_list()
            .add_2("nav-card-layout-change", "gpu-accelerated");
        let pending = destination.clone();
        let go = Closure::once_into_js(move || {
            if let Some(url) = pending.borrow_mut().take() {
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
        let restore = Closure::once_into_js(reset_nav);
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(
            restore.unchecked_ref(),
            delay + 3000,
        );
    });
}

pub fn mount() {
    let reduced = query("(prefers-reduced-motion: reduce)");
    ring(&reduced);
    if let Ok(cards) = document().query_selector_all("[data-tilt=true]") {
        for i in 0..cards.length() {
            if let Some(card) = cards.item(i) {
                tilt(card.unchecked_into(), reduced.clone());
            }
        }
    }
    navigation(reduced);
}
