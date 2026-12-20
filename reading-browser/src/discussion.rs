//! The reader owns navigation. The optional discussion module can be absent,
//! loading, or already mounted when a cached article returns to the screen.
use js_sys::Array;
use std::cell::OnceCell;
use ui::document;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Event, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

thread_local! {
    static VIEW: OnceCell<IntersectionObserver> = const { OnceCell::new() };
}

pub fn install() {
    let callback = Closure::wrap(Box::new(|entries: Array, observer: IntersectionObserver| {
        for item in entries.iter() {
            let entry: IntersectionObserverEntry = item.unchecked_into();
            if entry.is_intersecting() && entry.target().is_connected() {
                observer.disconnect();
                let _ = request();
                break;
            }
        }
    }) as Box<dyn FnMut(Array, IntersectionObserver)>);
    let options = IntersectionObserverInit::new();
    options.set_root_margin("900px 0px");
    if let Ok(observer) =
        IntersectionObserver::new_with_options(callback.as_ref().unchecked_ref(), &options)
    {
        VIEW.with(|slot| {
            let _ = slot.set(observer);
        });
        callback.forget();
    }
}

pub fn mount() {
    let doc = document();
    if doc.get_element_by_id("comments-module").is_some() {
        if let Ok(event) = Event::new("reader:mount") {
            let _ = doc.dispatch_event(&event);
        }
        return;
    }
    VIEW.with(|slot| {
        if let Some(observer) = slot.get() {
            observer.disconnect();
        }
        if let Some(panel) = doc.get_element_by_id("waline") {
            if let Some(observer) = slot.get() {
                observer.observe(&panel);
            } else {
                let _ = request();
            }
        }
    });
}

fn request() -> Result<(), JsValue> {
    let doc = document();
    if doc.get_element_by_id("comments-module").is_some() {
        return Ok(());
    }
    let Some(src) = doc
        .get_element_by_id("reader-module")
        .and_then(|s| s.get_attribute("src"))
    else {
        return Ok(());
    };
    let Some(base) = src
        .strip_suffix("/reading.js")
        .filter(|s| s.starts_with("/pkg/"))
    else {
        return Ok(());
    };
    let head = doc.head().ok_or(JsValue::NULL)?;
    let style = doc.create_element("link")?;
    style.set_id("comments-styles");
    style.set_attribute("rel", "stylesheet")?;
    style.set_attribute("href", &format!("{base}/comments.css"))?;
    head.append_child(&style)?;
    let preload = doc.create_element("link")?;
    for (key, value) in [
        ("rel", "preload"),
        ("as", "fetch"),
        ("type", "application/wasm"),
        ("crossorigin", "anonymous"),
    ] {
        preload.set_attribute(key, value)?;
    }
    preload.set_attribute("href", &format!("{base}/comments_bg.wasm"))?;
    head.append_child(&preload)?;
    let script = doc.create_element("script")?;
    script.set_id("comments-module");
    script.set_attribute("type", "module")?;
    script.set_attribute("src", &format!("{base}/comments.js"))?;
    head.append_child(&script)?;
    Ok(())
}
