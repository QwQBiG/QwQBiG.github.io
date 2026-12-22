//! Enhance the pre-rendered wall in place. Each image belongs to this document.
mod animation;
mod drag;
mod images;
mod layout;
mod preview;

use std::cell::OnceCell;
use ui::document;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlElement, HtmlImageElement};

struct Photo {
    card: HtmlElement,
    holder: HtmlElement,
    picture: HtmlElement,
    thumb: HtmlImageElement,
    full: HtmlImageElement,
    thumbnail: images::Slot,
    preview: images::Slot,
}

impl Photo {
    fn read(card: HtmlElement) -> Option<Self> {
        let find = |selector: &str| card.query_selector(selector).ok().flatten();
        Some(Self {
            holder: find(".gallery-image")?.dyn_into().ok()?,
            picture: find("picture")?.dyn_into().ok()?,
            thumb: find("picture img")?.dyn_into().ok()?,
            full: find("[data-gallery-full]")?.dyn_into().ok()?,
            thumbnail: images::Slot::default(),
            preview: images::Slot::default(),
            card,
        })
    }
}

// This is a dedicated page, with a fixed set of anchors. No nodes are created
// per interaction. The same full image can move between the wall and dialog.
thread_local! {
    static PHOTOS: OnceCell<&'static [Photo]> = const { OnceCell::new() };
}
fn photos() -> &'static [Photo] {
    PHOTOS.with(|wall| *wall.get().expect("wall installed"))
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let doc = document();
    let wall = doc
        .query_selector("[data-photo-wall]")?
        .unwrap()
        .dyn_into::<HtmlElement>()?;
    let cards = wall.query_selector_all("[data-photo-id]")?;
    let items: Vec<_> = (0..cards.length())
        .filter_map(|i| Photo::read(cards.item(i)?.dyn_into().ok()?))
        .collect();
    if items.is_empty() || items.len() != cards.length() as usize {
        return Ok(());
    }
    PHOTOS.with(|c| {
        c.get_or_init(|| Box::leak(items.into_boxed_slice()));
    });
    let root = doc.document_element().unwrap().dyn_into::<HtmlElement>()?;
    layout::restore(&root, &cards);
    ui::mount_inner_page();
    preview::install();
    images::install(root);
    drag::install(wall);
    Ok(())
}
