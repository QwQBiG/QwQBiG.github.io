use crate::state::{Mode, Status, Timer};
use js_sys::Date;
use std::cell::Cell;
use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement, HtmlInputElement};

pub struct View {
    pub card: HtmlElement,
    pub modes: [(Mode, HtmlElement); 3],
    pub edit: HtmlElement,
    pub primary: HtmlElement,
    pub reset: HtmlElement,
    pub sound: HtmlElement,
    pub minutes: HtmlInputElement,
    pub seconds: HtmlInputElement,
    digits: HtmlElement,
    left: HtmlElement,
    right: HtmlElement,
    fraction: HtmlElement,
    dial: HtmlElement,
    status: HtmlElement,
    action: HtmlElement,
    page_title: String,
    last_second: Cell<Option<u64>>,
}

fn toggle(element: &HtmlElement, name: &str, on: bool) {
    let _ = element.toggle_attribute_with_force(name, on);
}

pub fn pressed(element: &HtmlElement, on: bool) {
    let _ = element.set_attribute("aria-pressed", if on { "true" } else { "false" });
}

pub fn value(field: &HtmlInputElement) -> u64 {
    field.value().parse().unwrap_or(0)
}

impl View {
    pub fn new(doc: &Document) -> Self {
        let find = |selector: &str| -> HtmlElement {
            doc.query_selector(selector)
                .unwrap()
                .expect("timer element")
                .unchecked_into()
        };
        Self {
            card: find("[data-timer]"),
            modes: [Mode::Countdown, Mode::Stopwatch, Mode::Precision]
                .map(|id| (id, find(&format!("[data-mode={}]", id.name())))),
            edit: find("[data-edit]"),
            primary: find("[data-primary]"),
            reset: find("[data-reset]"),
            sound: find("[data-sound]"),
            minutes: find("[data-timer] input[name=minutes]").unchecked_into(),
            seconds: find("[data-timer] input[name=seconds]").unchecked_into(),
            digits: find("[data-timer] .digits"),
            left: find("[data-minutes]"),
            right: find("[data-seconds]"),
            fraction: find("[data-fraction]"),
            dial: find("[data-timer] .dial"),
            status: find("[data-status]"),
            action: find("[data-action]"),
            page_title: doc.title(),
            last_second: Cell::new(None),
        }
    }

    pub fn sync_fields(&self, timer: &Timer) {
        let total = timer.countdown.custom_seconds;
        self.minutes.set_value(&format!("{:02}", total / 60));
        self.seconds.set_value(&format!("{:02}", total % 60));
        self.seconds.set_custom_validity("");
    }

    pub fn edit_duration(&self, timer: &mut Timer) {
        let (min, sec) = (value(&self.minutes), value(&self.seconds));
        let error = timer.set_duration(min, sec).err().unwrap_or_default();
        self.seconds.set_custom_validity(error);
        self.left.set_text_content(Some(&format!("{min:02}")));
        self.right.set_text_content(Some(&format!("{sec:02}")));
    }

    pub fn controls(&self, timer: &Timer, previous: Option<&Timer>) {
        let mode = timer.mode;
        let status = timer.status(mode);
        let editable = mode == Mode::Countdown && status == Status::Idle;
        let (state, label, action) = match status {
            Status::Idle => ("idle", "Ready", "Start"),
            Status::Running => ("running", "Running", "Pause"),
            Status::Paused => ("paused", "Paused", "Resume"),
            Status::Finished => ("finished", "Time’s up", "Start again"),
        };
        let _ = self.card.set_attribute("data-state", state);
        let _ = self.card.set_attribute("data-view", mode.name());
        // A restored or previously hidden completed countdown must not pulse.
        let pulse = status == Status::Finished
            && previous.is_some_and(|old| {
                old.mode == Mode::Countdown && old.countdown.status == Status::Running
            });
        toggle(&self.card, "data-finish", pulse);
        for (id, button) in &self.modes {
            pressed(button, *id == mode);
            toggle(button, "data-running", timer.status(*id) == Status::Running);
        }
        let _ = self.digits.set_attribute(
            "aria-label",
            if mode == Mode::Countdown {
                "Time remaining"
            } else {
                "Elapsed time"
            },
        );
        self.edit.set_hidden(!editable);
        for field in [&self.minutes, &self.seconds] {
            field.set_hidden(!editable);
            field.set_disabled(!editable);
        }
        self.fraction.set_hidden(mode != Mode::Precision);
        if mode == Mode::Countdown
            && let Some(deadline) = timer.countdown.ends_at
        {
            let end = Date::new(&(deadline as f64).into());
            self.status.set_text_content(Some(&format!(
                "Ends at {:02}:{:02}:{:02}",
                end.get_hours(),
                end.get_minutes(),
                end.get_seconds()
            )));
        } else {
            self.status
                .set_text_content(Some(if editable { "" } else { label }));
        }
        self.action.set_text_content(Some(action));
        toggle(&self.reset, "disabled", status == Status::Idle);
    }

    pub fn paint(&self, doc: &Document, timer: &Timer, now: u64, force: bool) {
        let mode = timer.mode;
        let ms = timer.time(now);
        if mode == Mode::Precision {
            self.fraction
                .set_text_content(Some(&format!(".{:03}", ms % 1000)));
        }
        let second = mode.seconds(ms);
        if self.last_second.replace(Some(second)) == Some(second) && !force {
            return;
        }

        let text = mode.readout(ms);
        let status = timer.status(mode);
        if mode != Mode::Countdown || status != Status::Idle || self.seconds.validity().valid() {
            let (left, right) = text.rsplit_once(':').unwrap();
            self.left.set_text_content(Some(left));
            self.right.set_text_content(Some(right));
        }
        toggle(&self.digits, "data-hours", text.len() > 5);
        toggle(&self.digits, "data-long", text.len() > 8);
        let sweep = if mode == Mode::Countdown {
            ms as f64 / (timer.countdown.custom_seconds * 1000) as f64
        } else if status == Status::Idle {
            1.0
        } else {
            (second % 60) as f64 / 60.0
        };
        // Reuse the browser's decimal conversion for the CSS fraction.
        if let Ok(value) = js_sys::Number::from(sweep).to_string_with_radix(10) {
            let _ = self
                .dial
                .style()
                .set_property("--sweep", &String::from(value));
        }
        match status {
            Status::Idle => doc.set_title(&self.page_title),
            Status::Finished => doc.set_title(&format!("Time’s up · {}", self.page_title)),
            _ => doc.set_title(&format!("{text} · {}", self.page_title)),
        }
    }
}
