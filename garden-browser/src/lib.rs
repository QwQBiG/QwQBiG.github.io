//! One independent greenhouse, initialized only on /garden/.
mod art;
mod collection;
mod core;
mod view;

use crate::core::{Hunt, Plant, Room, SPECIES, VISITORS, moonlit, parse, shift};
use chrono::NaiveDate as Date;
use collection::{Collection, SAVED, STAMPS};
use std::{cell::RefCell, rc::Rc};
use ui::{by_id, listen, window};
use view::{attr, notice, text, toggle};
use wasm_bindgen::{closure::Closure, prelude::*};
use web_sys::{Element, UrlSearchParams};

fn today() -> Date {
    core::shanghai(js_sys::Date::now() as i64)
}

struct Garden {
    date: Date,
    night: bool,
    hunt: Hunt,
    book: Collection,
    water_timer: Option<i32>,
    dry: Closure<dyn FnMut()>,
}

impl Garden {
    fn show(&mut self, date: Date) {
        if self.date != date {
            view::mark_chip(self.date, false);
            view::mark_chip(date, true);
        }
        self.date = date;
        self.stop_water();
        let plant = Plant::on(date);
        let room = Room::on(date);
        view::specimen(date, plant);
        view::saved(self.book.saved.contains(&date));
        view::atmosphere(room, self.book.first_seen(room.visitor).is_some());
        view::light(self.night, plant.moon);
        self.hunt.visit(today(), plant, room);
        view::treasure(&self.hunt);
    }

    fn turn(&mut self, delta: i64) {
        if let Some(day) = shift(self.date, delta) {
            self.show(day);
        } else {
            notice("You’ve reached the edge of the calendar.");
        }
    }

    fn stop_water(&mut self) {
        if let Some(timer) = self.water_timer.take() {
            window().clear_timeout_with_handle(timer);
        }
        toggle(&by_id("scene"), "watered", false);
    }

