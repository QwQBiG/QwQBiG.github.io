//! Shared by the inline homepage entry and the full clock and calendar.
//! Early taps select an absolute month, so the heading and link agree before
//! the interactive grid arrives and the main module never replays a click.
use crate::by_id;
use js_sys::Date;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const CALENDAR: &str = "/calendar/";

// Months since January 0001. Calendar arithmetic never crosses a DST boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Month(u32);

impl Month {
    // Only the startup entry writes this handoff. A normal visit always
    // starts at the local month, including across a midnight during loading.
    const SELECTION: &str = "data-selected-month";

    const LAST: Self = Self(9999 * 12 - 1);

    pub fn local(now: &Date) -> Self {
        Self((now.get_full_year() - 1) * 12 + now.get_month())
    }

    pub fn year(self) -> u32 {
        self.0 / 12 + 1
    }

    pub fn name(self) -> &'static str {
        MONTHS[(self.0 % 12) as usize]
    }

    pub fn shifted(self, delta: i32) -> Option<Self> {
        let index = self.0.checked_add_signed(delta)?;
        (index <= Self::LAST.0).then_some(Self(index))
    }

    fn days(self) -> u32 {
        let year = self.year();
        match self.0 % 12 + 1 {
            2 if year.is_multiple_of(4)
                && (!year.is_multiple_of(100) || year.is_multiple_of(400)) =>
            {
                29
            }
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    pub fn layout(self) -> (u32, u32) {
        // January 1, 0001 was a Monday. Add leap days from complete years.
        let years = self.year() - 1;
        let jan = years + years / 4 - years / 100 + years / 400;
        let preceding: u32 = (self.0 / 12 * 12..self.0).map(|n| Month(n).days()).sum();
        let leading = (jan + preceding) % 7;
        (leading, (leading + self.days()).div_ceil(7))
    }

    pub fn cell(self, day: i32) -> Option<(Self, u32)> {
        if day < 1 {
            let prev = self.shifted(-1)?;
            Some((prev, prev.days().checked_add_signed(day)?))
        } else if day as u32 > self.days() {
            Some((self.shifted(1)?, day as u32 - self.days()))
        } else {
            Some((self, day as u32))
        }
    }

    pub fn href(self, day: u32) -> String {
        format!(
            "{CALENDAR}#{:04}-{:02}-{day:02}",
            self.year(),
            self.0 % 12 + 1
        )
    }

    fn selected(value: &str) -> Option<Self> {
        let month = Self(value.parse().ok()?);
        (month <= Self::LAST).then_some(month)
    }

    pub fn take_selection() -> Option<Self> {
        let title = by_id("calendar-month-year");
        let value = title.get_attribute(Self::SELECTION)?;
        let _ = title.remove_attribute(Self::SELECTION);
        Self::selected(&value)
    }

    pub fn select_early(delta: i32) {
        let today = Self::local(&Date::new_0());
        if let Some(month) = Self::take_selection().unwrap_or(today).shifted(delta) {
            let title = by_id("calendar-month-year");
            let _ = title.set_attribute(Self::SELECTION, &month.0.to_string());
            month.paint_header(today);
        }
    }

    pub fn paint_header(self, today: Self) {
        let month = self;
        let title = by_id("calendar-month-year");
        let label = format!("{} {}", month.name(), month.year());
        if title.text_content().as_deref() != Some(&label) {
            title.set_text_content(Some(&label));
        }
        let first = month.href(1);
        let _ = title.set_attribute("href", if month == today { CALENDAR } else { &first });
        let _ = title.set_attribute("aria-label", &format!("Open calendar for {label}"));
        for (id, limit) in [("prev-month", Month(0)), ("next-month", Month::LAST)] {
            let button = by_id(id);
            let disabled = month == limit;
            let _ = button.toggle_attribute_with_force("disabled", disabled);
            let _ = button
                .style()
                .set_property("opacity", if disabled { "0.3" } else { "1" });
            let _ = button
                .style()
                .set_property("cursor", if disabled { "not-allowed" } else { "pointer" });
        }
    }
}

fn replace_text(id: &str, value: &str) {
    let node = by_id(id);
    if node.text_content().as_deref() != Some(value) {
        node.set_text_content(Some(value));
    }
}

pub fn paint_digits(now: &Date) {
    replace_text(
        "clock-time",
        &format!("{:02}:{:02}", now.get_hours(), now.get_minutes()),
    );
    replace_text("clock-seconds", &format!(":{:02}", now.get_seconds()));
}

pub fn date_label(now: &Date) -> String {
    format!(
        "{}, {} {:02}",
        WEEKDAYS[now.get_day() as usize],
        Month::local(now).name(),
        now.get_date()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn month(year: u32, month: u32) -> Month {
        Month((year - 1) * 12 + month - 1)
    }

    #[test]
    fn monday_grid_handles_leap_days_and_variable_rows() {
        assert_eq!(month(1900, 2).days(), 28);
        assert_eq!(month(2000, 2).days(), 29);
        assert_eq!(month(2021, 2).layout(), (0, 4));
        assert_eq!(month(2026, 12).layout(), (1, 5));
        assert_eq!(month(2026, 8).layout(), (5, 6));
    }

    #[test]
    fn adjacent_dates_respect_year_and_month_limits() {
        assert_eq!(month(2024, 3).cell(0), Some((month(2024, 2), 29)));
        assert_eq!(month(2025, 12).cell(32), Some((month(2026, 1), 1)));
        assert_eq!(Month(0).cell(0), None);
        assert_eq!(Month::LAST.cell(32), None);
        assert_eq!(Month(0).href(1), "/calendar/#0001-01-01");
    }

    #[test]
    fn earlier_taps_preserve_the_requested_month_through_year_changes() {
        let today = month(2026, 12);
        let next = today.shifted(1).unwrap();
        let restored = Month::selected(&next.0.to_string()).unwrap();
        assert_eq!(restored.href(1), "/calendar/#2027-01-01");
        assert_eq!(restored.shifted(-2), Some(month(2026, 11)));
        assert_eq!(Month::selected("119999"), None);
        assert_eq!(Month::selected("119988"), None);
        assert_eq!(Month::selected(""), None);
    }
}
