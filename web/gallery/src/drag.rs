//! One pointer owns a frame. All measurements are taken at pickup, so moves
//! only change the composited translation and a drop commits the saved anchor.
mod motion;

use crate::{
    animation::{animate, entrance},
    layout::decimal,
    photos, preview,
};
use js_sys::{Number, Object, Reflect};
use motion::{Bounds, Input, Motion, Point, Size};
use std::cell::{Cell, RefCell};
use ui::{listen, query, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    Animation, AnimationPlayState, CssStyleDeclaration, DomMatrixReadOnly, Element, Event,
    HtmlElement, MouseEvent, PointerEvent,
};

fn property(style: &CssStyleDeclaration, name: &str) -> String {
    style.get_property_value(name).unwrap_or_default()
}

fn lift(card: &HtmlElement, flight: Animation) {
    if flight.play_state() == AnimationPlayState::Idle {
        return;
    }
    // Capture the tilt and scale before cancelling. The drag already includes
    // the flight's translation in its starting point, so discard matrix e/f.
    let pose = window()
        .get_computed_style(card)
        .ok()
        .flatten()
        .and_then(|style| {
            let matrix = DomMatrixReadOnly::new_with_str(&property(&style, "transform")).ok()?;
            Some((matrix, property(&style, "opacity")))
        });
    flight.cancel();
    if let Some((matrix, opacity)) = pose
        && !query("(prefers-reduced-motion: reduce)").matches()
    {
        let [a, b, c, d] = [matrix.a(), matrix.b(), matrix.c(), matrix.d()].map(decimal);
        let transform = format!("matrix({a},{b},{c},{d},0,0)");
        let (from, to) = (Object::new(), Object::new());
        let _ = Reflect::set(&from, &"transform".into(), &transform.into());
        let _ = Reflect::set(&from, &"opacity".into(), &opacity.into());
        let _ = Reflect::set(&to, &"transform".into(), &"none".into());
        let _ = Reflect::set(&to, &"opacity".into(), &1.into());
        animate(card, &from, &to);
    }
}

impl Point {
    fn pointer(event: &PointerEvent) -> Self {
        Self {
            x: event.client_x() as f64,
            y: event.client_y() as f64,
        }
    }
}

struct Drag {
    index: usize,
    motion: Motion,
    destination: Point,
    rotation: f64,
    layer: i32,
    flight: Option<Animation>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Drag>> = const { RefCell::new(None) };
    static HIGHEST: Cell<Option<i32>> = const { Cell::new(None) };
    static FOCUSED: Cell<Option<(usize, String)>> = const { Cell::new(None) };
    static SUPPRESS: Cell<Option<usize>> = const { Cell::new(None) };
    static DISPATCH: Closure<dyn Fn(Event)> = Closure::<dyn Fn(Event)>::new(dispatch);
}

fn next_layer() -> i32 {
    let top = HIGHEST.get().unwrap_or_else(|| {
        let win = window();
        let z = photos()
            .iter()
            .filter_map(|photo| win.get_computed_style(&photo.card).ok().flatten())
            .filter_map(|style| property(&style, "z-index").parse::<i32>().ok())
            .fold(0, i32::max);
        HIGHEST.set(Some(z));
        z
    });
    top.saturating_add(1)
}

fn restore_layer() {
    if let Some((index, z)) = FOCUSED.take() {
        let _ = photos()[index].card.style().set_property("z-index", &z);
    }
}

fn busy() -> bool {
    ACTIVE.with_borrow(Option::is_some)
}

fn start(wall: &HtmlElement, index: usize, event: &PointerEvent) {
    if busy() || !event.is_primary() || !primary_click(event) {
        return;
    }
    SUPPRESS.take();
    restore_layer();
    let card = &photos()[index].card;
    let Ok(Some(style)) = window().get_computed_style(card) else {
        return;
    };
    let number = |name: &str| Number::parse_float(&property(&style, name));
    let [width, height, left, top, cos, sin, rotation] = [
        "width",
        "height",
        "left",
        "top",
        "--cos",
        "--sin",
        "--rotation",
    ]
    .map(number);
    // With missing styles the link still opens its image. Never persist an
    // invalid position or pause an animation we cannot resume.
    if ![width, height, left, top, cos, sin, rotation]
        .into_iter()
        .all(f64::is_finite)
    {
        return;
    }
    let flight = entrance(card).filter(|effect| {
        effect.play_state() == AnimationPlayState::Running && effect.pause().is_ok()
    });
    let rect = card.get_bounding_client_rect();
    let origin = wall.get_bounding_client_rect();
    let wall_size = Size {
        width: wall.client_width() as f64,
        height: wall.client_height() as f64,
    };
    let frame = Size { width, height };
    let visible = Point {
        x: rect.left() + rect.width() / 2.0 - origin.left(),
        y: rect.top() + rect.height() / 2.0 - origin.top(),
    };
    let rest = Point {
        x: left + width / 2.0,
        y: top + height / 2.0,
    };
    let pointer = event.pointer_id();
    let motion = Motion::pickup(
        pointer,
        Point::pointer(event),
        frame.position(visible, &wall_size),
        Bounds::new(&wall_size, &frame, cos, sin),
    );
    let layer = next_layer();
    HIGHEST.set(Some(layer));
    let _ = card.style().set_property("z-index", &layer.to_string());
    ACTIVE.replace(Some(Drag {
        index,
        motion,
        destination: frame.position(rest, &wall_size),
        rotation,
        layer,
        flight,
    }));
    tracking(true);
    let _ = card.set_pointer_capture(pointer);
}

