//! Single-track player. The native media element owns playback, including
//! any play request made by the first-click handler before WASM was ready.
use crate::dom::{by_id, document, listen, window};
use js_sys::{Array, Reflect};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortController, AbortSignal, Blob, Cache, Event, EventTarget, HtmlInputElement,
    HtmlMediaElement as Audio, HtmlSourceElement, PageTransitionEvent, Request, RequestCache,
    RequestInit, ResizeObserver, Response, Url,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Playback {
    Paused,
    Starting,
    Playing,
    Failed,
}

struct Player {
    audio: Audio,
    seek: HtmlInputElement,
    preview: Cell<bool>,
    state: Cell<Playback>,
    revision: Cell<u32>,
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

    fn display(&self, state: Playback) {
        self.state.set(state);
        let playing = state == Playback::Playing;
        let pending = state == Playback::Starting;
        let label = match state {
            Playback::Paused => "Play music",
            Playback::Starting => "Cancel loading",
            Playback::Playing => "Pause music",
            Playback::Failed => "Playback failed. Try again",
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
        let state = if self.audio.paused() || self.audio.ended() {
            if self.state.get() == Playback::Failed {
                return;
            }
            Playback::Paused
        } else if self.audio.ready_state() < Audio::HAVE_FUTURE_DATA {
            Playback::Starting
        } else {
            Playback::Playing
        };
        self.display(state);
    }

    fn stop(&self, state: Playback) {
        self.revision.set(self.revision.get().wrapping_add(1));
        if !self.audio.paused() {
            let _ = self.audio.pause();
        }
        self.display(state);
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
        if !self.audio.paused() || self.state.get() == Playback::Starting {
            self.stop(Playback::Paused);
            return;
        }
        let revision = self.revision.get().wrapping_add(1);
        self.revision.set(revision);
        self.display(Playback::Starting);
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
            self.stop(Playback::Failed);
            return;
        };
        let player = self.clone();
        spawn_local(async move {
            let result = JsFuture::from(play).await;
            if player.revision.get() != revision {
                return;
            }
            if result.is_err() {
                player.stop(Playback::Failed);
            } else {
                player.sync();
            }
        });
    }

    fn progress(&self) {
        if document().hidden() {
            return;
        }
        let duration = self.audio.duration();
        let length = if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            0.0
        };
        if length == 0.0 {
            self.preview.set(false);
        }
        let pos = if self.preview.get() {
            self.seek.value_as_number()
        } else {
            self.audio.current_time()
        }
        .min(length);
        let hundredths = if length > 0.0 {
            (pos / length * 10_000.0).round() as u32
        } else {
            0
        };
        let pct = format!("{}.{:02}%", hundredths / 100, hundredths % 100);
        let _ = by_id("progress-fill").style().set_property("width", &pct);
        let _ = by_id("progress-thumb").style().set_property("left", &pct);
        self.seek.set_disabled(length == 0.0);
        self.seek.set_max(&(length.ceil() as u32).to_string());
        if !self.preview.get() {
            self.seek.set_value_as_number(if pos >= length {
                length.ceil()
            } else {
                pos.round()
            });
        }
        let (pos, length) = (timestamp(pos), timestamp(length));
        let _ = self
            .seek
            .set_attribute("aria-valuetext", &format!("{pos} of {length}"));
        by_id("time-display").set_text_content(Some(&format!("{pos} / {length}")));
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
        }
    }

    fn warm(self: &Rc<Self>) {
        if document().hidden()
            || document().ready_state() != "complete"
            || self.audio.preload() != "none"
            || !self.audio.paused()
            || self.audio.current_time() > 0.0
            || self.warming.borrow().is_some()
        {
            return;
        }
        let connection = Reflect::get(&window().navigator(), &"connection".into()).ok();
        if connection.and_then(|c| Reflect::get(&c, &"saveData".into()).ok()) == Some(JsValue::TRUE)
        {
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
        let _ = self.audio.set_attribute("data-music-cache", "warming");
        let player = self.clone();
        spawn_local(async move {
            let result = prepare(&source, &signal).await;
            if signal.aborted() {
                return;
            }
            player.warming.take();
            let audio = &player.audio;
            if !audio.paused() || audio.current_time() > 0.0 {
                return;
            }
            audio.set_preload("auto");
            match result {
                Ok((blob, from)) => {
                    let _ = audio.set_attribute("data-music-cache", from);
                    if let Ok(url) = Url::create_object_url_with_blob(&blob) {
                        audio.set_src(&url);
                    }
                }
                Err(_) => {
                    let _ = audio.set_attribute("data-music-cache", "unavailable");
                }
            }
            audio.load();
        });
    }
}

fn sources(audio: &Audio) -> impl Iterator<Item = HtmlSourceElement> {
    let nodes = audio.children();
    (0..nodes.length()).filter_map(move |i| nodes.item(i)?.dyn_into().ok())
}

