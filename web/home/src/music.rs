//! Single-track player. The native media element owns playback, including
//! playback started with native controls while the document was loading.
mod playback;

use crate::dom::{by_id, document, listen, window};
use playback::{Playback, State};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Event, EventTarget, HtmlInputElement, HtmlMediaElement as Audio, ResizeObserver};

// Background hints only own an untouched player. Once the listener plays or
// seeks, even a pause at zero belongs to the listener across page restores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Preload {
    Idle,
    Requested,
    User,
}

impl Preload {
    fn update(self, enabled: bool, paused: bool, position: f64) -> Self {
        if self == Self::User || !paused || position != 0.0 {
            Self::User
        } else if enabled {
            Self::Requested
        } else {
            Self::Idle
        }
    }
}

struct Player {
    audio: Audio,
    seek: HtmlInputElement,
    // The static range uses whole seconds. A floating-point parser here
    // would ship its conversion tables with every homepage visit.
    listed_duration: u32,
    visible: Cell<bool>,
    readout: Cell<Option<(u32, f64)>>,
    preview: Cell<bool>,
    playback: Cell<Playback>,
    preload: Cell<Preload>,
}

fn toggle(id: &str, class: &str, active: bool) {
    if let Some(el) = document().get_element_by_id(id) {
        let _ = el.class_list().toggle_with_force(class, active);
    }
}

