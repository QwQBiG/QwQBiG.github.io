//! Pointer tilt and glare for glass cards.
use crate::{angle, document, listen, query, relative, window};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{HtmlElement, MediaQueryList, PointerEvent};

struct Tilt {
    card: HtmlElement,
    glare: HtmlElement,
    sample: Cell<Option<(i32, i32)>>,
    active: Cell<bool>,
}

impl Tilt {
    fn draw(&self) {
        let Some((x, y)) = self.sample.take() else {
            return;
        };
        let (u, v) = relative(&self.card, x, y);
        let rot = format!(
            "perspective(1200px) rotateX({}) rotateY({}) scale(1.02)",
            angle(-10. * v),
            angle(10. * u)
        );
        let _ = self.card.style().set_property("transform", &rot);
        let (gx, gy) = (((u + 1.) * 50.) as i32, ((v + 1.) * 50.) as i32);
        let light = format!(
            "radial-gradient(circle at {gx}% {gy}%,#ffffff99,#ffffff4d 25%,#ffffff1f 50%,transparent 70%)"
        );
        let _ = self.glare.style().set_property("background", &light);
        if !self.active.replace(true) {
            let _ = self.glare.style().set_property("opacity", "1");
        }
    }

    fn reset(&self) {
        self.sample.take();
        // Touch scrolling can fire both cancel and leave without ever tilting.
        if self.active.replace(false) {
            let _ = self
                .card
                .style()
                .set_property("transform", "perspective(1200px)");
            let _ = self.glare.style().remove_property("opacity");
        }
    }
}

fn tilt(card: HtmlElement, reduced: MediaQueryList) {
    let Some(glare) = card.query_selector(".glare").unwrap() else {
        return;
    };
    let state = Rc::new(Tilt {
        card: card.clone(),
        glare: glare.unchecked_into(),
        sample: Cell::new(None),
        active: Cell::new(false),
    });
    let frame = {
        let state = state.clone();
        Rc::new(Closure::<dyn FnMut()>::new(move || state.draw()))
    };
    for event in ["pointerenter", "pointermove"] {
        let state = state.clone();
        let frame = frame.clone();
        let reduced = reduced.clone();
        listen(&card, event, move |ev| {
            let p: PointerEvent = ev.unchecked_into();
            if p.pointer_type() == "touch" || reduced.matches() {
                return;
            }
            if state
                .sample
                .replace(Some((p.client_x(), p.client_y())))
                .is_none()
                && window()
                    .request_animation_frame(frame.as_ref().as_ref().unchecked_ref())
                    .is_err()
            {
                state.sample.take();
            }
        });
    }
    for event in ["pointerleave", "pointercancel", "change"] {
        let state = state.clone();
        let target: &web_sys::EventTarget = if event == "change" { &reduced } else { &card };
        listen(target, event, move |_| state.reset());
    }
}

pub fn tilt_cards() {
    let reduced = query("(prefers-reduced-motion: reduce)");
    if let Ok(cards) = document().query_selector_all("[data-tilt=true]") {
        for i in 0..cards.length() {
            if let Some(card) = cards.item(i) {
                tilt(card.unchecked_into(), reduced.clone());
            }
        }
    }
}
