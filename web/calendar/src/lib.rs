//! Local calendar dates and a six-row, Monday-first reading calendar.
mod dates;
mod shelf;

use chrono::{Datelike, NaiveDate};
use dates::{
    MONTH_NAMES, MonthGrid, Selection, Step, WEEKDAYS, date_label, parse_date, season, shift_month,
};
use js_sys::{Date, Reflect};
use std::{cell::Cell, rc::Rc};
use ui::{document, focus, listen, window};
use wasm_bindgen::prelude::*;
use web_sys::{HtmlElement, HtmlInputElement, KeyboardEvent};

fn find(selector: &str) -> HtmlElement {
    document()
        .query_selector(selector)
        .unwrap()
        .unwrap()
        .unchecked_into()
}

fn local_day(now: &Date) -> NaiveDate {
    NaiveDate::from_ymd_opt(
        now.get_full_year() as i32,
        now.get_month() + 1,
        now.get_date(),
    )
    .unwrap()
}

fn remember_day(selection: Selection, changed: bool) -> Result<(), JsValue> {
    let href = window().location().href()?;
    let url = web_sys::Url::new(&href)?;
    match selection {
        Selection::Today => url.set_hash(""),
        Selection::Pinned(day) => url.set_hash(&day.to_string()),
    }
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
    selection: Cell<Selection>,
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
    fn selected(&self) -> NaiveDate {
        self.selection.get().day(self.today.get())
    }

    fn paint(&self, previous: Option<NaiveDate>) {
        let day = self.selected();
        let weekday = WEEKDAYS[day.weekday().num_days_from_monday() as usize];
        let _ = find("[data-stamp]").set_attribute("datetime", &day.to_string());
        find("[data-weekday]").set_text_content(Some(weekday));
        find("[data-number]").set_text_content(Some(&day.day().to_string()));
        find("[data-ordinal]").set_text_content(Some(&format!(
            "Day {} · Week {}",
            day.ordinal(),
            day.iso_week().week()
        )));
        let grid = MonthGrid::new(day);
        let previous_cell = previous.and_then(|old| grid.index(old));
        if previous_cell.is_none() {
            let _ = self.card.set_attribute("data-season", season(day));
            find("[data-month]").set_text_content(Some(MONTH_NAMES[day.month0() as usize]));
            find("[data-year]").set_text_content(Some(&format!("{:04}", day.year())));
            disable(&find("[data-prev]"), shift_month(day, -1).is_none());
            disable(&find("[data-next]"), shift_month(day, 1).is_none());
            for (i, cell) in self.cells.iter().enumerate() {
                self.paint_cell(cell, grid.date(i), day.month());
            }
        }
        let selected = grid.index(day).unwrap();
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
            self.set_year(self.selected().year());
            focus(&self.choices[self.selected().month0() as usize]);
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
        let day = self.selected();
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
        let day = self.selected();
        let offset = (year - day.year()) * 12 + month as i32 - day.month() as i32;
        self.select(shift_month(day, offset));
        focus(&find("[data-jump]"));
    }

    fn read_location(&self) {
        let hash = window().location().hash().unwrap_or_default();
        self.selection.set(Selection::from_hash(&hash));
        self.toggle_picker(false);
        self.paint(None);
        let _ = self.card.set_attribute("data-ready", "");
    }

    fn select(&self, date: Option<NaiveDate>) {
        if let Some(day) = date {
            self.choose(Selection::Pinned(day));
        }
    }

    fn choose(&self, selection: Selection) {
        self.toggle_picker(false);
        let old = self.selected();
        let changed_today = selection == Selection::Today && self.refresh_today(&Date::new_0());
        self.selection.set(selection);
        // A throttled history write must not undo an explicit selection at midnight.
        let _ = remember_day(selection, old != self.selected());
        self.paint((!changed_today).then_some(old));
    }

    fn refresh_today(&self, now: &Date) -> bool {
        let today = local_day(now);
        self.today.replace(today) != today
    }

    fn day_key(&self, event: KeyboardEvent) {
        if event.alt_key() || event.ctrl_key() || event.meta_key() {
            return;
        }
        let Some(step) = Step::from_key(&event.key(), event.shift_key()) else {
            return;
        };
        event.prevent_default();
        self.select(step.apply(self.selected()));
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
        if self.refresh_today(&now) {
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
                v.select(shift_month(v.selected(), delta))
            });
        }
        self.bind(&find("[data-today]"), "click", |v, _| {
            v.choose(Selection::Today)
        });
        let latest = find("[data-latest]");
        latest.set_hidden(self.shelf.latest().is_none());
        self.bind(&latest, "click", |v, _| v.select(v.shelf.latest()));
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
                v.pick_month(v.selected().month());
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
            v.select(date);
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
            selection: Cell::new(Selection::Today),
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
    ui::mount_inner_page();
}
