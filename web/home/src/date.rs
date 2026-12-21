//! The clock and calendar share one wake-up, aligned with the local wall clock.
use crate::dom::{by_id, document, listen, window};
use js_sys::{Array, Date};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use ui::home_date::{Month, date_label, paint_digits};

mod timer;

const TIMER: &str = "/timer/";

struct Calendar {
    shown: Month,
    today: (Month, u32),
    pending: bool,
}

impl Calendar {
    fn render(&self) {
        let month = self.shown;
        month.paint_header(self.today.0);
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

fn paint_clock(now: &Date, saved: Option<&ui::timer::Snapshot>) {
    paint_digits(now);
    let label = by_id("clock-date");
    let active = saved.and_then(|s| timer::summary(s, now.get_time() as u64));
    let (href, caption) = if let Some(summary) = active {
        let _ = label.set_attribute("data-session", summary.status.name());
        (format!("{TIMER}#{}", summary.mode.name()), summary.caption)
    } else {
        let _ = label.remove_attribute("data-session");
        (TIMER.to_owned(), date_label(now))
    };
    if label.text_content().as_deref() != Some(&caption) {
        label.set_text_content(Some(&caption));
    }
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
    saved: Option<ui::timer::Snapshot>,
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
            paint_clock(&now, self.saved.as_ref());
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
    let local = Month::local(&now);
    let selected = Month::take_selection();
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
                shown: selected.unwrap_or(local),
                today: (local, now.get_date()),
                pending: narrow && selected.is_none(),
            },
            clock: clock.clone(),
            visible: true,
            suspended: false,
            saved: timer::load(),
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
    if narrow && selected.is_none() {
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
                state.saved = timer::load();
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
