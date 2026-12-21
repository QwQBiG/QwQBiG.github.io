//! Read-only timer summary for the clock. A running dial takes precedence
//! over a paused one. Within either group the selected dial wins.
use crate::dom::window;
use js_sys::{Date, JSON, Reflect};
use std::borrow::Cow;
use ui::timer::{Fields, Mode, STORAGE_KEY, Snapshot, Status, elapsed, remaining};
use wasm_bindgen::JsValue;

struct Saved(JsValue);

impl Saved {
    fn field(&self, name: &str) -> Option<JsValue> {
        Reflect::get(&self.0, &name.into()).ok()
    }
}

impl Fields for Saved {
    fn child(&self, key: &str) -> Option<Self> {
        let value = self.field(key)?;
        (!value.is_null_or_undefined()).then_some(Self(value))
    }

    fn text(&self, key: &str) -> Option<Cow<'_, str>> {
        self.field(key)?.as_string().map(Cow::Owned)
    }

    fn number(&self, key: &str) -> Option<f64> {
        self.field(key)?.as_f64()
    }
}

pub(super) fn load() -> Option<Snapshot> {
    let raw = window()
        .local_storage()
        .ok()??
        .get_item(STORAGE_KEY)
        .ok()??;
    let saved = Saved(JSON::parse(&raw).ok()?);
    Snapshot::read(&saved, Date::now() as u64)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Summary {
    pub mode: Mode,
    pub status: Status,
    pub caption: String,
}

pub(super) fn summary(saved: &Snapshot, now: u64) -> Option<Summary> {
    let (mode, status, ms) = [
        (Mode::Countdown, saved.countdown),
        (Mode::Stopwatch, saved.stopwatch),
        (Mode::Precision, saved.precision),
    ]
    .into_iter()
    .filter(|(_, dial)| matches!(dial.status, Status::Running | Status::Paused))
    .filter_map(|(mode, dial)| {
        let ms = if mode == Mode::Countdown {
            let left = remaining(dial.base, dial.anchor, now);
            if left == 0 {
                return None;
            }
            left
        } else {
            elapsed(dial.base, dial.anchor, now)
        };
        Some((mode, dial.status, ms))
    })
    .min_by_key(|(mode, status, _)| (*status == Status::Paused, *mode != saved.mode))?;
    let label = match mode {
        _ if status == Status::Paused => "Paused",
        Mode::Countdown => "Countdown",
        Mode::Stopwatch => "Stopwatch",
        Mode::Precision => "Precision",
    };
    let mut caption = String::with_capacity(32);
    caption.push_str(label);
    caption.push_str(" · ");
    mode.append_readout(&mut caption, ms);
    Some(Summary {
        mode,
        status,
        caption,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::timer::Dial;

    #[test]
    fn countdown_yields_to_a_paused_watch_at_its_deadline() {
        let saved = Snapshot {
            mode: Mode::Precision,
            custom_seconds: 80,
            countdown: Dial {
                status: Status::Running,
                base: 80_000,
                anchor: Some(100_000),
            },
            stopwatch: Dial::default(),
            precision: Dial {
                status: Status::Paused,
                base: 3_661_999,
                anchor: None,
            },
        };
        assert_eq!(
            summary(&saved, 20_001).unwrap().caption,
            "Countdown · 01:20"
        );
        assert_eq!(
            summary(&saved, 100_000),
            Some(Summary {
                mode: Mode::Precision,
                status: Status::Paused,
                caption: "Paused · 01:01:01".into(),
            })
        );
    }

    #[test]
    fn selected_watch_breaks_ties_and_clock_rollback_cannot_extend_the_countdown() {
        let watch = Dial {
            status: Status::Running,
            base: 500,
            anchor: Some(500),
        };
        let mut saved = Snapshot {
            mode: Mode::Precision,
            custom_seconds: 3,
            countdown: Dial {
                status: Status::Running,
                base: 3_000,
                anchor: Some(103_000),
            },
            stopwatch: watch,
            precision: watch,
        };
        assert_eq!(summary(&saved, 3_100).unwrap().caption, "Precision · 00:03");
        saved.mode = Mode::Countdown;
        assert_eq!(summary(&saved, 3_100).unwrap().caption, "Countdown · 00:03");
        assert_eq!(summary(&saved, 103_000).unwrap().mode, Mode::Stopwatch);
        saved.stopwatch = Dial::default();
        saved.precision = Dial::default();
        assert_eq!(summary(&saved, 103_000), None);
    }
}
