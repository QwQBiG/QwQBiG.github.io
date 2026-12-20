mod date;
use ui as dom;
mod motion;
mod music;
mod portrait;

#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn mount() {
    portrait::mount();
    music::mount();
    date::mount();
    motion::mount();
    dom::document()
        .document_element()
        .unwrap()
        .set_attribute("data-ready", "true")
        .unwrap();
}
