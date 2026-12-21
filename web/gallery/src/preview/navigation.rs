//! Navigation follows the latest request, even if an earlier photo is still
//! visible. A retry for the same index also gets a new identity.
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Request {
    pub index: usize,
    serial: u32,
}

impl Request {
    pub fn adjacent(self, count: usize, forward: bool) -> Option<usize> {
        (count > 1).then(|| (self.index + if forward { 1 } else { count - 1 }) % count)
    }
}

#[derive(Default)]
pub(super) struct Pager {
    requested: Cell<Request>,
    loading: Cell<bool>,
}

impl Pager {
    pub fn select(&self, index: usize) -> Request {
        let request = Request {
            index,
            serial: self.requested.get().serial.wrapping_add(1),
        };
        self.requested.set(request);
        self.loading.set(true);
        request
    }

    pub fn current(&self) -> Request {
        self.requested.get()
    }

    pub fn pending(&self) -> Option<Request> {
        self.loading.get().then(|| self.current())
    }

    pub fn cancel(&self) -> Option<Request> {
        self.loading.take().then(|| self.current())
    }

    pub fn complete(&self, request: Request) -> bool {
        self.current() == request && self.loading.take()
    }
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(super) enum Gesture {
    #[default]
    Idle,
    Touch {
        id: i32,
        x: i32,
        y: i32,
    },
    Swiped,
}

impl Gesture {
    pub fn release(&mut self, pointer: i32, end_x: i32, end_y: i32) -> Option<bool> {
        let Self::Touch { id, x, y } = *self else {
            return None;
        };
        if id != pointer {
            return None;
        }
        let direction = swipe(end_x - x, end_y - y);
        *self = if direction.is_some() {
            Self::Swiped
        } else {
            Self::Idle
        };
        direction
    }

    pub fn suppresses_click(self, detail: i32) -> bool {
        self == Self::Swiped && detail != 0
    }
}

fn swipe(dx: i32, dy: i32) -> Option<bool> {
    (dx.abs() >= 48 && dx.abs() * 2 >= dy.abs() * 3).then_some(dx < 0)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_stale_result_cannot_clear_a_retry_for_the_same_photo() {
        let pager = Pager::default();
        let old = pager.select(3);
        assert_eq!(pager.cancel(), Some(old));
        assert!(!pager.complete(old));
        let retry = pager.select(3);
        assert!(!pager.complete(old));
        assert_eq!(pager.pending(), Some(retry));
        assert!(pager.complete(retry));
        assert!(!pager.complete(retry));
        assert_eq!(pager.pending(), None);
        assert_eq!(pager.current().adjacent(7, true), Some(4));
    }

    #[test]
    fn paging_requires_an_intentional_horizontal_swipe() {
        assert_eq!(swipe(-48, 32), Some(true));
        assert_eq!(swipe(48, -32), Some(false));
        assert_eq!(swipe(-47, 0), None);
        assert_eq!(swipe(48, 33), None);
        assert_eq!(swipe(0, -90), None);
    }

    #[test]
    fn only_the_touch_owner_can_swipe_and_keyboard_clicks_still_work() {
        let mut gesture = Gesture::Touch {
            id: 1,
            x: 100,
            y: 10,
        };
        assert_eq!(gesture.release(2, 40, 10), None);
        assert_eq!(gesture.release(1, 40, 10), Some(true));
        assert_eq!(gesture.release(1, 40, 10), None);
        assert!(gesture.suppresses_click(1));
        assert!(!gesture.suppresses_click(0));
        let mut cancelled = Gesture::Idle;
        assert_eq!(cancelled.release(1, 40, 10), None);
        assert!(!cancelled.suppresses_click(1));
    }
}
