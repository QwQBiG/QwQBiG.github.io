//! Times in the v1 snapshot are integer epoch milliseconds. A tick reads a
//! deadline or a start time, so throttled callbacks never lose elapsed time.
use serde::Serialize;
use serde_json::Value;

pub const STORAGE_KEY: &str = "iqwqi.focus-timer.v1";
const MAX_SECONDS: u64 = 99 * 60 + 59;
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Countdown,
    Stopwatch,
    Precision,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Countdown => "countdown",
            Self::Stopwatch => "stopwatch",
            Self::Precision => "precision",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "countdown" => Some(Self::Countdown),
            "stopwatch" => Some(Self::Stopwatch),
            "precision" => Some(Self::Precision),
            _ => None,
        }
    }

    pub fn from_hash(hash: &str) -> Option<Self> {
        Self::parse(hash.strip_prefix('#')?)
    }

    pub fn seconds(self, ms: u64) -> u64 {
        if self == Self::Countdown {
            ms.div_ceil(1000)
        } else {
            ms / 1000
        }
    }

    pub fn readout(self, ms: u64) -> String {
        let total = self.seconds(ms);
        let (minutes, seconds) = (total / 60, total % 60);
        if self == Self::Countdown || minutes < 60 {
            format!("{minutes:02}:{seconds:02}")
        } else {
            format!("{:02}:{:02}:{seconds:02}", minutes / 60, minutes % 60)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Idle,
    Running,
    Paused,
    Finished,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Countdown {
    pub status: Status,
    pub custom_seconds: u64,
    pub remaining_ms: u64,
    pub ends_at: Option<u64>,
}

impl Default for Countdown {
    fn default() -> Self {
        Self::idle(25 * 60)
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

    fn restore(data: &Value, preset: Option<u64>, now: u64) -> Option<Self> {
        let seconds = preset.or_else(|| integer(&data["customSeconds"]))?;
        if !(1..=MAX_SECONDS).contains(&seconds) {
            return None;
        }
        let mut timer = Self::idle(seconds);
        match data["status"].as_str()? {
            "idle" => {}
            "finished" => timer.finish(),
            status @ ("running" | "paused") => {
                let left = integer(&data["remainingMs"])?;
                if !(1..=timer.remaining_ms).contains(&left) {
                    return None;
                }
                timer.remaining_ms = left;
                timer.status = if status == "running" {
                    timer.ends_at = Some(integer(&data["endsAt"])?.min(now + left));
                    Status::Running
                } else {
                    Status::Paused
                };
            }
            _ => return None,
        }
        Some(timer)
    }
}

fn integer(value: &Value) -> Option<u64> {
    value.as_u64().filter(|n| *n <= MAX_SAFE_INTEGER)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stopwatch {
    pub status: Status,
    pub elapsed_ms: u64,
    pub started_at: Option<u64>,
}

impl Stopwatch {
    fn restore(data: &Value, now: u64) -> Option<Self> {
        let elapsed_ms = integer(&data["elapsedMs"])?;
        let (status, started_at) = match data["status"].as_str()? {
            "running" => (Status::Running, Some(integer(&data["startedAt"])?.min(now))),
            "paused" => (Status::Paused, None),
            _ => return None,
        };
        Some(Self {
            status,
            started_at,
            elapsed_ms,
        })
    }

    fn elapsed(self, now: u64) -> u64 {
        let since_start = now.saturating_sub(self.started_at.unwrap_or(now));
        (self.elapsed_ms + since_start).min(MAX_SAFE_INTEGER)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct Timer {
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
        let name = saved["mode"].as_str().unwrap_or_default();
        // Original single-timer saves stored a preset, even when a different
        // custom duration was present in the same object.
        let preset = match name {
            "focus" => Some(1500),
            "short" => Some(300),
            "long" => Some(900),
            _ => None,
        };
        let mut state = if preset.is_some() || (name == "countdown" && saved["countdown"].is_null())
        {
            Self {
                countdown: Countdown::restore(&saved, preset, now).unwrap_or_default(),
                ..Self::default()
            }
        } else if let Some(mode) = Mode::parse(name) {
            Self {
                mode,
                countdown: Countdown::restore(&saved["countdown"], None, now).unwrap_or_default(),
                stopwatch: Stopwatch::restore(&saved["stopwatch"], now).unwrap_or_default(),
                precision: Stopwatch::restore(&saved["precision"], now).unwrap_or_default(),
            }
        } else {
            return Self::default();
        };
        state.tick(now);
        state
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
            Mode::Countdown => {
                let left = self.countdown.remaining_ms;
                self.countdown
                    .ends_at
                    .map_or(left, |end| end.saturating_sub(now).min(left))
            }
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
