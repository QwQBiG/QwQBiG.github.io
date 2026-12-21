//! Sent with the HTML. A click must reach play() in the original gesture,
//! even when the main WebAssembly request is still pending.
use js_sys::{Date, Promise};
use ui::home_date::{Month, date_label, paint_digits};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Document, Element, Event, HtmlMediaElement, HtmlScriptElement, HtmlStyleElement};

#[wasm_bindgen]
extern "C" {
    // Exported by wasm-bindgen --target no-modules.
    #[wasm_bindgen(catch, js_name = startHome)]
    fn start_home() -> Result<Promise, JsValue>;
}

fn element(doc: &Document, id: &str) -> Element {
    doc.get_element_by_id(id).unwrap()
}

// The browser owns the callbacks until settlement. Keep this small module
// independent of the main player's async executor.
fn settle(
    task: Promise,
    done: impl FnOnce(JsValue) + 'static,
    failed: impl FnOnce(JsValue) + 'static,
) {
    let done = Closure::once(done);
    let failed = Closure::once(failed);
    let _ = task.then2(&done, &failed);
    let _ = done.into_js_value();
    let _ = failed.into_js_value();
}

fn reflect_playback(doc: &Document, audio: &HtmlMediaElement) {
    if doc.document_element().unwrap().has_attribute("data-ready") {
        return;
    }
    let active = !audio.paused();
    let button = element(doc, "play-btn");
    let _ = button.set_attribute("aria-pressed", if active { "true" } else { "false" });
    let _ = button.set_attribute(
        "aria-busy",
        if active && audio.ready_state() < 3 {
            "true"
        } else {
            "false"
        },
    );
    for (id, hidden) in [("play-icon", active), ("pause-icon", !active)] {
        let _ = element(doc, id)
            .class_list()
            .toggle_with_force("hidden", hidden);
    }
}

fn first_input(doc: &Document, audio: &HtmlMediaElement, e: Event) {
    let Some(button) = e
        .target()
        .and_then(|t| t.dyn_into::<Element>().ok())
        .and_then(|el| el.closest("button").ok().flatten())
    else {
        return;
    };
    let id = button.id();
    if matches!(id.as_str(), "prev-month" | "next-month") {
        Month::select_early(if id == "prev-month" { -1 } else { 1 });
    } else if id == "play-btn" {
        if audio.paused() {
            if let Ok(request) = audio.play() {
                let (page, media) = (doc.clone(), audio.clone());
                let update = move |_: JsValue| reflect_playback(&page, &media);
                settle(request, update.clone(), update);
            }
        } else {
            let _ = audio.pause();
        }
        reflect_playback(doc, audio);
    } else if let Ok(Some(root)) = button.closest("character-portrait:not([data-ready])") {
        let n = root
            .get_attribute("data-pending-clicks")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);
        let _ = root.set_attribute("data-pending-clicks", &n.saturating_add(1).to_string());
    }
}

#[wasm_bindgen(start)]
pub fn mount() -> Result<(), JsValue> {
    let window = web_sys::window().unwrap();
    let doc = window.document().unwrap();
    let root = doc.document_element().unwrap();
    let audio: HtmlMediaElement = element(&doc, "audio-player").unchecked_into();
    let fallback: HtmlStyleElement = element(&doc, "passive-mode").unchecked_into();
    let loader: HtmlScriptElement = doc.create_element("script")?.unchecked_into();
    loader.set_src(&element(&doc, "home-module").get_attribute("href").unwrap());

    let (page, media) = (doc.clone(), audio.clone());
    let clicks = Closure::<dyn FnMut(Event)>::new(move |e| first_input(&page, &media, e));
    doc.add_event_listener_with_callback("click", clicks.as_ref().unchecked_ref())?;
    let now = Date::new_0();
    let month = Month::local(&now);
    month.paint_header(month);
    paint_digits(&now);
    element(&doc, "clock-date").set_text_content(Some(&date_label(&now)));
    audio.set_controls(false);
    fallback.set_media("not all");
    if window.location().hash().as_deref() == Ok("#home-return-motion") {
        let _ = root.set_attribute("data-home-return-motion", "1");
    }

    let page = doc.clone();
    let finish = move |error: Option<JsValue>| {
        let _ = page.remove_event_listener_with_callback("click", clicks.as_ref().unchecked_ref());
        if let Some(err) = error {
            audio.set_controls(true);
            fallback.set_media("all");
            let _ = root.remove_attribute("data-home-return-motion");
            let _ = root.set_attribute("data-ready", "failed");
            web_sys::console::error_1(&err);
        }
    };
    // A script can fail before it exposes the initializer, or the initializer
    // itself can reject (e.g. the WASM response was truncated).
    let script = loader.clone();
    let loaded = Closure::once_into_js(move |event: Event| {
        script.set_onload(None);
        script.set_onerror(None);
        if event.type_() == "error" {
            finish(Some(event.into()));
            return;
        }
        match start_home() {
            Ok(task) => {
                let complete = std::rc::Rc::new(finish);
                let fail = complete.clone();
                settle(task, move |_| complete(None), move |e| fail(Some(e)));
            }
            Err(err) => finish(Some(err)),
        }
    });
    loader.set_onload(Some(loaded.unchecked_ref()));
    loader.set_onerror(Some(loaded.unchecked_ref()));
    doc.body().unwrap().append_child(&loader)?;
    Ok(())
}
