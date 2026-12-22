mod sound;
mod state;
mod view;

#[cfg(test)]
mod tests;

use asyncband::watch;
use js_sys::Date;
use std::{
    cell::Cell,
    rc::{Rc, Weak},
};
use wasm_bindgen::{JsCast, closure::Closure, prelude::wasm_bindgen};
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    Document, Event, EventTarget, KeyboardEvent, PageTransitionEvent, Performance, StorageEvent,
    Window,
};

use sound::Sound;
use state::{Mode, STORAGE_KEY, Timer, Update};
use view::View;

enum Pending {
    Timeout(i32),
    Frame(i32),
}

struct App {
    window: Window,
    document: Document,
    view: Rc<View>,
    sound: Sound,
    performance: Performance,
    origin: Cell<f64>,
    pending: Cell<Option<Pending>>,
    wake: Closure<dyn FnMut()>,
    state: watch::Receiver<Timer>,
    changes: watch::Sender<Timer>,
}

impl App {
    fn now(&self) -> u64 {
        (self.origin.get() + self.performance.now()) as u64
    }

    // Resample wall time after suspension. Between transitions, performance.now
    // keeps fractional elapsed time independent of system clock adjustments.
    fn anchor(&self) {
        self.origin.set(Date::now() - self.performance.now());
    }

    fn linked_mode(&self) -> Option<Mode> {
        Mode::from_hash(&self.window.location().hash().ok()?)
    }

    fn restore(&self) {
        self.anchor();
        let mut timer = self.state.get();
        if let Ok(Some(storage)) = self.window.local_storage()
            && let Ok(data) = storage.get_item(STORAGE_KEY)
        {
            timer = Timer::restore(data.as_deref().unwrap_or_default(), self.now());
        }
        if let Some(mode) = self.linked_mode() {
            timer.mode = mode;
        }
        self.view.sync_fields(&timer);
        // A deep link selects this tab's dial without writing to the others.
        self.changes.send_replace(timer);
        self.refresh();
    }

    fn save(&self, timer: Timer) {
        if timer == self.state.get() {
            return;
        }
        self.changes.send_replace(timer);
        if let Ok(Some(storage)) = self.window.local_storage()
            && let Ok(json) = serde_json::to_string(&timer)
        {
            let _ = storage.set_item(STORAGE_KEY, &json);
        }
        self.refresh();
    }

    fn cancel(&self) {
        match self.pending.take() {
            Some(Pending::Timeout(id)) => self.window.clear_timeout_with_handle(id),
            Some(Pending::Frame(id)) => {
                let _ = self.window.cancel_animation_frame(id);
            }
            None => {}
        }
    }

    fn refresh(&self) {
        self.cancel();
        self.render(true);
    }

    fn render(&self, force: bool) {
        let mut timer = self.state.get();
        let now = self.now();
        if let Some(lateness) = timer.tick(now) {
            // Expiry follows from the saved deadline. A background wakeup
            // must never overwrite a newer edit from a different tab.
            self.changes.send_replace(timer);
            if lateness < 3000 {
                let _ = self.sound.chime();
            }
        }
        self.view.paint(&self.document, &timer, now, force);
        let callback = self.wake.as_ref().unchecked_ref();
        self.pending
            .set(match timer.next_update(now, self.document.hidden()) {
                None => None,
                Some(Update::Frame) => self
                    .window
                    .request_animation_frame(callback)
                    .ok()
                    .map(Pending::Frame),
                Some(Update::Delay(ms)) => self
                    .window
                    .set_timeout_with_callback_and_timeout_and_arguments_0(callback, ms as i32)
                    .ok()
                    .map(Pending::Timeout),
            });
    }

    // Numeric frames sample current state directly. Only mode/status changes
    // need to wake the controls, never every frame of the precision clock.
    fn watch_controls(&self) {
        let view = self.view.clone();
        let mut changes = self.changes.subscribe();
        let mut previous = changes.get();
        view.controls(&previous, None);
        spawn_local(async move {
            while let Ok(next) = changes.recv().await {
                view.controls(&next, Some(&previous));
                previous = next;
            }
        });
    }

