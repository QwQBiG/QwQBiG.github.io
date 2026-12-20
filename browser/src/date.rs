//! The clock and calendar share one wake-up, aligned with the local wall clock.
use crate::dom::{by_id, document, listen, window};
use js_sys::{Array, Date, JSON, Reflect};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const CALENDAR: &str = "https://iqwqi.win/calendar/";
const TIMER: &str = "https://iqwqi.win/timer/";

// Months since January 0001. Calendar arithmetic never crosses a DST boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Month(u32);

impl Month {
    const LAST: Self = Self(9999 * 12 - 1);

    fn local(now: &Date) -> Self {
        Self((now.get_full_year() - 1) * 12 + now.get_month())
    }

    fn year(self) -> u32 {
        self.0 / 12 + 1
    }

    fn name(self) -> &'static str {
        MONTHS[(self.0 % 12) as usize]
    }

    fn shifted(self, delta: i32) -> Option<Self> {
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

    fn layout(self) -> (u32, u32) {
        // January 1, 0001 was a Monday. Add leap days from complete years.
        let years = self.year() - 1;
        let jan = years + years / 4 - years / 100 + years / 400;
        let preceding: u32 = (self.0 / 12 * 12..self.0).map(|n| Month(n).days()).sum();
        let leading = (jan + preceding) % 7;
        (leading, (leading + self.days()).div_ceil(7))
    }

    fn cell(self, day: i32) -> Option<(Self, u32)> {
        if day < 1 {
            let prev = self.shifted(-1)?;
            Some((prev, prev.days().checked_add_signed(day)?))
        } else if day as u32 > self.days() {
            Some((self.shifted(1)?, day as u32 - self.days()))
        } else {
            Some((self, day as u32))
        }
    }

    fn href(self, day: u32) -> String {
        format!(
            "{CALENDAR}#{:04}-{:02}-{day:02}",
            self.year(),
            self.0 % 12 + 1
        )
    }
}

struct Calendar {
    shown: Month,
    today: (Month, u32),
    pending: bool,
}

impl Calendar {
    fn render(&self) {
        let month = self.shown;
        let title = by_id("calendar-month-year");
        let label = format!("{} {}", month.name(), month.year());
        title.set_text_content(Some(&label));
        let first = month.href(1);
        let _ = title.set_attribute(
            "href",
            if month == self.today.0 {
                CALENDAR
            } else {
                &first
            },
        );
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

        let grid = by_id("calendar-days");
        let (leading, weeks) = month.layout();
        if self.pending {
            let _ = grid.set_attribute("data-pending", "");
            let _ = grid
                .style()
                .set_property("--calendar-weeks", &weeks.to_string());
            return;
        }
        let _ = grid.remove_attribute("data-pending");
        let _ = grid.style().remove_property("--calendar-weeks");
        grid.set_text_content(None);
        let doc = document();
        for i in 0..weeks * 7 {
            let date = month.cell(i as i32 - leading as i32 + 1);
            let Ok(node) = doc.create_element(if date.is_some() { "a" } else { "span" }) else {
                continue;
            };
            if let Some((m, day)) = date {
                let class = if m != month {
                    "calendar-day other-month"
                } else if (m, day) == self.today {
                    let _ = node.set_attribute("aria-current", "date");
                    "calendar-day today"
                } else if i % 7 >= 5 {
                    "calendar-day weekend"
                } else {
                    "calendar-day"
                };
                node.set_class_name(class);
                node.set_text_content(Some(&day.to_string()));
                let _ = node.set_attribute("href", &m.href(day));
                let _ = node.set_attribute("tabindex", "-1");
                let _ = node.set_attribute(
                    "aria-label",
                    &format!("{} {day}, {:04}", m.name(), m.year()),
                );
            } else {
                let _ = node.set_attribute("aria-hidden", "true");
            }
            let _ = grid.append_child(&node);
        }
    }

    fn update(&mut self, now: &Date) {
        let today = (Month::local(now), now.get_date());
        if today != self.today {
            if self.shown == self.today.0 {
                self.shown = today.0;
            }
            self.today = today;
            self.render();
        }
    }
}

// Read-only view of the existing timer save. A running dial takes precedence
// over a paused one. Within either group the selected dial wins.
struct Session {
    mode: &'static str,
    paused: bool,
    base: u64,
    anchor: u64,
}

