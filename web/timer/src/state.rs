//! Times in the v1 snapshot are integer epoch milliseconds. A tick reads a
//! deadline or a start time, so throttled callbacks never lose elapsed time.
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::borrow::Cow;
use ui::timer::{DEFAULT_SECONDS, Dial, Fields, Snapshot, elapsed, remaining};
pub use ui::timer::{Mode, STORAGE_KEY, Status};

struct Saved<'a>(&'a Value);

impl Fields for Saved<'_> {
    fn child(&self, key: &str) -> Option<Self> {
        let value = self.0.get(key)?;
        (!value.is_null()).then_some(Self(value))
    }

    fn text(&self, key: &str) -> Option<Cow<'_, str>> {
        self.0.get(key)?.as_str().map(Cow::Borrowed)
    }

    fn number(&self, key: &str) -> Option<f64> {
        self.0.get(key)?.as_f64()
    }
}

fn write_mode<S: Serializer>(mode: &Mode, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(mode.name())
}

fn write_status<S: Serializer>(status: &Status, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(status.name())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Countdown {
    #[serde(serialize_with = "write_status")]
    pub status: Status,
    pub custom_seconds: u64,
    pub remaining_ms: u64,
    pub ends_at: Option<u64>,
}

impl Default for Countdown {
    fn default() -> Self {
        Self::idle(DEFAULT_SECONDS)
    }
}

impl Countdown {
    fn idle(seconds: u64) -> Self {
        Self {
            status: Status::Idle,
            custom_seconds: seconds,
            remaining_ms: seconds * 1000,
            ends_at: None,
        }
    }

    fn finish(&mut self) {
        self.status = Status::Finished;
        self.remaining_ms = 0;
        self.ends_at = None;
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stopwatch {
    #[serde(serialize_with = "write_status")]
    pub status: Status,
    pub elapsed_ms: u64,
    pub started_at: Option<u64>,
}

impl From<Dial> for Stopwatch {
    fn from(dial: Dial) -> Self {
        Self {
            status: dial.status,
            elapsed_ms: dial.base,
            started_at: dial.anchor,
        }
    }
}

impl Stopwatch {
    fn elapsed(self, now: u64) -> u64 {
        elapsed(self.elapsed_ms, self.started_at, now)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct Timer {
    #[serde(serialize_with = "write_mode")]
    pub mode: Mode,
    pub countdown: Countdown,
    pub stopwatch: Stopwatch,
    pub precision: Stopwatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Update {
    Frame,
    Delay(u64),
}

impl Timer {
    pub fn restore(raw: &str, now: u64) -> Self {
        let Ok(saved) = serde_json::from_str::<Value>(raw) else {
            return Self::default();
        };
        let Some(snapshot) = Snapshot::read(&Saved(&saved), now) else {
            return Self::default();
        };
        Self {
            mode: snapshot.mode,
            countdown: Countdown {
                status: snapshot.countdown.status,
                custom_seconds: snapshot.custom_seconds,
                remaining_ms: snapshot.countdown.base,
                ends_at: snapshot.countdown.anchor,
            },
            stopwatch: snapshot.stopwatch.into(),
            precision: snapshot.precision.into(),
        }
    }

    pub fn status(&self, mode: Mode) -> Status {
        match mode {
            Mode::Countdown => self.countdown.status,
            Mode::Stopwatch => self.stopwatch.status,
            Mode::Precision => self.precision.status,
        }
    }

    pub fn time(&self, now: u64) -> u64 {
        match self.mode {
            Mode::Countdown => remaining(self.countdown.remaining_ms, self.countdown.ends_at, now),
            Mode::Stopwatch => self.stopwatch.elapsed(now),
            Mode::Precision => self.precision.elapsed(now),
        }
    }

    pub fn set_duration(&mut self, minutes: u64, seconds: u64) -> Result<(), &'static str> {
        if minutes > 99 {
            return Err("Enter 0 to 99 minutes.");
        }
        if seconds > 59 {
            return Err("Enter 0 to 59 seconds.");
        }
        let duration = minutes * 60 + seconds;
        if duration == 0 {
            return Err("Choose at least one second.");
        }
        if self.mode == Mode::Countdown && self.countdown.status == Status::Idle {
            self.countdown = Countdown::idle(duration);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        match self.mode {
            Mode::Countdown => self.countdown = Countdown::idle(self.countdown.custom_seconds),
            Mode::Stopwatch => self.stopwatch = Stopwatch::default(),
            Mode::Precision => self.precision = Stopwatch::default(),
        }
    }

    pub fn toggle(&mut self, now: u64) {
        if self.mode == Mode::Countdown {
            let left = self.time(now);
            let timer = &mut self.countdown;
            if timer.status == Status::Running {
                if left == 0 {
                    timer.finish();
                } else {
                    timer.status = Status::Paused;
                    timer.remaining_ms = left;
                    timer.ends_at = None;
                }
            } else {
                if timer.status == Status::Finished {
                    *timer = Countdown::idle(timer.custom_seconds);
                }
                timer.status = Status::Running;
                timer.ends_at = Some(now + timer.remaining_ms);
            }
            return;
        }
        let watch = if self.mode == Mode::Precision {
            &mut self.precision
        } else {
            &mut self.stopwatch
        };
        if watch.status == Status::Running {
            watch.elapsed_ms = watch.elapsed(now);
            watch.started_at = None;
            watch.status = Status::Paused;
        } else {
            watch.started_at = Some(now);
            watch.status = Status::Running;
        }
    }

    /// Returns lateness only on the transition to finished. A resumed tab
    /// can decide whether the chime is still relevant without replaying it.
    pub fn tick(&mut self, now: u64) -> Option<u64> {
        let late = now.checked_sub(self.countdown.ends_at?)?;
        self.countdown.finish();
        Some(late)
    }

    pub fn next_update(&self, now: u64, hidden: bool) -> Option<Update> {
        let deadline = self.countdown.ends_at.map(|end| end.saturating_sub(now));
        if hidden || self.status(self.mode) != Status::Running {
            return deadline.map(Update::Delay);
        }
        let ms = self.time(now);
        let delay = match self.mode {
            Mode::Precision => return Some(Update::Frame),
            Mode::Countdown => ms.saturating_sub(1) % 1000 + 1,
            Mode::Stopwatch => 1000 - ms % 1000,
        };
        Some(Update::Delay(delay.min(deadline.unwrap_or(delay))))
    }
}
