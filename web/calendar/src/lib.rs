//! Local calendar dates and a six-row, Monday-first reading calendar.
mod shelf;
use chrono::{Datelike, Days, Months, NaiveDate};
use js_sys::{Date, Reflect};
use std::{cell::Cell, rc::Rc};
use ui::{document, listen, window};
use wasm_bindgen::prelude::*;
use web_sys::{FocusOptions, HtmlElement, HtmlInputElement, KeyboardEvent};

const MONTH_NAMES: [&str; 12] = [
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
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn find(selector: &str) -> HtmlElement {
    document()
        .query_selector(selector)
        .unwrap()
        .unwrap()
        .unchecked_into()
}

fn date_label(day: NaiveDate) -> String {
    format!(
        "{} {}, {:04}",
        MONTH_NAMES[day.month0() as usize],
        day.day(),
        day.year()
    )
}
fn parse_date(s: &str) -> Option<NaiveDate> {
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

fn season(day: NaiveDate) -> &'static str {
    ["winter", "spring", "summer", "autumn"][(day.month() % 12 / 3) as usize]
}

fn supported(day: &NaiveDate) -> bool {
    (1..=9999).contains(&day.year())
}

// All calendar arithmetic uses civil dates, independent of local DST offsets.
fn shift_month(day: NaiveDate, delta: i32) -> Option<NaiveDate> {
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

fn local_day(now: &Date) -> NaiveDate {
    NaiveDate::from_ymd_opt(
        now.get_full_year() as i32,
        now.get_month() + 1,
        now.get_date(),
    )
    .unwrap()
}

fn fragment() -> Option<NaiveDate> {
    let hash = window().location().hash().ok()?;
    parse_date(hash.strip_prefix('#')?)
}

fn remember_day(day: NaiveDate, follow_today: bool, changed: bool) -> Result<(), JsValue> {
    let href = window().location().href()?;
    let url = web_sys::Url::new(&href)?;
    let date = day.to_string();
    url.set_hash(if follow_today { "" } else { &date });
    if url.href() != href {
        let history = window().history()?;
        let state = js_sys::Object::new();
        if let Ok(current) = history.state()
            && current.is_object()
        {
            js_sys::Object::assign(&state, current.unchecked_ref());
        }
        if changed {
            Reflect::delete_property(&state, &"calendarReading".into())?;
        }
        history.replace_state_with_url(&state, "", Some(&url.href()))?;
    }
    Ok(())
}

fn focus(button: &HtmlElement) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = button.focus_with_options(&options);
}

fn buttons(selector: &str) -> Vec<HtmlElement> {
    let nodes = document().query_selector_all(selector).unwrap();
    (0..nodes.length())
        .map(|i| nodes.item(i).unwrap().unchecked_into())
        .collect()
}

fn disable(button: &HtmlElement, value: bool) {
    let _ = button.toggle_attribute_with_force("disabled", value);
}

fn pressed(button: &HtmlElement, value: bool) {
    let _ = button.set_attribute("aria-pressed", if value { "true" } else { "false" });
}

struct Calendar {
    today: Cell<NaiveDate>,
    selected: Cell<NaiveDate>,
    shelf: Rc<shelf::Shelf>,
    card: HtmlElement,
    cells: Vec<HtmlElement>,
    choices: Vec<HtmlElement>,
    picker: HtmlElement,
    year: HtmlInputElement,
    timer: Cell<Option<i32>>,
    midnight: Closure<dyn Fn()>,
}

impl Calendar {
    fn paint(&self, previous: Option<NaiveDate>) {
        let day = self.selected.get();
        let weekday = WEEKDAYS[day.weekday().num_days_from_monday() as usize];
        let _ = find("[data-stamp]").set_attribute("datetime", &day.to_string());
        find("[data-weekday]").set_text_content(Some(weekday));
        find("[data-number]").set_text_content(Some(&day.day().to_string()));
        find("[data-ordinal]").set_text_content(Some(&format!(
            "Day {} · Week {}",
            day.ordinal(),
            day.iso_week().week()
        )));
        let first = day.with_day(1).unwrap();
        let leading = first.weekday().num_days_from_monday();
        let previous_cell = previous
            .filter(|old| old.year() == day.year() && old.month() == day.month())
            .map(|old| (leading + old.day0()) as usize);
        if previous_cell.is_none() {
            let _ = self.card.set_attribute("data-season", season(day));
            find("[data-month]").set_text_content(Some(MONTH_NAMES[day.month0() as usize]));
            find("[data-year]").set_text_content(Some(&format!("{:04}", day.year())));
            disable(&find("[data-prev]"), shift_month(day, -1).is_none());
            disable(&find("[data-next]"), shift_month(day, 1).is_none());
            for (i, cell) in self.cells.iter().enumerate() {
                self.paint_cell(
                    cell,
                    shift_day(first, i as i32 - leading as i32),
                    day.month(),
                );
            }
        }
        let selected = (leading + day.day0()) as usize;
        for (i, cell) in self.cells.iter().enumerate() {
            // Moving within the same month only changes two focus targets.
            if previous_cell.is_some_and(|old| i != old && i != selected) {
                continue;
            }
            cell.set_tab_index(if i == selected { 0 } else { -1 });
            pressed(cell, i == selected);
        }
        self.shelf.show(day);
        find("[data-announce]").set_text_content(Some(&format!("{weekday}, {}", date_label(day))));
    }

    fn paint_cell(&self, cell: &HtmlElement, date: Option<NaiveDate>, month: u32) {
        disable(cell, date.is_none());
        let label = cell.first_element_child().unwrap();
        let Some(day) = date else {
            // The last grid in year 9999 may extend beyond the supported range.
            for name in [
                "data-date",
                "aria-label",
                "aria-current",
                "data-outside",
                "data-post",
                "data-poem",
                "data-past",
            ] {
                let _ = cell.remove_attribute(name);
            }
            label.set_text_content(None);
            return;
        };
        let inside = day.month() == month;
        let marks = self.shelf.marks(day);
        let _ = cell.set_attribute("data-date", &day.to_string());
        for (name, on) in [
            ("data-outside", !inside),
            ("data-post", inside && marks.post),
            ("data-poem", inside && marks.poem),
            ("data-past", inside && marks.past),
        ] {
            let _ = cell.toggle_attribute_with_force(name, on);
        }
        if day == self.today.get() {
            let _ = cell.set_attribute("aria-current", "date");
        } else {
            let _ = cell.remove_attribute("aria-current");
        }
        let weekday = WEEKDAYS[day.weekday().num_days_from_monday() as usize];
        let mut title = format!("{weekday}, {}", date_label(day));
        if inside && marks.count > 0 {
            let noun = if marks.count == 1 { "work" } else { "works" };
            title.push_str(&format!(", {} {noun}", marks.count));
            if marks.past {
                title.push_str(" in earlier years");
            }
        }
        let _ = cell.set_attribute("aria-label", &title);
        label.set_text_content(Some(&day.day().to_string()));
    }

    fn toggle_picker(&self, open: bool) {
        self.picker.set_hidden(!open);
        find("[data-month-view]").set_hidden(open);
        let _ =
            find("[data-jump]").set_attribute("aria-expanded", if open { "true" } else { "false" });
        if open {
            self.set_year(self.selected.get().year());
            focus(&self.choices[self.selected.get().month0() as usize]);
        }
    }

    fn input_year(&self) -> i32 {
        self.year.value().parse().unwrap_or(0)
    }

    fn set_year(&self, year: i32) {
        self.year.set_value(&format!("{:04}", year.clamp(1, 9999)));
        self.update_year();
    }

    fn update_year(&self) {
        let year = self.input_year();
        disable(&find("[data-prev-year]"), year <= 1);
        disable(&find("[data-next-year]"), year >= 9999);
        let day = self.selected.get();
        for (i, button) in self.choices.iter().enumerate() {
            disable(button, year == 0);
            pressed(button, year == day.year() && i == day.month0() as usize);
        }
    }

    fn pick_month(&self, month: u32) {
        let year = self.input_year();
        if year == 0 {
            return;
        }
        let day = self.selected.get();
        let offset = (year - day.year()) * 12 + month as i32 - day.month() as i32;
        self.select(shift_month(day, offset), false);
        focus(&find("[data-jump]"));
    }

    fn read_location(&self) {
        self.selected.set(fragment().unwrap_or(self.today.get()));
        self.toggle_picker(false);
        self.paint(None);
        let _ = self.card.set_attribute("data-ready", "");
    }

    fn select(&self, date: Option<NaiveDate>, follow_today: bool) {
        let Some(day) = date else {
            return;
        };
        self.toggle_picker(false);
        let old = self.selected.replace(day);
        // Don't let a throttled history write interrupt date navigation.
        let _ = remember_day(day, follow_today, old != day);
        self.paint(Some(old));
    }

    fn day_key(&self, event: KeyboardEvent) {
        if event.alt_key() || event.ctrl_key() || event.meta_key() {
            return;
        }
        let day = self.selected.get();
        let step = if event.shift_key() { 12 } else { 1 };
        let dest = match event.key().as_str() {
            "ArrowLeft" => shift_day(day, -1),
            "ArrowRight" => shift_day(day, 1),
            "ArrowUp" => shift_day(day, -7),
            "ArrowDown" => shift_day(day, 7),
            "PageUp" => shift_month(day, -step),
            "PageDown" => shift_month(day, step),
            _ => return,
        };
        event.prevent_default();
        self.select(dest, false);
        focus(&find("[data-days] button[tabindex='0']"));
    }

    fn clear_timer(&self) {
        if let Some(id) = self.timer.take() {
            window().clear_timeout_with_handle(id);
        }
    }

    fn sync_day(&self) {
        self.clear_timer();
        if document().hidden() {
            return;
        }
        let now = Date::new_0();
        let today = local_day(&now);
        if self.today.replace(today) != today {
            if fragment().is_none() {
                self.selected.set(today);
            }
            self.paint(None);
        }
        let midnight = Date::new_with_year_month_day(
            now.get_full_year(),
            now.get_month() as i32,
            now.get_date() as i32 + 1,
        );
        let delay = (midnight.get_time() - now.get_time()) as i32;
        self.timer.set(
            window()
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    self.midnight.as_ref().unchecked_ref(),
                    delay,
                )
                .ok(),
        );
    }

    fn bind(
        self: &Rc<Self>,
        target: &web_sys::EventTarget,
        event: &str,
        handler: impl Fn(&Self, web_sys::Event) + 'static,
    ) {
        let view = self.clone();
        listen(target, event, move |e| handler(&view, e));
    }

    fn install(self: &Rc<Self>) {
        for (selector, delta) in [("[data-prev]", -1), ("[data-next]", 1)] {
            self.bind(&find(selector), "click", move |v, _| {
                v.select(shift_month(v.selected.get(), delta), false)
            });
        }
        self.bind(&find("[data-today]"), "click", |v, _| {
            v.select(Some(local_day(&Date::new_0())), true)
        });
        let latest = find("[data-latest]");
        latest.set_hidden(self.shelf.latest().is_none());
        self.bind(&latest, "click", |v, _| v.select(v.shelf.latest(), false));
        self.bind(&find("[data-jump]"), "click", |v, _| {
            v.toggle_picker(v.picker.hidden())
        });
        self.bind(&self.year, "focus", |v, _| v.year.select());
        self.bind(&self.year, "input", |v, _| {
            let raw = v.year.value();
            let digits: String = raw.chars().filter(char::is_ascii_digit).take(4).collect();
            if digits != raw {
                v.year.set_value(&digits);
            }
            v.update_year();
        });
        for (selector, delta) in [("[data-prev-year]", -1), ("[data-next-year]", 1)] {
            self.bind(&find(selector), "click", move |v, _| {
                v.set_year(v.input_year() + delta)
            });
        }
        for (i, button) in self.choices.iter().enumerate() {
            self.bind(button, "click", move |v, _| v.pick_month(i as u32 + 1));
        }
        self.bind(&self.year, "keydown", |v, e| {
            let event = e.unchecked_into::<KeyboardEvent>();
            if event.key() == "Enter" && !event.is_composing() {
                // Enter would also activate the jump button as we restore focus.
                event.prevent_default();
                v.pick_month(v.selected.get().month());
            }
        });
        self.bind(&self.card, "keydown", |v, e| {
            if e.unchecked_into::<KeyboardEvent>().key() == "Escape" && !v.picker.hidden() {
                v.toggle_picker(false);
                focus(&find("[data-jump]"));
            }
        });
        let days = find("[data-days]");
        self.bind(&days, "click", |v, e| {
            let Some(cell) = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .and_then(|t| t.closest("button").ok().flatten())
            else {
                return;
            };
            let date = cell.get_attribute("data-date").and_then(|s| parse_date(&s));
            v.select(date, false);
            if document().active_element().as_ref() == Some(&cell)
                && cell.get_attribute("tabindex").as_deref() != Some("0")
            {
                focus(&find("[data-days] button[tabindex='0']"));
            }
        });
        self.bind(&days, "keydown", |v, e| v.day_key(e.unchecked_into()));
        self.bind(&window(), "hashchange", |v, _| v.read_location());
        self.bind(&window(), "pageshow", |v, _| v.sync_day());
        self.bind(&window(), "pagehide", |v, _| v.clear_timer());
        self.bind(&document(), "visibilitychange", |v, _| v.sync_day());
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    let today = local_day(&Date::new_0());
    let calendar = Rc::new_cyclic(|weak: &std::rc::Weak<Calendar>| {
        let weak = weak.clone();
        Calendar {
            today: Cell::new(today),
            selected: Cell::new(today),
            shelf: shelf::Shelf::install(),
            card: find(".calendar-card"),
            cells: buttons("[data-days] button"),
            choices: buttons("[data-choice]"),
            picker: find("#month-picker"),
            year: find("[data-year-input]").unchecked_into(),
            timer: Cell::new(None),
            midnight: Closure::new(move || {
                if let Some(view) = weak.upgrade() {
                    view.sync_day()
                }
            }),
        }
    });
    calendar.install();
    calendar.read_location();
    calendar.sync_day();
    ui::tilt_cards();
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
}