impl Drag {
    fn paint(&mut self, point: Point, first: bool) {
        let card = &photos()[self.index].card;
        if first {
            let _ = card.set_attribute("data-dragging", "");
            if let Some(flight) = self.flight.take() {
                lift(card, flight);
            }
        }
        let dx = decimal(point.x - self.destination.x);
        let dy = decimal(point.y - self.destination.y);
        let _ = card
            .style()
            .set_property("translate", &format!("{dx}px {dy}px"));
    }

    fn finish(self) {
        tracking(false);
        let card = &photos()[self.index].card;
        if card.has_pointer_capture(self.motion.pointer) {
            let _ = card.release_pointer_capture(self.motion.pointer);
        }
        if let Some(point) = self.motion.drop_at {
            SUPPRESS.set(Some(self.index));
            let style = card.style();
            let _ = style.set_property("--initial-x", &format!("{}px", decimal(point.x)));
            let _ = style.set_property("--initial-y", &format!("{}px", decimal(point.y)));
            let _ = style.remove_property("translate");
            let _ = card.remove_attribute("data-dragging");
            save(card, point, self.rotation, self.layer);
        } else if let Some(flight) = self.flight
            && !matches!(
                flight.play_state(),
                AnimationPlayState::Idle | AnimationPlayState::Finished
            )
        {
            // Also reverses a pending pause for a tap completed within one frame.
            let _ = flight.play();
        }
    }
}

fn save(card: &HtmlElement, point: Point, rotation: f64, layer: i32) {
    let Ok(Some(storage)) = window().local_storage() else {
        return;
    };
    let Some(id) = card.get_attribute("data-photo-id") else {
        return;
    };
    let pose = Object::new();
    for (name, value) in [
        ("x", point.x),
        ("y", point.y),
        ("rotation", rotation),
        ("zIndex", layer as f64),
    ] {
        let _ = Reflect::set(&pose, &name.into(), &value.into());
    }
    if let Ok(json) = js_sys::JSON::stringify(&pose) {
        let _ = storage.set_item(&format!("photo-wall-{id}"), &String::from(json));
    }
}

fn tracking(active: bool) {
    let win = window();
    DISPATCH.with(|callback| {
        let listener = callback.as_ref().unchecked_ref();
        for name in [
            "pointermove",
            "pointerup",
            "pointercancel",
            "lostpointercapture",
            "blur",
            "resize",
            "pagehide",
        ] {
            if active {
                let _ = win.add_event_listener_with_callback(name, listener);
            } else {
                let _ = win.remove_event_listener_with_callback(name, listener);
            }
        }
    });
}

fn dispatch(event: Event) {
    let Some(mut drag) = ACTIVE.take() else {
        return;
    };
    let input = if let Some(pointer) = event.dyn_ref::<PointerEvent>() {
        let id = pointer.pointer_id();
        match event.type_().as_str() {
            "pointermove" => Input::Move(id, Point::pointer(pointer)),
            "pointerup" => Input::Release(id, Point::pointer(pointer)),
            _ => Input::Cancel(id),
        }
    } else {
        Input::Interrupt
    };
    let previous = drag.motion.drop_at;
    let finished = drag.motion.track(input);
    if let Some(point) = drag.motion.drop_at
        && previous != Some(point)
    {
        drag.paint(point, previous.is_none());
    }
    if finished {
        drag.finish();
    } else {
        ACTIVE.replace(Some(drag));
    }
}

fn primary_click(event: &MouseEvent) -> bool {
    event.button() == 0
        && !event.meta_key()
        && !event.ctrl_key()
        && !event.shift_key()
        && !event.alt_key()
}

fn photo_index(event: &Event) -> Option<usize> {
    let card = event
        .target()?
        .dyn_into::<Element>()
        .ok()?
        .closest("a.photo-card[data-photo-id]")
        .ok()??;
    photos()
        .iter()
        .position(|photo| photo.card.is_same_node(Some(&card)))
}

pub fn install(wall: HtmlElement) {
    let _ = wall.set_attribute("data-interactive", "");
    listen(&wall, "focusin", |event| {
        if !busy()
            && let Some(index) = photo_index(&event)
        {
            // Temporarily reveal covered frames without persisting keyboard focus.
            restore_layer();
            let style = photos()[index].card.style();
            FOCUSED.set(Some((index, property(&style, "z-index"))));
            let _ = style.set_property("z-index", &next_layer().to_string());
        }
    });
    listen(&wall, "focusout", |_| restore_layer());
    let container = wall.clone();
    listen(&wall, "pointerdown", move |event| {
        if let Some(index) = photo_index(&event) {
            start(&container, index, event.unchecked_ref());
        }
    });
    listen(&wall, "click", |event| {
        let Some(index) = photo_index(&event) else {
            return;
        };
        let mouse: &MouseEvent = event.unchecked_ref();
        if event.default_prevented() || !primary_click(mouse) {
            return;
        }
        if mouse.detail() != 0 && SUPPRESS.get() == Some(index) {
            SUPPRESS.take();
            event.prevent_default();
        } else if preview::open(index) {
            event.prevent_default();
        }
    });
}