fn timestamp(seconds: f64) -> String {
    let s = seconds as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Player {
    fn on(self: &Rc<Self>, target: &EventTarget, events: &[&str], action: fn(&Rc<Self>, Event)) {
        for event in events {
            let player = self.clone();
            listen(target, event, move |e| action(&player, e));
        }
    }

    fn display(&self, playback: Playback) {
        self.playback.set(playback);
        let state = playback.state;
        let playing = state == State::Playing;
        let pending = state == State::Starting;
        let label = match state {
            State::Paused => "Play music",
            State::Starting => "Cancel loading",
            State::Playing => "Pause music",
            State::Failed => "Playback failed. Try again",
        };
        toggle("play-icon", "hidden", playing);
        toggle("pause-icon", "hidden", !playing);
        toggle("playing-indicator", "opacity-0", !playing);
        let button = by_id("play-btn");
        button.set_title(label);
        let _ = button.set_attribute("aria-label", label);
        let _ = button.set_attribute("aria-busy", if pending { "true" } else { "false" });
        let _ = button.set_attribute(
            "aria-pressed",
            if playing || pending { "true" } else { "false" },
        );
    }

    fn sync(&self) {
        let stopped = self.audio.paused() || self.audio.ended();
        let buffered = !stopped && self.audio.ready_state() >= Audio::HAVE_FUTURE_DATA;
        self.display(self.playback.get().observe(stopped, buffered));
    }

    fn stop(&self, state: State) {
        let stopped = self.playback.get().request(state);
        if !self.audio.paused() {
            let _ = self.audio.pause();
        }
        self.display(stopped);
    }

    fn exhausted(&self) -> bool {
        self.audio.error().is_some() || self.audio.network_state() == Audio::NETWORK_NO_SOURCE
    }

    fn background_preload(&self, enabled: bool) {
        let audio = &self.audio;
        let next = self
            .preload
            .get()
            .update(enabled, audio.paused(), audio.current_time());
        if self.preload.replace(next) == next {
            return;
        }
        // Changing the hint lets the browser suspend or continue the same
        // media request. Calling load() here would discard buffered samples.
        match next {
            Preload::Idle => {
                audio.set_preload("none");
                let _ = audio.set_attribute("data-music-cache", "idle");
            }
            Preload::Requested => {
                audio.set_preload("auto");
                let _ = audio.set_attribute("data-music-cache", "native");
            }
            Preload::User => {}
        }
    }

    fn toggle_play(self: &Rc<Self>) {
        self.preload.set(Preload::User);
        if !self.audio.paused() || self.playback.get().state == State::Starting {
            self.stop(State::Paused);
            return;
        }
        let request = self.playback.get().request(State::Starting);
        self.display(request);
        self.audio.set_preload("auto");
        if self.exhausted() {
            self.audio.load();
        }
        let _ = self.audio.set_attribute("data-music-cache", "native");
        // Keep play() inside the gesture. Only its result may be deferred.
        let Ok(play) = self.audio.play() else {
            self.stop(State::Failed);
            return;
        };
        let player = self.clone();
        spawn_local(async move {
            let result = JsFuture::from(play).await;
            if !player.playback.get().accepts(request) {
                return;
            }
            if result.is_err() {
                player.stop(State::Failed);
            } else {
                player.sync();
            }
        });
    }

    fn duration(&self) -> f64 {
        let duration = self.audio.duration();
        if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            f64::from(self.listed_duration)
        }
    }

    fn progress(&self) {
        if document().hidden() {
            return;
        }
        let length = self.duration();
        if length == 0.0 {
            self.preview.set(false);
        }
        let pos = if self.preview.get() {
            self.seek.value_as_number()
        } else {
            self.audio.current_time()
        }
        .min(length);
        self.sync_readout(pos, length);
        if !self.visible.get() {
            return;
        }
        let hundredths = if length > 0.0 {
            (pos / length * 10_000.0).round() as u32
        } else {
            0
        };
        let pct = format!("{}.{:02}%", hundredths / 100, hundredths % 100);
        let _ = by_id("progress-fill").style().set_property("width", &pct);
        let _ = by_id("progress-thumb").style().set_property("left", &pct);
    }

    // Keep the native range and its accessible value live offscreen.
    // Media events can fire many times within a displayed second.
    fn sync_readout(&self, pos: f64, length: f64) {
        let readout = (pos as u32, length);
        let previous = self.readout.replace(Some(readout));
        if previous.map(|(_, duration)| duration) != Some(length) {
            self.seek.set_disabled(length == 0.0);
            self.seek.set_max(&(length.ceil() as u32).to_string());
        }
        if !self.preview.get() {
            let value = if pos >= length {
                length.ceil()
            } else {
                pos.round()
            };
            if self.seek.value_as_number() != value {
                self.seek.set_value_as_number(value);
            }
        }
        if previous != Some(readout) {
            let (pos, length) = (timestamp(pos), timestamp(length));
            let _ = self
                .seek
                .set_attribute("aria-valuetext", &format!("{pos} of {length}"));
            by_id("time-display").set_text_content(Some(&format!("{pos} / {length}")));
        }
    }

    fn volume(&self) {
        let muted = self.audio.muted() || self.audio.volume() == 0.0;
        let label = if self.audio.muted() { "Unmute" } else { "Mute" };
        by_id("volume-btn").set_title(label);
        let _ = by_id("volume-btn").set_attribute("aria-label", label);
        toggle("volume-on-icon", "hidden", muted);
        toggle("volume-off-icon", "hidden", !muted);
    }
}

fn observe_title() {
    let Ok(Some(track)) = document().query_selector(".track-scroll-container") else {
        return;
    };
    let Ok(Some(label)) = track.query_selector(".track-label") else {
        return;
    };
    let container = track.clone();
    let text = label.clone().unchecked_into::<web_sys::HtmlElement>();
    let measure = move || {
        let overflow = text.offset_width() > container.client_width() + 5;
        let _ = container
            .class_list()
            .toggle_with_force("can-scroll", overflow);
    };
    let check = Closure::<dyn FnMut()>::new(measure.clone());
    if let Ok(observer) = ResizeObserver::new(check.as_ref().unchecked_ref()) {
        observer.observe(&track);
        observer.observe(&label);
        check.forget();
    } else {
        measure();
        listen(&window(), "resize", move |_| measure());
    }
}