async fn audio_blob(response: Response, mime: &str) -> Result<Blob, JsValue> {
    let headers = response.headers();
    let kind = headers
        .get("content-type")?
        .unwrap_or_default()
        .to_ascii_lowercase();
    if response.status() != 200
        || headers.has("content-range")?
        || !(kind.starts_with("audio/")
            || kind.split(';').next() == Some("application/octet-stream"))
    {
        return Err(JsValue::UNDEFINED);
    }
    let blob: Blob = JsFuture::from(response.blob()?).await?.dyn_into()?;
    if blob.size() == 0.0 {
        return Err(JsValue::UNDEFINED);
    }
    blob.slice_with_i32_and_i32_and_content_type(0, blob.size() as i32, mime)
}

fn previous_version(url: &str, old: &str) -> bool {
    // Only evict a version of this same track. Leave other tracks, origins
    // and variations with additional query parameters untouched.
    let versioned = |part: &str| !part.is_empty() && !part.contains('&');
    match (url.split_once("?v="), old.split_once("?v=")) {
        (Some((path, new)), Some((other, prev))) => {
            path == other && new != prev && versioned(new) && versioned(prev)
        }
        _ => false,
    }
}

async fn save(cache: Cache, url: String, blob: Blob) -> Result<(), JsValue> {
    let response = Response::new_with_opt_blob(Some(&blob))?;
    JsFuture::from(cache.put_with_str(&url, &response)).await?;
    let keys = JsFuture::from(cache.keys()).await?;
    for key in Array::from(&keys) {
        let old = key.dyn_into::<Request>()?.url();
        if previous_version(&url, &old) {
            JsFuture::from(cache.delete_with_str(&old)).await?;
        }
    }
    Ok(())
}

async fn prepare(
    source: &HtmlSourceElement,
    signal: &AbortSignal,
) -> Result<(Blob, &'static str), JsValue> {
    let url = source.src();
    let mime = source.type_();
    let cache = match window().caches() {
        Ok(storage) if !storage.is_null() && !storage.is_undefined() => {
            JsFuture::from(storage.open("iqwqi-music-v1"))
                .await
                .ok()
                .and_then(|v| v.dyn_into::<Cache>().ok())
        }
        _ => None,
    };
    if let Some(cache) = &cache
        && !signal.aborted()
        && let Ok(hit) = JsFuture::from(cache.match_with_str(&url)).await
        && let Ok(response) = hit.dyn_into::<Response>()
        && let Ok(blob) = audio_blob(response, &mime).await
    {
        return Ok((blob, "cache"));
    }
    if signal.aborted() {
        return Err(JsValue::UNDEFINED);
    }
    let opts = RequestInit::new();
    opts.set_cache(RequestCache::ForceCache);
    opts.set_signal(Some(signal));
    let _ = Reflect::set(&opts, &"priority".into(), &"low".into());
    let response = JsFuture::from(window().fetch_with_str_and_init(&url, &opts)).await?;
    let blob = audio_blob(response.dyn_into()?, &mime).await?;
    if let Some(cache) = cache.filter(|_| !signal.aborted()) {
        let copy = blob.clone();
        spawn_local(async move {
            let _ = save(cache, url, copy).await;
        });
    }
    Ok((blob, "network"))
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
    measure();
    let check = Closure::<dyn FnMut()>::new(measure.clone());
    if let Ok(observer) = ResizeObserver::new(check.as_ref().unchecked_ref()) {
        observer.observe(&track);
        observer.observe(&label);
        check.forget();
    } else {
        listen(&window(), "resize", move |_| measure());
    }
}

pub fn mount() {
    let player = Rc::new(Player {
        audio: by_id("audio-player").unchecked_into(),
        seek: by_id("track-position").unchecked_into(),
        preview: Cell::new(false),
        state: Cell::new(Playback::Paused),
        revision: Cell::new(0),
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
        if p.exhausted() && matches!(p.state.get(), Playback::Starting | Playback::Playing) {
            p.stop(Playback::Failed);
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
            let length = p.audio.duration();
            if e.type_() == "change" && length.is_finite() && length > 0.0 {
                p.audio
                    .set_current_time(p.seek.value_as_number().min(length));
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
        p.stop(Playback::Paused);
        if !e
            .dyn_ref::<PageTransitionEvent>()
            .is_some_and(|e| e.persisted())
        {
            p.release_blob();
        }
    });
    player.on(&window(), &["load", "pageshow"], |p, _| p.warm());
    player.on(&document(), &["visibilitychange"], |p, _| {
        p.progress();
        p.warm();
    });
    player.sync();
    player.progress();
    player.volume();
    observe_title();
    player.warm();
}

#[cfg(test)]
mod tests {
    use super::{previous_version, timestamp};

    #[test]
    fn cache_cleanup_keeps_other_tracks_and_variants() {
        let url = "https://iqwqi.win/song.mp3?v=new";
        assert!(previous_version(url, "https://iqwqi.win/song.mp3?v=old"));
        for other in [
            url,
            "https://iqwqi.win/song.mp3",
            "https://iqwqi.win/other.mp3?v=old",
            "https://other.win/song.mp3?v=old",
            "https://iqwqi.win/song.mp3?v=old&mix=1",
        ] {
            assert!(!previous_version(url, other));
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
