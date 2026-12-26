//! A pickup captures the wall geometry once. Movement and interrupted drops
//! need only pointer coordinates and these saved bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Point {
    pub x: f64,
    pub y: f64,
}

pub(super) struct Size {
    pub width: f64,
    pub height: f64,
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

    pub fn position(&self, center: Point, wall: &Size) -> Point {
        Point {
            x: center.x - wall.width / 2.0,
            y: center.y - wall.height / 2.0 + self.anchor() - self.height / 2.0,
        }
    }
}

pub(super) struct Bounds {
    x_radius: f64,
    y_radius: f64,
    y_center: f64,
}

impl Bounds {
    pub fn new(wall: &Size, frame: &Size, cos: f64, sin: f64) -> Self {
        // Use the same absolute cosine and sine as the resting CSS rectangle.
        Self {
            x_radius: ((wall.width - frame.width * cos - frame.height * sin) / 2.0 - 12.0).max(0.0),
            y_radius: ((wall.height - frame.width * sin - frame.height * cos) / 2.0 - 12.0)
                .max(0.0),
            y_center: frame.anchor() - frame.height / 2.0,
        }
    }

    fn fit(&self, point: Point) -> Point {
        // The radii are nonnegative. Avoid linking clamp's float panic formatter into WASM.
        Point {
            x: point.x.max(-self.x_radius).min(self.x_radius),
            y: point
                .y
                .max(self.y_center - self.y_radius)
                .min(self.y_center + self.y_radius),
        }
    }
}

pub(super) struct Motion {
    pub pointer: i32,
    down: Point,
    start: Point,
    bounds: Bounds,
    pub drop_at: Option<Point>,
}

pub(super) enum Input {
    Move(i32, Point),
    Release(i32, Point),
    Cancel(i32),
    Interrupt,
}

impl Motion {
    pub fn pickup(pointer: i32, down: Point, start: Point, bounds: Bounds) -> Self {
        Self {
            pointer,
            down,
            start,
            bounds,
            drop_at: None,
        }
    }

    /// Return true when the owner should release capture. An interruption
    /// commits the last visible position, never synthetic cancel coordinates.
    pub fn track(&mut self, input: Input) -> bool {
        match input {
            Input::Move(id, point) if id == self.pointer => {
                self.update(point);
                false
            }
            Input::Release(id, point) if id == self.pointer => {
                self.update(point);
                true
            }
            Input::Cancel(id) => id == self.pointer,
            Input::Interrupt => true,
            _ => false,
        }
    }

    fn update(&mut self, pointer: Point) {
        let dx = pointer.x - self.down.x;
        let dy = pointer.y - self.down.y;
        if self.drop_at.is_none() && dx * dx + dy * dy < 36.0 {
            return;
        }
        self.drop_at = Some(self.bounds.fit(Point {
            x: self.start.x + dx,
            y: self.start.y + dy,
        }));
    }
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
            let mut motion = Motion::pickup(
                1,
                Point { x: 101.0, y: 123.0 },
                frame.position(visible, &wall),
                Bounds::new(&wall, &frame, 1.0, 0.0),
            );
            motion.update(Point { x: 139.0, y: 102.0 });
            let drop = motion.drop_at.unwrap();
            assert_eq!(w / 2.0 + drop.x, visible.x + 38.0);
            assert_eq!(h / 2.0 + drop.y - anchor + height / 2.0, visible.y - 21.0);
        }
    }

    fn bounds() -> Bounds {
        Bounds {
            x_radius: 80.0,
            y_radius: 120.0,
            y_center: 0.0,
        }
    }

    #[test]
    fn taps_do_not_move_photos_but_a_drag_can_return_to_its_start() {
        let start = Point { x: 30.0, y: 22.0 };
        let mut motion = Motion::pickup(1, Point { x: 8.0, y: 10.0 }, start, bounds());
        motion.update(Point { x: 12.0, y: 14.0 });
        assert_eq!(motion.drop_at, None);
        motion.update(Point { x: 8.0, y: 16.0 });
        assert_eq!(motion.drop_at, Some(Point { x: 30.0, y: 28.0 }));
        motion.update(motion.down);
        assert_eq!(motion.drop_at, Some(start));
    }

    #[test]
    fn interruption_uses_the_last_drag_position_and_ignores_other_pointers() {
        let down = Point { x: 0.0, y: 0.0 };
        let mut motion = Motion::pickup(4, down, down, bounds());
        let here = Point { x: 40.0, y: -7.0 };
        assert!(!motion.track(Input::Move(9, here)));
        assert!(!motion.track(Input::Cancel(9)));
        assert_eq!(motion.drop_at, None);
        assert!(!motion.track(Input::Move(4, here)));
        assert!(!motion.track(Input::Release(9, down)));
        assert!(motion.track(Input::Cancel(4)));
        assert_eq!(motion.drop_at, Some(here));
    }

    #[test]
    fn interrupted_taps_do_not_drop_but_pointerup_alone_can_finish_a_drag() {
        let pickup = || {
            Motion::pickup(
                1,
                Point { x: 0.0, y: 0.0 },
                Point { x: 12.0, y: -9.0 },
                bounds(),
            )
        };
        let mut tap = pickup();
        assert!(!tap.track(Input::Move(1, Point { x: 3.0, y: 3.0 })));
        assert!(tap.track(Input::Interrupt));
        assert_eq!(tap.drop_at, None);

        let mut drag = pickup();
        assert!(drag.track(Input::Release(1, Point { x: 9.0, y: 0.0 })));
        assert_eq!(drag.drop_at, Some(Point { x: 21.0, y: -9.0 }));
    }

    #[test]
    fn a_photo_larger_than_the_wall_stays_centered_on_each_constrained_axis() {
        let frame = Size {
            width: 120.0,
            height: 180.0,
        };
        let pointer = Point { x: 90.0, y: -120.0 };
        for (height, y) in [(160.0, -18.0), (300.0, -66.0)] {
            let wall = Size {
                width: 96.0,
                height,
            };
            let bounds = Bounds::new(&wall, &frame, 1.0, 0.0);
            assert_eq!(bounds.fit(pointer), Point { x: 0.0, y });
        }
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
