mod controls;
mod diagram;
mod discussion;
mod fetch;
mod missing;
mod modules;
mod navigation;
mod payload;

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
    let body = ui::document().body();
    if let Some(target) = body
        .as_ref()
        .and_then(|b| b.get_attribute("data-sales-target"))
    {
        missing::sales_bookmark(&target);
        return;
    }
    ui::mount_inner_page();
    controls::install();
    if let Some(keys) = body.and_then(|body| body.get_attribute("data-tag-keys")) {
        missing::recover(&keys);
        controls::mount();
        return;
    }
    diagram::install();
    discussion::install();
    modules::install();
    navigation::install();
    mount();
    if let Some(root) = ui::document().document_element() {
        let _ = root.set_attribute("data-reader-ready", "");
    }
}
