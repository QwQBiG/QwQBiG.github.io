//! The reader owns navigation. The optional discussion module can be absent,
//! loading, or already mounted when a cached article returns to the screen.
use js_sys::Array;
use std::cell::OnceCell;
use ui::document;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

thread_local! {
    static VIEW: OnceCell<IntersectionObserver> = const { OnceCell::new() };
}

pub fn install() {
    let callback = Closure::wrap(Box::new(|entries: Array, observer: IntersectionObserver| {
        for item in entries.iter() {
            let entry: IntersectionObserverEntry = item.unchecked_into();
            if entry.is_intersecting() && entry.target().is_connected() {
                observer.disconnect();
                let _ = crate::modules::request("comments");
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
                let _ = crate::modules::request("comments");
            }
        }
    });
}
