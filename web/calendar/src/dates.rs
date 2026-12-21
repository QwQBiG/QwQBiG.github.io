//! Civil date arithmetic, selection and keyboard navigation. These operations
//! never use an elapsed duration to represent a day, including across DST.
use chrono::{Datelike, Days, Months, NaiveDate};

pub(super) const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub(super) const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

pub(super) fn date_label(day: NaiveDate) -> String {
    format!(
        "{} {}, {:04}",
        MONTH_NAMES[day.month0() as usize],
        day.day(),
        day.year()
    )
}
pub(super) fn parse_date(s: &str) -> Option<NaiveDate> {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, v)| i == 4 || i == 7 || v.is_ascii_digit())
    {
        return None;
    }
    let y = s[..4].parse().ok()?;
    if y == 0 {
        return None;
    }
    NaiveDate::from_ymd_opt(y, s[5..7].parse().ok()?, s[8..].parse().ok()?)
}

pub(super) fn season(day: NaiveDate) -> &'static str {
    ["winter", "spring", "summer", "autumn"][(day.month() % 12 / 3) as usize]
}

fn supported(day: &NaiveDate) -> bool {
    (1..=9999).contains(&day.year())
}

pub(super) fn shift_month(day: NaiveDate, delta: i32) -> Option<NaiveDate> {
    let months = Months::new(delta.unsigned_abs());
    if delta < 0 {
        day.checked_sub_months(months)
    } else {
        day.checked_add_months(months)
    }
    .filter(supported)
}

fn shift_day(day: NaiveDate, delta: i32) -> Option<NaiveDate> {
    let days = Days::new(delta.unsigned_abs().into());
    if delta < 0 {
        day.checked_sub_days(days)
    } else {
        day.checked_add_days(days)
    }
    .filter(supported)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Selection {
    Today,
    Pinned(NaiveDate),
}

impl Selection {
    pub fn from_hash(hash: &str) -> Self {
        hash.strip_prefix('#')
            .and_then(parse_date)
            .map_or(Self::Today, Self::Pinned)
    }

    pub fn day(self, today: NaiveDate) -> NaiveDate {
        match self {
            Self::Today => today,
            Self::Pinned(day) => day,
        }
    }
}

/// Distinguish unrelated keys from a handled key that reaches a date limit.
pub(super) enum Step {
    Days(i32),
    Months(i32),
}

impl Step {
    pub fn from_key(key: &str, shift: bool) -> Option<Self> {
        let months = if shift { 12 } else { 1 };
        Some(match key {
            "ArrowLeft" => Self::Days(-1),
            "ArrowRight" => Self::Days(1),
            "ArrowUp" => Self::Days(-7),
            "ArrowDown" => Self::Days(7),
            "PageUp" => Self::Months(-months),
            "PageDown" => Self::Months(months),
            _ => return None,
        })
    }

    pub fn apply(self, day: NaiveDate) -> Option<NaiveDate> {
        match self {
            Self::Days(n) => shift_day(day, n),
            Self::Months(n) => shift_month(day, n),
        }
    }
}

pub(super) struct MonthGrid {
    first: NaiveDate,
    leading: u32,
}

impl MonthGrid {
    pub fn new(day: NaiveDate) -> Self {
        let first = day.with_day(1).unwrap();
        Self {
            first,
            leading: first.weekday().num_days_from_monday(),
        }
    }

    pub fn date(&self, cell: usize) -> Option<NaiveDate> {
        shift_day(self.first, cell as i32 - self.leading as i32)
    }

    // Dates from an adjacent month require a new grid before moving focus.
    pub fn index(&self, day: NaiveDate) -> Option<usize> {
        (self.first.year() == day.year() && self.first.month() == day.month())
            .then_some((self.leading + day.day0()) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragments_require_real_padded_civil_dates() {
        for invalid in [
            "0000-01-01",
            "1900-02-29",
            "2026-04-31",
            "2026-1-05",
            "2026-12-03x",
            "１２-04-30",
            "+012-01-01",
        ] {
            assert_eq!(parse_date(invalid), None);
        }
        assert_eq!(
            date_label(parse_date("0001-01-02").unwrap()),
            "January 2, 0001"
        );
        assert_eq!(parse_date("2000-02-29").unwrap().ordinal(), 60);
    }

    #[test]
    fn month_navigation_clamps_leap_days_and_stays_in_range() {
        assert_eq!(
            shift_month(parse_date("2024-01-31").unwrap(), 1),
            parse_date("2024-02-29")
        );
        assert_eq!(
            shift_month(parse_date("2024-02-29").unwrap(), 12),
            parse_date("2025-02-28")
        );
        for (iso, delta) in [("0001-01-01", -1), ("9999-12-31", 1)] {
            let edge = parse_date(iso).unwrap();
            assert_eq!(shift_month(edge, delta), None);
            assert_eq!(shift_day(edge, delta), None);
        }
    }

    #[test]
    fn artwork_changes_on_march_june_september_and_december() {
        for (month, name) in [(3, "spring"), (6, "summer"), (9, "autumn"), (12, "winter")] {
            let first = NaiveDate::from_ymd_opt(2026, month, 1).unwrap();
            assert_eq!(season(first), name);
            assert_ne!(season(shift_day(first, -1).unwrap()), name);
        }
    }

    #[test]
    fn explicit_today_links_stay_pinned_at_midnight() {
        let today = parse_date("2024-02-29").unwrap();
        let tomorrow = parse_date("2024-03-01").unwrap();
        let pinned = Selection::from_hash("#2024-02-29");
        assert_eq!(pinned.day(today), today);
        assert_eq!(pinned.day(tomorrow), today);
        for hash in ["", "#", "#2023-02-29"] {
            let follow = Selection::from_hash(hash);
            assert_eq!(follow.day(today), today);
            assert_eq!(follow.day(tomorrow), tomorrow);
        }
    }

    #[test]
    fn monday_grid_maps_focus_and_leaves_unsupported_cells_empty() {
        let leap = parse_date("2024-02-29").unwrap();
        let grid = MonthGrid::new(leap);
        assert_eq!(grid.date(0), parse_date("2024-01-29"));
        assert_eq!(grid.index(leap), Some(31));
        assert_eq!(grid.date(31), Some(leap));
        assert_eq!(grid.date(32), parse_date("2024-03-01"));
        assert_eq!(grid.index(grid.date(32).unwrap()), None);
        let last = parse_date("9999-12-31").unwrap();
        let grid = MonthGrid::new(last);
        let end = grid.index(last).unwrap();
        assert_eq!(grid.date(end), Some(last));
        assert_eq!(grid.date(end + 1), None);
    }

    #[test]
    fn keyboard_steps_distinguish_ignored_keys_and_date_limits() {
        let leap = parse_date("2024-02-29").unwrap();
        let step = |key, shift| Step::from_key(key, shift).unwrap().apply(leap);
        assert_eq!(step("ArrowUp", false), parse_date("2024-02-22"));
        assert_eq!(step("ArrowRight", false), parse_date("2024-03-01"));
        assert_eq!(step("PageDown", false), parse_date("2024-03-29"));
        assert_eq!(step("PageDown", true), parse_date("2025-02-28"));
        assert!(Step::from_key("Enter", false).is_none());
        let first = parse_date("0001-01-01").unwrap();
        assert_eq!(Step::from_key("PageUp", true).unwrap().apply(first), None);
    }
}
