//! Load optional reader modules once per document, including soft navigations.
use std::cell::Cell;
use ui::{document, listen};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Event, InputEvent};

pub fn mount() {
    let doc = document();
    if let Ok(event) = Event::new("reader:mount") {
        let _ = doc.dispatch_event(&event);
    }
    let input = doc.get_element_by_id("search-input");
    let pending = input.is_some_and(|field| !field.has_attribute("data-bound"));
    watch_draft(pending);
    if pending {
        let _ = request("search");
    }
}

// The field is editable while WebAssembly is in flight. A clear counts
// as an edit, but tapping the field only cancels delayed focus and scroll.
fn draft(event: Event) {
    let Some(input) = document().get_element_by_id("search-input") else {
        return;
    };
    let kind = event.type_();
    match kind.as_str() {
        "pointerdown" | "wheel" | "keydown" => {
            let _ = input.set_attribute("data-interacted", "");
        }
        _ if event.target().as_ref() == Some(input.as_ref()) => {
            let composing = kind == "compositionstart"
                || event
                    .dyn_ref::<InputEvent>()
                    .is_some_and(InputEvent::is_composing);
            let _ =
                input.set_attribute("data-draft", if composing { "composing" } else { "edited" });
        }
        _ => {}
    }
}

// Detach all temporary handlers on navigation or when search takes over.
fn watch_draft(enabled: bool) {
    thread_local! {
        static ACTIVE: Cell<bool> = const { Cell::new(false) };
        static HANDLER: Closure<dyn FnMut(Event)> = Closure::new(draft);
    }
    if ACTIVE.replace(enabled) == enabled {
        return;
    }
    let doc = document();
    HANDLER.with(|listener| {
        let callback = listener.as_ref().unchecked_ref();
        for event in [
            "input",
            "compositionstart",
            "compositionend",
            "pointerdown",
            "wheel",
            "keydown",
        ] {
            if enabled {
                let _ = doc.add_event_listener_with_callback(event, callback);
            } else {
                let _ = doc.remove_event_listener_with_callback(event, callback);
            }
        }
    });
}

pub fn install() {
    listen(&document(), "search:ready", |_| watch_draft(false));
}

pub fn request(name: &str) -> Result<(), JsValue> {
    let module = format!("{name}-module");
    let doc = document();
    if doc.get_element_by_id(&module).is_some() {
        return Ok(());
    }
    let base = doc
        .get_element_by_id("reader-module")
        .and_then(|entry| entry.get_attribute(&format!("data-{name}")))
        .filter(|url| {
            url.strip_prefix("/pkg/")
                .is_some_and(|key| key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()))
        })
        .ok_or_else(|| JsValue::from_str("Missing reader module URL"))?;
    let head = doc.head().ok_or(JsValue::NULL)?;
    if name == "comments" {
        let style = doc.create_element("link")?;
        style.set_id("comments-styles");
        style.set_attribute("rel", "stylesheet")?;
        style.set_attribute("href", &format!("{base}/comments.css"))?;
        head.append_child(&style)?;
    } else {
        preload("/posts.json", "application/json")?;
    }
    preload(&format!("{base}/{name}_bg.wasm"), "application/wasm")?;
    let script = doc.create_element("script")?;
    script.set_id(&module);
    script.set_attribute("type", "module")?;
    script.set_attribute("src", &format!("{base}/{name}.js"))?;
    head.append_child(&script)?;
    Ok(())
}

fn preload(url: &str, mime: &str) -> Result<(), JsValue> {
    let doc = document();
    let head = doc.head().ok_or(JsValue::NULL)?;
    let link = doc.create_element("link")?;
    for (key, value) in [
        ("rel", "preload"),
        ("as", "fetch"),
        ("type", mime),
        ("crossorigin", "anonymous"),
        ("href", url),
    ] {
        link.set_attribute(key, value)?;
    }
    head.append_child(&link)?;
    Ok(())
}
