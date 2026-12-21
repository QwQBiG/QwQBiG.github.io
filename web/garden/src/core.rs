//! Daily Green v1. The public date, not a repository commit or device clock
//! setting, selects each specimen. Existing links and saved dates depend on it.
use chrono::{Datelike, NaiveDate as Date, TimeDelta};
use sha2::{Digest, Sha256};

pub const SPECIES: [&str; 6] = [
    "Mint",
    "Clover",
    "Cactus",
    "Sunflower",
    "Lily of the valley",
    "Sensitive plant",
];
pub const VISITORS: [&str; 4] = [
    "Snail courier",
    "Night moth",
    "Ladybird scout",
    "Window cat",
];
pub const WEATHER: [&str; 4] = ["clear", "rain", "mist", "breeze"];

pub fn parse(s: &str) -> Option<Date> {
    // Reject signed, short and non-ASCII dates before accessing byte offsets.
    if s.len() != 10
        || !s.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
    {
        return None;
    }
    let year = s[..4].parse().ok()?;
    Date::from_ymd_opt(year, s[5..7].parse().ok()?, s[8..].parse().ok()?).filter(|_| year > 0)
}

pub fn shift(date: Date, days: i64) -> Option<Date> {
    date.checked_add_signed(TimeDelta::try_days(days)?)
        .filter(|d| (1..=9999).contains(&d.year()))
}

pub fn shanghai(ms: i64) -> Date {
    // This is only used for the current day. Historical links are calendar
    // dates and never go through a time zone conversion.
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap()
        .naive_utc()
        .checked_add_signed(TimeDelta::hours(8))
        .unwrap()
        .date()
}

fn seed(prefix: &str, iso: &str) -> [u8; 32] {
    Sha256::new()
        .chain_update(prefix)
        .chain_update(iso)
        .finalize()
        .into()
}

fn draw(bytes: &[u8; 32], n: u64) -> u8 {
    (u64::from_be_bytes(bytes[..8].try_into().unwrap()) % n) as u8
}

#[derive(Debug, Clone, Copy)]
pub struct Plant {
    pub kind: usize,
    pub moon: bool,
    pub leaves: u8,
    prefix: [u8; 3],
}

impl Plant {
    pub fn on(date: Date) -> Self {
        let iso = date.to_string();
        let digest = seed("daily-green-garden-v1:", &iso);
        Self {
            kind: draw(&digest, 6) as usize,
            moon: digest[8] & 31 == 0,
            leaves: 2 + draw(&seed("daily-green-v1:", &iso), 5),
            prefix: [digest[0], digest[1], digest[2]],
        }
    }

    pub fn id(&self, date: Date) -> String {
        let [a, b, c] = self.prefix;
        format!(
            "DG-{}-{a:02x}{b:02x}{c:02x}",
            date.to_string().replace('-', "")
        )
    }
}

pub fn moonlit(date: Date) -> Option<Date> {
    // Prefer a past date, even when a future one is closer.
    [-1, 1].into_iter().find_map(|step| {
        (1..=120)
            .map_while(|i| shift(date, step * i))
            .find(|d| seed("daily-green-garden-v1:", &d.to_string())[8] & 31 == 0)
    })
}

#[derive(Clone, Copy)]
pub struct Room {
    pub weather: usize,
    pub visitor: usize,
    pub note: usize,
}

