//! Tiny gallery-only entry bundled with the HTML. The wall can finish its CSS
//! entrance at saved positions even while the interaction module is in flight.
#![cfg_attr(target_arch = "wasm32", no_main)]

mod layout;

use wasm_bindgen::JsCast;

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn main() {
    let doc = ui::document();
    if let Some(root) = doc.document_element()
        && let Ok(cards) = doc.query_selector_all("[data-photo-id]")
    {
        layout::restore(root.unchecked_ref(), &cards);
    }
}
