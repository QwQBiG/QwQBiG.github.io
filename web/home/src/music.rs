//! Single-track player. The native media element owns playback, including
//! playback started with native controls while the document was loading.
mod cache;
mod playback;

use crate::dom::{by_id, document, listen, window};
use cache::{prepare, sources};
use playback::{Playback, State};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortController, Event, EventTarget, HtmlInputElement, HtmlMediaElement as Audio,
    PageTransitionEvent, ResizeObserver, Url,
};

const WARMUP_DELAY_MS: i32 = 250;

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
    warming: RefCell<Option<AbortController>>,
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

    fn release_blob(&self) {
        if let Some(url) = self
            .audio
            .get_attribute("src")
            .filter(|s| s.starts_with("blob:"))
        {
            let _ = Url::revoke_object_url(&url);
            let _ = self.audio.remove_attribute("src");
        }
    }

    fn toggle_play(self: &Rc<Self>) {
        self.cancel_warmup();
        if !self.audio.paused() || self.playback.get().state == State::Starting {
            self.stop(State::Paused);
            return;
        }
        let request = self.playback.get().request(State::Starting);
        self.display(request);
        self.audio.set_preload("auto");
        if self.exhausted() {
            self.release_blob();
            self.audio.load();
        }
        if !self.audio.has_attribute("src") {
            let _ = self.audio.set_attribute("data-music-cache", "native");
        }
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

    fn cancel_warmup(&self) {
        if let Some(controller) = self.warming.take() {
            controller.abort();
            let _ = self.audio.set_attribute("data-music-cache", "idle");
        }
    }

    fn warm(self: &Rc<Self>) {
        if document().ready_state() != "complete"
            || self.audio.preload() != "none"
            || !self.audio.paused()
            || self.audio.current_time() > 0.0
            || self.warming.borrow().is_some()
        {
            return;
        }
        // Short-lived previews can opt out of repeatedly fetching the track.
        let skip_audio = window()
            .frame_element()
            .ok()
            .flatten()
            .is_some_and(|frame| frame.has_attribute("data-defer-audio"));
        if skip_audio || !ui::can_prefetch(ui::Prefetch::Speculative) {
            let _ = self.audio.set_attribute("data-music-cache", "deferred");
            return;
        }
        let Some(source) =
            sources(&self.audio).find(|s| !self.audio.can_play_type(&s.type_()).is_empty())
        else {
            return;
        };
        let Ok(controller) = AbortController::new() else {
            return;
        };
        let signal = controller.signal();
        self.warming.replace(Some(controller));
        let player = self.clone();
        spawn_local(async move {
            // The same signal covers both the hover delay and the download.
            // Old timers must never replace a newer warmup or a real play().
            crate::wait(WARMUP_DELAY_MS).await;
            if signal.aborted() {
                return;
            }
            if !ui::can_prefetch(ui::Prefetch::Speculative)
                || !player.audio.paused()
                || player.audio.current_time() > 0.0
            {
                player.cancel_warmup();
                return;
            }
            let _ = player.audio.set_attribute("data-music-cache", "warming");
            let result = prepare(&source, &signal).await;
            if signal.aborted() {
                return;
            }
            player.warming.take();
            let audio = &player.audio;
            if !audio.paused() || audio.current_time() > 0.0 {
                return;
            }
            if let Ok((blob, from)) = result
                && let Ok(url) = Url::create_object_url_with_blob(&blob)
            {
                let _ = audio.set_attribute("data-music-cache", from);
                audio.set_src(&url);
                audio.set_preload("auto");
                audio.load();
            } else {
                // A failed preview must not retry with a second native request.
                let _ = audio.set_attribute("data-music-cache", "unavailable");
            }
        });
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

pub fn mount() -> impl Fn() {
    let seek: HtmlInputElement = by_id("track-position").unchecked_into();
    let player = Rc::new(Player {
        audio: by_id("audio-player").unchecked_into(),
        listed_duration: seek.max().parse().unwrap_or_default(),
        seek,
        visible: Cell::new(true),
        readout: Cell::default(),
        preview: Cell::new(false),
        playback: Cell::default(),
        warming: RefCell::new(None),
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
    for source in sources(audio) {
        player.on(&source, &["error"], on_error);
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
                // A late cache hit must not replace the selected media.
                p.cancel_warmup();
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
            p.audio.set_current_time(0.0);
            p.progress();
        });
    }
    player.on(&window(), &["pagehide"], |p, e| {
        p.cancel_warmup();
        p.stop(State::Paused);
        if !e
            .dyn_ref::<PageTransitionEvent>()
            .is_some_and(|e| e.persisted())
        {
            p.release_blob();
        }
    });
    // Do not compete with the first card click for several MiB of bandwidth.
    // A touch tap goes straight to native play() inside the user gesture.
    let play = by_id("play-btn");
    player.on(&play, &["pointerenter", "focus"], |p, event| {
        if crate::preview_intent(&event) {
            p.warm();
        }
    });
    player.on(&play, &["pointerleave", "pointercancel", "blur"], |p, _| {
        p.cancel_warmup()
    });
    player.on(&document(), &["visibilitychange"], |p, _| {
        p.progress();
        if document().hidden() {
            p.cancel_warmup();
        }
    });
    player.sync();
    player.progress();
    player.volume();
    if let Ok(Some(bar)) = play.closest(".music-bar") {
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
    move || player.cancel_warmup()
}

#[cfg(test)]
mod tests {
    use super::timestamp;

    #[test]
    fn player_clock_uses_elapsed_whole_seconds() {
        assert_eq!(timestamp(0.0), "0:00");
        assert_eq!(timestamp(59.99), "0:59");
        assert_eq!(timestamp(60.0), "1:00");
        assert_eq!(timestamp(223.75), "3:43");
    }
}
