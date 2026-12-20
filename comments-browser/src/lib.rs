//! Optional article discussion. If either asset fails, the static article
//! keeps its link to the same thread on the production site.
mod api;
mod composer;
mod discussion;
mod reactions;
mod session;

use ui::{document, listen};
use wasm_bindgen::prelude::*;
use web_sys::{CssStyleSheet, HtmlLinkElement};

#[wasm_bindgen(start)]
pub fn start() {
    let Some(style) = document().get_element_by_id("comments-styles") else {
        return;
    };
    // Chromium may expose an empty, inaccessible sheet even on a network
    // error. Leave the static fallback in place until real rules are usable.
    let style: HtmlLinkElement = style.unchecked_into();
    if style.sheet().is_some() {
        activate(&style);
    } else {
        let link = style.clone();
        listen(&style, "load", move |_| activate(&link));
    }
}

fn activate(link: &HtmlLinkElement) {
    let Some(sheet) = link
        .sheet()
        .and_then(|s| s.dyn_into::<CssStyleSheet>().ok())
    else {
        return;
    };
    if !sheet.css_rules().is_ok_and(|rules| rules.length() > 0) {
        return;
    }
    if link.has_attribute("data-ready") {
        return;
    }
    let _ = link.set_attribute("data-ready", "");
    // Images can fail independently of Waline (for example on a filtered
    // mobile network). Keep text and account controls usable without them.
    let on_error = Closure::<dyn Fn(web_sys::Event)>::new(|event: web_sys::Event| {
        let Some(img) = event
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlImageElement>().ok())
        else {
            return;
        };
        if !matches!(img.closest("#waline"), Ok(Some(_))) {
            return;
        }
        if img.class_list().contains("wl-avatar") {
            img.set_hidden(true);
        }
        if matches!(img.id().as_str(), "comment-photo" | "comment-full-photo") {
            ui::by_id("comment-view").set_hidden(true);
        }
    })
    .into_js_value();
    let _ = document().add_event_listener_with_callback_and_bool(
        "error",
        on_error.unchecked_ref(),
        true,
    );
    session::install();
    composer::install();
    discussion::install();
    reactions::install();
    listen(&document(), "reader:mount", |_| mount());
    mount();
}

fn mount() {
    composer::mount();
    discussion::mount();
    if let Ok(Some(link)) = document().query_selector("#waline [data-discussion-fallback]") {
        let _ = link.set_attribute("hidden", "");
    }
}

fn session_changed() {
    mount();
}

fn refresh() {
    discussion::refresh();
}