pub fn mount() -> impl Fn(bool) {
    let seek: HtmlInputElement = by_id("track-position").unchecked_into();
    let player = Rc::new(Player {
        audio: by_id("audio-player").unchecked_into(),
        listed_duration: seek.max().parse().unwrap_or_default(),
        seek,
        visible: Cell::new(true),
        readout: Cell::default(),
        preview: Cell::new(false),
        playback: Cell::default(),
        preload: Cell::new(Preload::Idle),
    });
    let audio = &player.audio;
    audio.set_volume(0.7);
    player.on(&by_id("play-btn"), &["click"], |p, e| {
        e.prevent_default();
        e.stop_propagation();
        p.toggle_play();
    });
    player.on(
        audio,
        &["play", "playing", "pause", "waiting", "ended"],
        |p, _| p.sync(),
    );
    // Errors on <source> don't bubble. Let the browser try the second codec first.
    let on_error = |p: &Rc<Player>, _: Event| {
        if p.exhausted() && matches!(p.playback.get().state, State::Starting | State::Playing) {
            p.stop(State::Failed);
        }
    };
    player.on(audio, &["error"], on_error);
    let sources = audio.children();
    for i in 0..sources.length() {
        if let Some(source) = sources.item(i) {
            player.on(&source, &["error"], on_error);
        }
    }
    player.on(
        audio,
        &[
            "loadedmetadata",
            "durationchange",
            "timeupdate",
            "seeked",
            "emptied",
        ],
        |p, _| p.progress(),
    );
    player.on(
        &player.seek,
        &["input", "change", "pointercancel"],
        |p, e| {
            p.preview.set(e.type_() == "input");
            if e.type_() == "change" {
                // Before metadata arrives, currentTime sets the start position.
                p.preload.set(Preload::User);
                p.audio
                    .set_current_time(p.seek.value_as_number().min(p.duration()));
            }
            p.progress();
        },
    );
    player.on(&by_id("volume-btn"), &["click"], |p, _| {
        p.audio.set_muted(!p.audio.muted())
    });
    player.on(audio, &["volumechange"], |p, _| p.volume());
    for id in ["prev-btn", "next-btn"] {
        player.on(&by_id(id), &["click"], |p, _| {
            p.preview.set(false);
            p.preload.set(Preload::User);
            p.audio.set_current_time(0.0);
            p.progress();
        });
    }
    player.on(&window(), &["pagehide"], |p, _| p.stop(State::Paused));
    player.on(&document(), &["visibilitychange"], |p, _| p.progress());
    player.sync();
    player.progress();
    player.volume();
    if let Ok(Some(bar)) = by_id("play-btn").closest(".music-bar") {
        let player = player.clone();
        crate::observe(&bar.clone(), "64px 0px", move |visible, _| {
            let was_visible = player.visible.replace(visible);
            let _ = bar.toggle_attribute_with_force("data-offscreen", !visible);
            if visible && !was_visible {
                player.progress();
            }
        });
    }
    observe_title();
    move |enabled| player.background_preload(enabled)
}

#[cfg(test)]
mod tests {
    use super::{Preload, timestamp};

    #[test]
    fn untouched_player_can_suspend_and_resume_the_same_preload() {
        let warming = Preload::Idle.update(true, true, 0.0);
        assert_eq!(warming, Preload::Requested);
        assert_eq!(warming.update(true, true, 0.0), warming);
        let idle = warming.update(false, true, 0.0);
        assert_eq!(idle, Preload::Idle);
        assert_eq!(idle.update(true, true, 0.0), warming);
    }

    #[test]
    fn returning_to_the_page_leaves_native_playback_and_seeks_alone() {
        for player in [
            Preload::Idle.update(true, false, 0.0),
            Preload::Requested.update(false, true, 38.0),
            Preload::User,
        ] {
            assert_eq!(player, Preload::User);
            assert_eq!(player.update(false, true, 0.0), Preload::User);
            assert_eq!(player.update(true, true, 0.0), Preload::User);
        }
    }

    #[test]
    fn player_clock_uses_elapsed_whole_seconds() {
        assert_eq!(timestamp(0.0), "0:00");
        assert_eq!(timestamp(59.99), "0:59");
        assert_eq!(timestamp(60.0), "1:00");
        assert_eq!(timestamp(223.75), "3:43");
    }
}
