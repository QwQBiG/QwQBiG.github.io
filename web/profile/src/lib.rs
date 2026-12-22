//! Preserve native links and disclosure controls. Only enhance the current page.
mod disc;
mod friends;

use wasm_bindgen::{JsCast, prelude::*};

#[wasm_bindgen(start)]
pub fn start() {
    ui::mount_inner_page();
    if let Ok(Some(page)) = ui::document().query_selector(".folio") {
        disc::install(page);
        if let Some(button) = ui::document().get_element_by_id("back-to-top") {
            ui::footer::sync();
            ui::listen(&ui::window(), "scroll", |_| ui::footer::sync());
            ui::listen(&button, "click", |event| {
                if let Some(click) = event.dyn_ref() {
                    ui::footer::activate(click);
                }
            });
        }
    } else {
        friends::install();
    }
}
