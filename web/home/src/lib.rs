mod date;
mod motion;
mod music;
mod navigation;
mod portrait;

use js_sys::Array;
use ui as dom;
use wasm_bindgen::prelude::*;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

// Each widget observes one target. A failed observation leaves it active.
fn observe(
    target: &Element,
    margin: &str,
    mut handle: impl FnMut(bool, IntersectionObserver) + 'static,
) -> bool {
    let options = IntersectionObserverInit::new();
    options.set_root_margin(margin);
    let callback = Closure::<dyn FnMut(Array, IntersectionObserver)>::new(
        move |entries: Array, observer: IntersectionObserver| {
            if let Some(entry) = entries.iter().next_back() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                handle(entry.is_intersecting(), observer);
            }
        },
    );
    let Ok(observer) =
        IntersectionObserver::new_with_options(callback.as_ref().unchecked_ref(), &options)
    else {
        return false;
    };
    observer.observe(target);
    let _ = callback.into_js_value();
    true
}

#[wasm_bindgen(start)]
pub fn mount() {
    portrait::mount();
    music::mount();
    date::mount();
    motion::mount();
    // Leave the native player and plain links available until the handlers exist.
    let _ = dom::by_id("audio-player").remove_attribute("controls");
    let _ = dom::by_id("passive-mode").set_attribute("media", "not all");
    navigation::install();
    dom::document()
        .document_element()
        .unwrap()
        .set_attribute("data-ready", "true")
        .unwrap();
}