    fn on(
        self: &Rc<Self>,
        target: &EventTarget,
        event: &str,
        handler: impl Fn(&Self, Event) + 'static,
    ) {
        let app = self.clone();
        ui::listen(target, event, move |event| handler(&app, event));
    }

    fn bind_controls(self: &Rc<Self>) {
        let view = &self.view;
        for field in [&view.minutes, &view.seconds] {
            let input = field.clone();
            self.on(field, "focus", move |_, _| input.select());
            let input = field.clone();
            self.on(field, "input", move |app, _| {
                let raw = input.value();
                let clean: String = raw.chars().filter(char::is_ascii_digit).take(2).collect();
                if raw != clean {
                    input.set_value(&clean);
                }
                let mut timer = app.state.get();
                app.view.edit_duration(&mut timer);
                app.save(timer);
            });
            let input = field.clone();
            self.on(field, "blur", move |_, _| {
                input.set_value(&format!("{:02}", view::value(&input)));
            });
        }
        self.on(&view.edit, "click", |app, _| {
            let _ = app.view.minutes.focus();
        });
        self.on(&view.minutes, "keydown", |app, event| {
            let key = event.unchecked_into::<KeyboardEvent>();
            if key.key() == "Enter" {
                key.prevent_default();
                let _ = app.view.seconds.focus();
            }
        });
        for &(mode, ref button) in &view.modes {
            self.on(button, "click", move |app, _| {
                let mut timer = app.state.get();
                if mode == timer.mode {
                    return;
                }
                if app.linked_mode().is_some()
                    && let Ok(history) = app.window.history()
                    && let Ok(state) = history.state()
                {
                    let _ = history.replace_state_with_url(
                        &state,
                        "",
                        Some(&format!("#{}", mode.name())),
                    );
                }
                timer.mode = mode;
                app.view.sync_fields(&timer);
                app.save(timer);
            });
        }
        self.on(&view.card, "submit", |app, event| {
            event.prevent_default();
            let mut timer = app.state.get();
            timer.toggle(app.now());
            app.save(timer);
        });
        self.on(&view.reset, "click", |app, _| {
            let mut timer = app.state.get();
            timer.reset();
            app.view.sync_fields(&timer);
            app.save(timer);
        });
        view.sound.set_hidden(!Sound::supported(&self.window));
        self.on(&view.sound, "click", |app, _| {
            app.sound.toggle(app.view.sound.clone())
        });
    }

    fn bind_lifecycle(self: &Rc<Self>) {
        self.on(&self.window, "storage", |app, event| {
            let change = event.unchecked_into::<StorageEvent>();
            if change.key().as_deref().is_none_or(|key| key == STORAGE_KEY)
                && let Ok(Some(storage)) = app.window.local_storage()
                && change.storage_area() == Some(storage)
            {
                app.restore();
            }
        });
        self.on(&self.window, "hashchange", |app, _| app.restore());
        self.on(&self.window, "pagehide", |app, _| app.cancel());
        self.on(&self.window, "pageshow", |app, event| {
            if event.unchecked_into::<PageTransitionEvent>().persisted() {
                app.restore();
            }
        });
        self.on(&self.document, "visibilitychange", |app, _| {
            app.anchor();
            app.refresh();
        });
    }
}

#[wasm_bindgen(start)]
pub fn mount() {
    let window = ui::window();
    let document = ui::document();
    let (changes, state) = watch::channel(Timer::default());
    let app = Rc::new_cyclic(|weak: &Weak<App>| {
        let owner = weak.clone();
        App {
            view: Rc::new(View::new(&document)),
            performance: window.performance().expect("performance clock"),
            window,
            document,
            sound: Sound::default(),
            origin: Cell::new(0.0),
            pending: Cell::new(None),
            wake: Closure::new(move || {
                if let Some(app) = owner.upgrade() {
                    app.render(false);
                }
            }),
            state,
            changes,
        }
    });
    app.bind_controls();
    app.bind_lifecycle();
    app.restore();
    app.watch_controls();
    app.view.primary.remove_attribute("disabled").unwrap();
    app.view.card.remove_attribute("inert").unwrap();
    ui::mount_inner_page();
    app.document
        .document_element()
        .unwrap()
        .set_attribute("data-ready", "true")
        .unwrap();
}