impl Room {
    pub fn on(date: Date) -> Self {
        let digest = seed("daily-green-atmosphere-v1:", &date.to_string());
        Self {
            weather: usize::from(digest[0] % 4),
            visitor: usize::from(digest[1] % 4),
            note: usize::from(digest[2] % 3),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Goal {
    Plant(usize),
    Weather(usize),
    Visitor(usize),
}

impl Goal {
    pub fn matches(self, plant: Plant, room: Room) -> bool {
        match self {
            Self::Plant(i) => plant.kind == i,
            Self::Weather(i) => room.weather == i,
            Self::Visitor(i) => room.visitor == i,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Plant(i) => [
                "Find some mint",
                "Find a pot of clover",
                "Find a cactus",
                "Find a sunflower",
                "Find lily of the valley",
                "Find a sensitive plant",
            ][i]
                .into(),
            Self::Weather(i) => format!(
                "Find {}",
                ["a sunny day", "a rainy day", "a misty day", "a breezy day"][i]
            ),
            Self::Visitor(i) => format!("Meet the {}", VISITORS[i].to_ascii_lowercase()),
        }
    }

    pub fn clue(self, from: Date) -> Option<Date> {
        (1..=90)
            .flat_map(|n| [-n, n])
            .filter_map(|delta| shift(from, delta))
            .find(|&date| self.matches(Plant::on(date), Room::on(date)))
    }
}

pub struct Hunt {
    today: Date,
    pub goals: [Goal; 3],
    pub found: [bool; 3],
}

impl Hunt {
    pub fn new(today: Date) -> Self {
        let m = today.month() as usize;
        let d = today.day() as usize;
        Self {
            today,
            goals: [
                Goal::Plant((m + d) % 6),
                Goal::Weather((d * 7 + m) % 4),
                Goal::Visitor((d + m * 3) % 4),
            ],
            found: [false; 3],
        }
    }

    pub fn visit(&mut self, today: Date, plant: Plant, room: Room) {
        if self.today != today {
            *self = Self::new(today);
        }
        for (found, goal) in self.found.iter_mut().zip(self.goals) {
            *found |= goal.matches(plant, room);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_bookmarks_keep_their_specimens() {
        for (iso, kind, leaves, moon, id, weather, visitor) in [
            ("0001-01-01", 3, 6, false, "DG-00010101-981bab", "clear", 0),
            ("2024-02-29", 4, 3, false, "DG-20240229-6a4ca7", "mist", 1),
            ("2026-11-07", 2, 2, true, "DG-20261107-2ca7fa", "mist", 0),
            ("2026-11-18", 0, 4, false, "DG-20261118-b2a5b0", "mist", 2),
            ("2026-11-19", 1, 4, false, "DG-20261119-2be690", "mist", 0),
            ("9999-12-31", 0, 6, false, "DG-99991231-dc55ac", "clear", 1),
        ] {
            let date = parse(iso).unwrap();
            let plant = Plant::on(date);
            let room = Room::on(date);
            assert_eq!((plant.kind, plant.leaves, plant.moon), (kind, leaves, moon));
            assert_eq!(plant.id(date), id);
            assert_eq!((WEATHER[room.weather], room.visitor), (weather, visitor));
        }
    }

    #[test]
    fn dates_and_moonlight_respect_calendar_boundaries() {
        for invalid in [
            "",
            "0000-01-01",
            "2000-1-01",
            "1900-02-29",
            "2026-11-31",
            "2026-11-+1",
            "错的日期",
        ] {
            assert!(parse(invalid).is_none());
        }
        let first = parse("0001-01-01").unwrap();
        assert!(shift(first, -1).is_none());
        assert!(shift(parse("9999-12-31").unwrap(), 1).is_none());
        assert!(moonlit(first).is_some_and(|d| d > first));
        assert_eq!(moonlit(parse("2026-11-18").unwrap()), parse("2026-11-07"));
        assert_ne!(moonlit(parse("2026-11-07").unwrap()), parse("2026-11-07"));
    }

    #[test]
    fn clues_are_solvable_and_reset_at_shanghai_midnight() {
        let midnight = parse("2026-11-18")
            .unwrap()
            .and_hms_opt(16, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp_millis();
        let today = shanghai(midnight - 1);
        let next = shanghai(midnight);
        assert_eq!(Some(today), parse("2026-11-18"));
        assert_eq!(Some(next), shift(today, 1));
        let mut hunt = Hunt::new(today);
        for goal in hunt.goals {
            let day = goal.clue(today).unwrap();
            assert!((1..=90).contains(&(day - today).num_days().abs()));
            hunt.visit(today, Plant::on(day), Room::on(day));
        }
        assert_eq!(hunt.found, [true; 3]);
        hunt.visit(next, Plant::on(today), Room::on(today));
        assert_eq!(
            hunt.found,
            hunt.goals
                .map(|g| g.matches(Plant::on(today), Room::on(today)))
        );
        assert_ne!(hunt.found, [true; 3]);
    }
}