fn field(value: &JsValue, name: &str) -> JsValue {
    Reflect::get(value, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

fn number(value: &JsValue, name: &str) -> Option<u64> {
    let n = field(value, name).as_f64()?;
    ((0.0..=9_007_199_254_740_991.0).contains(&n) && n == (n as u64) as f64).then_some(n as u64)
}

fn sessions() -> Vec<Session> {
    let Some(saved) = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item("iqwqi.focus-timer.v1").ok().flatten())
        .and_then(|s| JSON::parse(&s).ok())
    else {
        return Vec::new();
    };
    let selected = field(&saved, "mode").as_string().unwrap_or_default();
    let legacy = matches!(selected.as_str(), "focus" | "short" | "long")
        || (selected == "countdown" && field(&saved, "countdown").is_null_or_undefined());
    let modes = ["countdown", "stopwatch", "precision"];
    if !legacy && !modes.contains(&selected.as_str()) {
        return Vec::new();
    }
    let priority = |s: &Session| (s.paused, s.mode != selected);
    let now = Date::now() as u64;
    let mut rows = Vec::with_capacity(modes.len());
    for mode in modes {
        if legacy && mode != "countdown" {
            break;
        }
        let data = if legacy {
            saved.clone()
        } else {
            field(&saved, mode)
        };
        let paused = match field(&data, "status").as_string().as_deref() {
            Some("running") => false,
            Some("paused") => true,
            _ => continue,
        };
        let (base, anchor) = if mode == "countdown" {
            let Some(ms) = number(&data, "remainingMs") else {
                continue;
            };
            let seconds = match selected.as_str() {
                "focus" => 1500,
                "short" => 300,
                "long" => 900,
                _ => number(&data, "customSeconds").unwrap_or(0),
            };
            if seconds > 5999 || ms == 0 || ms > seconds * 1000 {
                continue;
            }
            (ms, number(&data, "endsAt").unwrap_or(0).min(now + ms))
        } else {
            let Some(ms) = number(&data, "elapsedMs") else {
                continue;
            };
            let Some(start) = number(&data, "startedAt").or(paused.then_some(0)) else {
                continue;
            };
            (ms, start.min(now))
        };
        let row = Session {
            mode,
            paused,
            base,
            anchor,
        };
        let position = rows
            .iter()
            .position(|s| priority(s) > priority(&row))
            .unwrap_or(rows.len());
        rows.insert(position, row);
    }
    rows
}

impl Session {
    fn caption(&self, now: u64) -> Option<String> {
        let (name, seconds) = if self.mode == "countdown" {
            let ms = if self.paused {
                self.base
            } else {
                self.anchor.checked_sub(now)?
            };
            if ms == 0 {
                return None;
            }
            ("Countdown", ms.div_ceil(1000))
        } else {
            let elapsed = if self.paused {
                0
            } else {
                now.saturating_sub(self.anchor)
            };
            let name = if self.mode == "precision" {
                "Precision"
            } else {
                "Stopwatch"
            };
            (name, (self.base + elapsed) / 1000)
        };
        let label = if self.paused { "Paused" } else { name };
        if seconds >= 3600 && self.mode != "countdown" {
            Some(format!(
                "{label} · {:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            ))
        } else {
            Some(format!("{label} · {:02}:{:02}", seconds / 60, seconds % 60))
        }
    }
}

fn replace_text(id: &str, value: &str) {
    let node = by_id(id);
    if node.text_content().as_deref() != Some(value) {
        node.set_text_content(Some(value));
    }
}

fn paint_clock(now: &Date, saved: &[Session]) {
    replace_text(
        "clock-time",
        &format!("{:02}:{:02}", now.get_hours(), now.get_minutes()),
    );
    replace_text("clock-seconds", &format!(":{:02}", now.get_seconds()));

    let label = by_id("clock-date");
    let active = saved
        .iter()
        .find_map(|s| s.caption(now.get_time() as u64).map(|msg| (s, msg)));
    let (href, caption) = if let Some((s, msg)) = active {
        let _ = label.set_attribute("data-session", if s.paused { "paused" } else { "running" });
        (format!("{TIMER}#{}", s.mode), msg)
    } else {
        let _ = label.remove_attribute("data-session");
        let date = format!(
            "{}, {} {:02}",
            WEEKDAYS[now.get_day() as usize],
            Month::local(now).name(),
            now.get_date()
        );
        (TIMER.to_owned(), date)
    };
    replace_text("clock-date", &caption);
    if let Ok(Some(link)) = label.closest("a")
        && link.get_attribute("href").as_deref() != Some(href.as_str())
    {
        let _ = link.set_attribute("href", &href);
    }
}

struct Widgets {
    calendar: Calendar,
    clock: Element,
    visible: bool,
    suspended: bool,
    saved: Vec<Session>,
    timeout: Option<i32>,
    tick: Closure<dyn FnMut()>,
}

impl Widgets {
    fn sync(&mut self) {
        if let Some(id) = self.timeout.take() {
            window().clear_timeout_with_handle(id);
        }
        let active = !self.suspended && !document().hidden();
        let _ = self
            .clock
            .toggle_attribute_with_force("data-ticking", active && self.visible);
        if !active {
            return;
        }
        let now = Date::new_0();
        self.calendar.update(&now);
        let delay = if self.visible {
            paint_clock(&now, &self.saved);
            1000 - now.get_milliseconds() as i32
        } else if !self.calendar.pending {
            let midnight = Date::new_with_year_month_day(
                now.get_full_year(),
                now.get_month() as i32,
                now.get_date() as i32 + 1,
            );
            (midnight.get_time() - now.get_time()) as i32
        } else {
            return;
        };
        self.timeout = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                self.tick.as_ref().unchecked_ref(),
                delay,
            )
            .ok();
    }

    fn show_calendar(&mut self, step: i32) {
        if self.calendar.pending || step != 0 {
            self.calendar.pending = false;
            if let Some(month) = self.calendar.shown.shifted(step) {
                self.calendar.shown = month;
            }
            self.calendar.render();
            self.sync();
        }
    }
}

fn observe(
    target: &Element,
    margin: &str,
    mut handle: impl FnMut(bool, IntersectionObserver) + 'static,
) -> bool {
    let options = IntersectionObserverInit::new();
    options.set_root_margin(margin);
    let callback = Closure::<dyn FnMut(Array, IntersectionObserver)>::new(
        move |entries: Array, observer: IntersectionObserver| {
            if let Ok(entry) = entries.get(0).dyn_into::<IntersectionObserverEntry>() {
                handle(entry.is_intersecting(), observer);
            }
        },
    );
    let Ok(observer) =
        IntersectionObserver::new_with_options(callback.as_ref().unchecked_ref(), &options)
    else {
        return false;
    };
    observer.observe(target);
    let _ = callback.into_js_value();
    true
}

pub fn mount() {
    let now = Date::new_0();
    let shown = Month::local(&now);
    let days = by_id("calendar-days");
    let label = by_id("clock-date");
    let Some(clock) = label.closest(".clock-widget").ok().flatten() else {
        return;
    };
    if let Ok(Some(link)) = label.closest("a") {
        let _ = link.set_attribute("aria-describedby", "clock-date");
    }
    let narrow = window()
        .match_media("(width < 924px)")
        .ok()
        .flatten()
        .is_some_and(|m| m.matches());
    let widgets = Rc::new_cyclic(|weak: &std::rc::Weak<RefCell<Widgets>>| {
        let weak = weak.clone();
        RefCell::new(Widgets {
            calendar: Calendar {
                shown,
                today: (shown, now.get_date()),
                pending: narrow,
            },
            clock: clock.clone(),
            visible: true,
            suspended: false,
            saved: sessions(),
            timeout: None,
            tick: Closure::new(move || {
                if let Some(w) = weak.upgrade() {
                    w.borrow_mut().sync();
                }
            }),
        })
    });

    let w = widgets.clone();
    observe(&clock, "0px", move |visible, _| {
        let mut state = w.borrow_mut();
        state.visible = visible;
        state.sync();
    });
    if narrow {
        let w = widgets.clone();
        if !observe(&days, "600px 0px", move |near, observer| {
            if near {
                observer.disconnect();
                w.borrow_mut().show_calendar(0);
            }
        }) {
            widgets.borrow_mut().calendar.pending = false;
        }
        if let Ok(Some(calendar)) = days.closest(".calendar-widget") {
            let w = widgets.clone();
            listen(&calendar, "focusin", move |_| {
                w.borrow_mut().show_calendar(0)
            });
        }
    }
    for (id, delta) in [("prev-month", -1), ("next-month", 1)] {
        let w = widgets.clone();
        listen(&by_id(id), "click", move |event| {
            event.stop_propagation();
            w.borrow_mut().show_calendar(delta);
        });
    }
    for event in ["pagehide", "pageshow", "storage"] {
        let w = widgets.clone();
        listen(&window(), event, move |_| {
            let mut state = w.borrow_mut();
            if event == "storage" || (event == "pageshow" && state.suspended) {
                state.saved = sessions();
            }
            if event != "storage" {
                state.suspended = event == "pagehide";
            }
            state.sync();
        });
    }
    let w = widgets.clone();
    listen(&document(), "visibilitychange", move |_| {
        w.borrow_mut().sync()
    });
    widgets.borrow().calendar.render();
    widgets.borrow_mut().sync();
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
        assert_eq!(Month(0).href(1), "https://iqwqi.win/calendar/#0001-01-01");
    }

    #[test]
    fn countdown_rounds_up_and_stops_at_deadline() {
        let timer = Session {
            mode: "countdown",
            paused: false,
            base: 80_000,
            anchor: 100_000,
        };
        assert_eq!(timer.caption(20_001).as_deref(), Some("Countdown · 01:20"));
        assert_eq!(timer.caption(100_000), None);
        let watch = Session {
            mode: "precision",
            paused: true,
            base: 3_661_999,
            anchor: 0,
        };
        assert_eq!(watch.caption(88_000).as_deref(), Some("Paused · 01:01:01"));
    }
}
