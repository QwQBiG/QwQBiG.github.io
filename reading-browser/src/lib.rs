mod controls;
mod diagram;
mod discussion;
mod fetch;
mod modules;
mod navigation;

use wasm_bindgen::prelude::*;

fn mount() {
    controls::mount();
    navigation::mount();
    diagram::mount();
    discussion::mount();
    modules::mount();
}

#[wasm_bindgen(start)]
pub fn start() {
    ui::tilt_cards();
    controls::install();
    diagram::install();
    discussion::install();
    modules::install();
    navigation::install();
    mount();
    if let Some(root) = ui::document().document_element() {
        let _ = root.set_attribute("data-reader-ready", "");
    }
}
