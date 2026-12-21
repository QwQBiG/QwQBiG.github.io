//! The homepage and the timer read the same v1 snapshot. Keep the wire names,
//! legacy presets and clock arithmetic here, independent of the JSON parser.
use std::{borrow::Cow, fmt::Write};

pub const STORAGE_KEY: &str = "iqwqi.focus-timer.v1";
pub const DEFAULT_SECONDS: u64 = 25 * 60;
const MAX_SECONDS: u64 = 99 * 60 + 59;
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    #[default]
    Countdown,
    Stopwatch,
    Precision,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Countdown, Self::Stopwatch, Self::Precision];

    pub fn name(self) -> &'static str {
        match self {
            Self::Countdown => "countdown",
            Self::Stopwatch => "stopwatch",
            Self::Precision => "precision",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == value)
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
        let mut text = String::with_capacity(8);
        self.append_readout(&mut text, ms);
        text
    }

    pub fn append_readout(self, text: &mut String, ms: u64) {
        let total = self.seconds(ms);
        let (minutes, seconds) = (total / 60, total % 60);
        if self == Self::Countdown || minutes < 60 {
            let _ = write!(text, "{minutes:02}:{seconds:02}");
        } else {
            let _ = write!(text, "{:02}:{:02}:{seconds:02}", minutes / 60, minutes % 60);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Running,
    Paused,
    Finished,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Finished => "finished",
        }
    }
}

/// The homepage uses the browser's JSON parser. The editable timer uses serde.
pub trait Fields: Sized {
    /// Missing and null fields both denote an absent dial.
    fn child(&self, key: &str) -> Option<Self>;
    fn text(&self, key: &str) -> Option<Cow<'_, str>>;
    fn number(&self, key: &str) -> Option<f64>;
}

fn integer(data: &impl Fields, key: &str) -> Option<u64> {
    let n = data.number(key)?;
    ((0.0..=MAX_SAFE_INTEGER as f64).contains(&n) && n == (n as u64) as f64).then_some(n as u64)
}

pub fn remaining(base: u64, end: Option<u64>, now: u64) -> u64 {
    end.map_or(base, |end| end.saturating_sub(now).min(base))
}

pub fn elapsed(base: u64, start: Option<u64>, now: u64) -> u64 {
    let since_start = now.saturating_sub(start.unwrap_or(now));
    base.saturating_add(since_start).min(MAX_SAFE_INTEGER)
}

/// A running countdown is anchored to its deadline, a running watch to its start.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Dial {
    pub status: Status,
    pub base: u64,
    pub anchor: Option<u64>,
}

impl Dial {
    fn countdown(data: &impl Fields, preset: Option<u64>, now: u64) -> Option<(u64, Self)> {
        let seconds = preset.or_else(|| integer(data, "customSeconds"))?;
        if !(1..=MAX_SECONDS).contains(&seconds) {
            return None;
        }
        let duration = seconds * 1000;
        let remaining = || integer(data, "remainingMs").filter(|n| (1..=duration).contains(n));
        let (status, base, anchor) = match data.text("status")?.as_ref() {
            "idle" => (Status::Idle, duration, None),
            "finished" => (Status::Finished, 0, None),
            "paused" => (Status::Paused, remaining()?, None),
            "running" => {
                let left = remaining()?;
                let end = integer(data, "endsAt")?.min(now.saturating_add(left));
                if end <= now {
                    (Status::Finished, 0, None)
                } else {
                    (Status::Running, left, Some(end))
                }
            }
            _ => return None,
        };
        Some((
            seconds,
            Self {
                status,
                base,
                anchor,
            },
        ))
    }

    fn watch(data: &impl Fields, now: u64) -> Option<Self> {
        let base = integer(data, "elapsedMs")?;
        let (status, anchor) = match data.text("status")?.as_ref() {
            "running" => (Status::Running, Some(integer(data, "startedAt")?.min(now))),
            "paused" => (Status::Paused, None),
            _ => return None,
        };
        Some(Self {
            status,
            base,
            anchor,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub mode: Mode,
    pub custom_seconds: u64,
    pub countdown: Dial,
    pub stopwatch: Dial,
    pub precision: Dial,
}

impl Snapshot {
    pub fn read(saved: &impl Fields, now: u64) -> Option<Self> {
        let name = saved.text("mode")?;
        // Flat presets take precedence over any stale custom duration.
        let preset = match name.as_ref() {
            "focus" => Some(DEFAULT_SECONDS),
            "short" => Some(300),
            "long" => Some(900),
            _ => None,
        };
        let nested = saved.child("countdown");
        let flat = preset.is_some() || (name == "countdown" && nested.is_none());
        let (mode, countdown, stopwatch, precision) = if flat {
            (
                Mode::Countdown,
                Dial::countdown(saved, preset, now),
                None,
                None,
            )
        } else {
            (
                Mode::parse(&name)?,
                nested.and_then(|d| Dial::countdown(&d, None, now)),
                saved.child("stopwatch").and_then(|d| Dial::watch(&d, now)),
                saved.child("precision").and_then(|d| Dial::watch(&d, now)),
            )
        };
        // A damaged dial must not discard the other two.
        let (custom_seconds, countdown) = countdown.unwrap_or((
            DEFAULT_SECONDS,
            Dial {
                base: DEFAULT_SECONDS * 1000,
                ..Dial::default()
            },
        ));
        Some(Self {
            mode,
            custom_seconds,
            countdown,
            stopwatch: stopwatch.unwrap_or_default(),
            precision: precision.unwrap_or_default(),
        })
    }
}
