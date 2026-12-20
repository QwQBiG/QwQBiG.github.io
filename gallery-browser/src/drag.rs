//! One pointer owns a frame. All measurements are taken at pickup, so moves
//! only change the composited translation and a drop commits the saved anchor.
use crate::{photos, preview};
use js_sys::{Array, Function, Number, Object, Reflect};
use std::cell::{Cell, RefCell};
use ui::{listen, query, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    Animation, AnimationPlayState, CssStyleDeclaration, DomMatrixReadOnly, Element, Event,
    HtmlElement, MouseEvent, PointerEvent,
};

// Element.getAnimations and Element.animate are behind web-sys's unstable API flag.
// Keep both optional, including on browsers with only partial WAAPI support.
pub(super) fn animations(target: &HtmlElement) -> Array {
    Reflect::get(target, &"getAnimations".into())
        .ok()
        .and_then(|value| value.dyn_into::<Function>().ok())
        .and_then(|get| get.call0(target).ok())
        .and_then(|value| value.dyn_into::<Array>().ok())
        .unwrap_or_default()
}

pub(super) fn entrance(card: &HtmlElement) -> Option<Animation> {
    animations(card)
        .iter()
        .find(|effect| {
            Reflect::get(effect, &"animationName".into())
                .is_ok_and(|value| value == "gallery-entrance")
        })?
        .dyn_into()
        .ok()
}

pub(super) fn animate(target: &HtmlElement, from: &Object, to: &Object) -> Option<Animation> {
    let options = Object::new();
    Reflect::set(&options, &"duration".into(), &140.into()).ok()?;
    Reflect::set(&options, &"easing".into(), &"ease-out".into()).ok()?;
    Reflect::get(target, &"animate".into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?
        .call2(target, &Array::of2(from, to), &options)
        .ok()?
        .dyn_into()
        .ok()
}

pub(super) fn decimal(value: f64) -> String {
    Number::from(value).to_string_with_radix(10).unwrap().into()
}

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

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}

impl Point {
    fn pointer(event: &PointerEvent) -> Self {
        Self {
            x: event.client_x() as f64,
            y: event.client_y() as f64,
        }
    }
}

struct Size {
    width: f64,
    height: f64,
}

impl Size {
    // The original wall stored y at 60% of the width on compact screens
    // and at 100px on large frames. This also covers half-size photos.
    fn anchor(&self) -> f64 {
        if self.width < 250.0 {
            self.width * 0.6
        } else {
            100.0
        }
    }

    fn position(&self, center: Point, wall: &Size) -> Point {
        Point {
            x: center.x - wall.width / 2.0,
            y: center.y - wall.height / 2.0 + self.anchor() - self.height / 2.0,
        }
    }
}

struct Bounds {
    x_radius: f64,
    y_radius: f64,
    y_center: f64,
}

impl Bounds {
    fn new(wall: &Size, frame: &Size, cos: f64, sin: f64) -> Self {
        // Use the same absolute cosine and sine as the resting CSS rectangle.
        Self {
            x_radius: ((wall.width - frame.width * cos - frame.height * sin) / 2.0 - 12.0).max(0.0),
            y_radius: ((wall.height - frame.width * sin - frame.height * cos) / 2.0 - 12.0)
                .max(0.0),
            y_center: frame.anchor() - frame.height / 2.0,
        }
    }

    fn fit(&self, point: Point) -> Point {
        Point {
            x: point.x.clamp(-self.x_radius, self.x_radius),
            y: point
                .y
                .clamp(self.y_center - self.y_radius, self.y_center + self.y_radius),
        }
    }
}

struct Motion {
    down: Point,
    start: Point,
    bounds: Bounds,
    drop_at: Option<Point>,
}

impl Motion {
    fn update(&mut self, pointer: Point) -> Option<Point> {
        let dx = pointer.x - self.down.x;
        let dy = pointer.y - self.down.y;
        if self.drop_at.is_none() && dx * dx + dy * dy < 36.0 {
            return None;
        }
        self.drop_at = Some(self.bounds.fit(Point {
            x: self.start.x + dx,
            y: self.start.y + dy,
        }));
        self.drop_at
    }
}

