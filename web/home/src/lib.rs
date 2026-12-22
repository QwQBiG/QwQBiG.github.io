mod date;
use ui as dom;
mod motion;
mod music;
mod navigation;
mod portrait;

#[wasm_bindgen::prelude::wasm_bindgen(start)]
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
