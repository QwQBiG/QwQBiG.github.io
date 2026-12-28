mod date;
mod motion;
mod music;
mod navigation;
mod portrait;

use js_sys::{Array, Promise};
use ui as dom;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

async fn wait(ms: i32) {
    let timer = Promise::new(&mut |resolve, _| {
        let _ = dom::window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = JsFuture::from(timer).await;
}

// A touch scroll also fires pointerenter. A tap will run the
// actual click handler, while a mouse hover or keyboard focus can start early.
fn preview_intent(event: &web_sys::Event) -> bool {
    if let Some(pointer) = event.dyn_ref::<web_sys::PointerEvent>() {
        return pointer.pointer_type() == "mouse";
    }
    event.type_() == "focus"
        && event.current_target().is_some_and(|target| {
            target
                .unchecked_ref::<Element>()
                .matches(":focus-visible")
                .unwrap_or(false)
        })
}

// Speed checks open a fresh home in a frame for each trial. Speculating
// there would warm later trials and compete with the measured destination.
fn can_warm_home() -> bool {
    dom::document().ready_state() == "complete"
        && dom::window().top().ok().flatten() == Some(dom::window())
        && !dom::by_id("navCard").has_attribute("aria-busy")
        && dom::can_prefetch(dom::Prefetch::Speculative)
}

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
    let portrait_preload = portrait::mount();
    let music_preload = music::mount();
    date::mount();
    motion::mount();
    // Leave the native player and plain links available until the handlers exist.
    let _ = dom::by_id("audio-player").remove_attribute("controls");
    let _ = dom::by_id("passive-mode").set_attribute("media", "not all");
    navigation::install(music_preload, portrait_preload);
    dom::document()
        .document_element()
        .unwrap()
        .set_attribute("data-ready", "true")
        .unwrap();
}