    fn water(&mut self) {
        self.stop_water();
        let scene = by_id("scene");
        // Flush the previous animation only when watering, never on a day change.
        let _ = scene.offset_width();
        toggle(&scene, "watered", true);
        self.water_timer = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                self.dry.as_ref().unchecked_ref(),
                1300,
            )
            .ok();
        notice(if Plant::on(self.date).kind == 5 {
            "The sensitive plant stirred as you watered it."
        } else {
            "You watered the plant. Its leaves sway."
        });
    }

    fn warn_if_temporary(&self) {
        if self.book.temporary {
            text(
                "storage-note",
                "Local storage is unavailable. Your plants and stamps will stay on this page until you close or reload it.",
            );
        }
    }

    fn greet(&mut self) {
        let room = Room::on(self.date);
        if self.book.meet(self.date) {
            self.book.persist(STAMPS);
            self.warn_if_temporary();
            view::stamps(&self.book);
            let suffix = if self.book.temporary {
                " The stamp is saved for this visit only."
            } else {
                ""
            };
            notice(&format!(
                "You met the {} and earned a stamp.{suffix}",
                VISITORS[room.visitor].to_ascii_lowercase()
            ));
        } else {
            notice("Welcome back.");
        }
        view::greeting(room);
    }

    fn save(&mut self) {
        let Some(added) = self.book.toggle(self.date) else {
            notice("Your windowsill holds 48 plants. Remove one to make room for another.");
            return;
        };
        self.book.persist(SAVED);
        if self.book.temporary {
            text(
                "storage-note",
                "Local storage is unavailable. Your plants will stay on this page until you close or reload it.",
            );
        }
        view::saved(added);
        view::collection(&self.book, self.date);
        if added {
            let suffix = if self.book.temporary {
                " for this visit."
            } else {
                "."
            };
            notice(&format!(
                "{} added to your windowsill{suffix}",
                SPECIES[Plant::on(self.date).kind]
            ));
        } else {
            notice("Plant removed. You can still find it on the calendar.");
        }
    }

    fn clue(&self, button: &Element) {
        let Some(goal) = button
            .get_attribute("data-goal")
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|i| self.hunt.goals.get(i))
        else {
            return;
        };
        if let Some(date) = goal.clue(self.date) {
            let days = (date - self.date).num_days();
            let distance = days.abs();
            let unit = if distance == 1 { "day" } else { "days" };
            let direction = if days < 0 { "earlier" } else { "later" };
            let label = goal.label();
            text(
                "treasure-result",
                &format!("{label}. Try {distance} {unit} {direction}."),
            );
            attr(button, "data-day", &date.to_string());
            attr(button, "aria-label", &format!("Follow the clue: {label}"));
            button.set_text_content(Some("Go there →"));
        } else {
            text("treasure-result", "No match nearby. Try a different date.");
        }
    }

    fn select(&mut self, button: &Element) {
        if let Some(day) = button.get_attribute("data-day").as_deref().and_then(parse) {
            self.show(day);
            if button.class_list().contains("guest-stamp") {
                self.greet();
                return;
            }
            let _ = view::input().focus();
            if button.class_list().contains("album-slot") {
                notice(&format!(
                    "Here’s your {} from {day}.",
                    SPECIES[Plant::on(day).kind].to_ascii_lowercase()
                ));
            } else if button.class_list().contains("treasure-hint") {
                notice(&format!("The clue led you to {day}."));
            }
        } else {
            self.clue(button);
        }
    }

    fn click(&mut self, button: &Element) {
        match button.id().as_str() {
            "next-day" | "neighbor-right" => self.turn(1),
            "previous-day" | "neighbor-left" => self.turn(-1),
            "today-button" => self.show_today(),
            "visitor-button" => self.greet(),
            "water-button" => self.water(),
            "save-button" => self.save(),
            "night-button" => {
                self.night = !self.night;
                view::light(self.night, Plant::on(self.date).moon);
                notice(if self.night {
                    "Night has fallen. Watch for fireflies."
                } else {
                    "It’s daylight again. Your visitor is still here."
                });
            }
            "moon-button" => {
                if let Some(day) = moonlit(self.date) {
                    self.show(day);
                    notice("You found a moonlit plant.");
                } else {
                    notice("No moonlit plants nearby. Try a different date.");
                }
            }
            "wander-button" => {
                let first = Date::from_ymd_opt(2025, 11, 15).unwrap();
                let count = (today() - first).num_days().max(0) + 1;
                let offset = (js_sys::Math::random() * count as f64) as i64;
                self.show(shift(first, offset).unwrap());
                notice("Here’s a plant from a day picked at random.");
            }
            _ => self.select(button),
        }
    }

    fn show_today(&mut self) {
        self.show(today());
        notice("Here’s today’s plant.");
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    let now = today();
    let date = window()
        .location()
        .search()
        .ok()
        .and_then(|s| UrlSearchParams::new_with_str(&s).ok())
        .and_then(|q| q.get("date"))
        .as_deref()
        .and_then(parse)
        .unwrap_or(now);
    let mut garden = Garden {
        date,
        night: false,
        hunt: Hunt::new(now),
        book: Collection::load(),
        water_timer: None,
        dry: Closure::new(|| toggle(&by_id("scene"), "watered", false)),
    };
    garden.show(date);
    view::collection(&garden.book, date);
    view::stamps(&garden.book);
    garden.warn_if_temporary();

    let garden = Rc::new(RefCell::new(garden));
    let calendar = Rc::clone(&garden);
    listen(&view::input(), "change", move |_| {
        let input = view::input();
        if let Some(date) = parse(&input.value()) {
            calendar.borrow_mut().show(date);
        } else {
            notice("Choose a valid date to see its plant.");
            toggle(&by_id("notice"), "error", true);
            input.set_value(&calendar.borrow().date.to_string());
        }
    });
    // Delegation keeps a single listener when stamps and clue buttons change.
    listen(&by_id("greenhouse-app"), "click", move |event| {
        let Some(button) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|e| e.closest("button, a.brand").ok().flatten())
        else {
            return;
        };
        if button.class_list().contains("brand") {
            event.prevent_default();
            garden.borrow_mut().show_today();
        } else {
            garden.borrow_mut().click(&button);
        }
    });
}