struct Drag {
    index: usize,
    pointer: i32,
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
    let motion = Motion {
        down: Point::pointer(event),
        start: frame.position(visible, &wall_size),
        bounds: Bounds::new(&wall_size, &frame, cos, sin),
        drop_at: None,
    };
    let pointer = event.pointer_id();
    let layer = next_layer();
    HIGHEST.set(Some(layer));
    let _ = card.style().set_property("z-index", &layer.to_string());
    ACTIVE.replace(Some(Drag {
        index,
        pointer,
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
    fn update(&mut self, event: &PointerEvent) {
        let first = self.motion.drop_at.is_none();
        let Some(point) = self.motion.update(Point::pointer(event)) else {
            return;
        };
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
        if card.has_pointer_capture(self.pointer) {
            let _ = card.release_pointer_capture(self.pointer);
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
    if let Some(pointer) = event.dyn_ref::<PointerEvent>() {
        if pointer.pointer_id() != drag.pointer {
            ACTIVE.replace(Some(drag));
            return;
        }
        match event.type_().as_str() {
            "pointermove" => {
                drag.update(pointer);
                ACTIVE.replace(Some(drag));
                return;
            }
            "pointerup" => drag.update(pointer),
            _ => {}
        }
    }
    drag.finish();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pickup_follows_the_visible_center_on_both_sides_of_the_anchor_breakpoint() {
        for (w, h, width, height, anchor) in [
            (390.0, 844.0, 120.0, 88.0, 72.0),
            (1440.0, 900.0, 360.0, 210.0, 100.0),
            (1440.0, 900.0, 180.0, 150.0, 108.0),
        ] {
            let wall = Size {
                width: w,
                height: h,
            };
            let frame = Size { width, height };
            let visible = Point {
                x: w / 2.0 + 11.0,
                y: h / 2.0 - 5.0,
            };
            let mut motion = Motion {
                down: Point { x: 101.0, y: 123.0 },
                start: frame.position(visible, &wall),
                bounds: Bounds::new(&wall, &frame, 1.0, 0.0),
                drop_at: None,
            };
            let drop = motion.update(Point { x: 139.0, y: 102.0 }).unwrap();
            assert_eq!(w / 2.0 + drop.x, visible.x + 38.0);
            assert_eq!(h / 2.0 + drop.y - anchor + height / 2.0, visible.y - 21.0);
        }
    }

    #[test]
    fn taps_do_not_move_photos_but_a_drag_can_return_to_its_start() {
        let start = Point { x: 30.0, y: 22.0 };
        let mut motion = Motion {
            down: Point { x: 8.0, y: 10.0 },
            start,
            bounds: Bounds {
                x_radius: 80.0,
                y_radius: 120.0,
                y_center: 0.0,
            },
            drop_at: None,
        };
        assert_eq!(motion.update(Point { x: 12.0, y: 14.0 }), None);
        assert_eq!(motion.drop_at, None);
        assert_eq!(
            motion.update(Point { x: 8.0, y: 16.0 }),
            Some(Point { x: 30.0, y: 28.0 })
        );
        assert_eq!(motion.update(motion.down), Some(start));
    }

    #[test]
    fn edge_drops_keep_all_rotated_corners_visible_in_portrait_and_landscape() {
        for (w, h, base) in [
            (320.0, 568.0, 120.0),
            (390.0, 844.0, 120.0),
            (844.0, 390.0, 150.0),
        ] {
            let wall = Size {
                width: w,
                height: h,
            };
            for (scale, ratio, degrees) in [
                (1.0, 9.0 / 16.0, -7.0_f64),
                (0.5, 750.0 / 564.0, 8.0),
                (1.0, 1.4, 22.0),
            ] {
                let width = base * scale;
                let height = 8.0 + (width - 8.0) * ratio;
                let frame = Size { width, height };
                let (sin, cos) = degrees.to_radians().sin_cos();
                let bounds = Bounds::new(&wall, &frame, cos.abs(), sin.abs());
                for x in [-1000.0, 1000.0] {
                    for y in [-1000.0, 1000.0] {
                        let drop = bounds.fit(Point { x, y });
                        let cx = w / 2.0 + drop.x;
                        let cy = h / 2.0 + drop.y - frame.anchor() + height / 2.0;
                        for dx in [-width / 2.0, width / 2.0] {
                            for dy in [-height / 2.0, height / 2.0] {
                                assert!(
                                    (11.999..=w - 11.999).contains(&(cx + dx * cos - dy * sin))
                                );
                                assert!(
                                    (11.999..=h - 11.999).contains(&(cy + dx * sin + dy * cos))
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
