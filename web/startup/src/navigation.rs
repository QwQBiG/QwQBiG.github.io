//! Start the return on the first layout, independent of the player and portrait download.
mod dock;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use ui::{by_id, document, listen, query, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, HtmlAnchorElement, MouseEvent, PageTransitionEvent};

// Nested hover transitions can keep a link clickable after its card fades.
fn set_siblings_inert(inert: bool) {
    let cards = by_id("home-cards").children();
    for i in 0..cards.length() {
        if let Some(card) = cards.item(i)
            && card.id() != "navCard"
        {
            let _ = card.toggle_attribute_with_force("inert", inert);
        }
    }
}

fn reset_nav() {
    let nav = by_id("navCard");
    let _ = nav.set_attribute("data-measuring", "");
    let _ = nav.class_list().remove_1("nav-card-layout-change");
    let _ = nav.remove_attribute("data-docking");
    let _ = nav.remove_attribute("aria-busy");
    let _ = nav.remove_attribute("data-returning");
    set_siblings_inert(false);
    let _ = by_id("home-cards")
        .style()
        .remove_property("--home-nav-slot-height");
    let _ = nav.offset_width();
    let _ = nav.remove_attribute("data-measuring");
}

fn unfold() {
    let nav = by_id("navCard");
    // Restore the real grid before measuring. A cached visit may now have a
    // different viewport, scroll offset or font size.
    reset_nav();
    let duration = dock::start(true);
    let release = Closure::once_into_js(move || {
        if nav.has_attribute("data-returning") {
            reset_nav();
        }
    });
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(
        release.unchecked_ref(),
        duration + 40,
    );
}

fn returning() -> bool {
    let win = window();
    if win.location().hash().as_deref() == Ok("#home-return-motion") {
        if let Ok(history) = win.history()
            && let Ok(url) = win.location().href()
            && let Some(clean) = url.strip_suffix("#home-return-motion")
        {
            let _ = history.replace_state_with_url(
                &history.state().unwrap_or_default(),
                "",
                Some(clean),
            );
        }
        return true;
    }
    // A history traversal may rebuild the document instead of restoring
    // a cached one. Leave reloads and other fragments alone.
    win.location().hash().is_ok_and(|hash| hash.is_empty())
        && win.performance().is_some_and(|perf| {
            let entry = perf.get_entries_by_type("navigation").get(0);
            js_sys::Reflect::get(&entry, &"type".into()).is_ok_and(|kind| kind == "back_forward")
        })
}

pub fn install() {
    let reduced = query("(prefers-reduced-motion: reduce)");
    let _ = document().body().unwrap().set_attribute("data-entered", "");
    if returning() && !reduced.matches() {
        unfold();
    }
    let destination = Rc::new(RefCell::new(None::<String>));
    let visit = Rc::new(Cell::new(0_u32));
    let pending = destination.clone();
    let restored = visit.clone();
    listen(&window(), "pageshow", move |event| {
        // Initial pageshow can arrive after a reader has already clicked a link.
        if event
            .dyn_ref::<PageTransitionEvent>()
            .is_some_and(|e| e.persisted())
        {
            restored.set(restored.get().wrapping_add(1));
            pending.borrow_mut().take();
            if by_id("navCard").has_attribute("data-docking")
                && !query("(prefers-reduced-motion: reduce)").matches()
            {
                unfold();
            } else {
                reset_nav();
            }
        }
    });
    listen(&document(), "click", move |ev| {
        let Some(click) = ev.dyn_ref::<MouseEvent>() else {
            return;
        };
        if click.default_prevented()
            || click.button() != 0
            || click.alt_key()
            || click.ctrl_key()
            || click.shift_key()
            || click.meta_key()
            || reduced.matches()
        {
            return;
        }
        let Some(link) = click
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest("a[href]").ok().flatten())
            .and_then(|t| t.dyn_into::<HtmlAnchorElement>().ok())
        else {
            return;
        };
        let local = link.get_attribute("href").filter(|path| {
            path.starts_with("/timer/")
                || path.starts_with("/cs/")
                || path.starts_with("/poetry/")
                || path.starts_with("/tags/")
                || path.starts_with("/projects/")
                || matches!(
                    path.as_str(),
                    "/series/" | "/archives/" | "/search/" | "/gallery/" | "/about/"
                )
                || path.starts_with("/calendar/")
        });
        if !link.target().is_empty()
            || !(local.is_some() || link.href().starts_with("https://iqwqi.win/"))
        {
            return;
        }
        if let Some(path) = local {
            // Overlap the document request with the existing exit animation.
            // The same HTML serves every timer mode and calendar date. No prefetch on mere scroll.
            let doc = document();
            if doc.get_element_by_id("destination-prefetch").is_none()
                && let Ok(hint) = doc.create_element("link")
            {
                hint.set_id("destination-prefetch");
                let _ = hint.set_attribute("rel", "prefetch");
                let _ = hint.set_attribute("href", path.split('#').next().unwrap_or(&path));
                let _ = doc.body().unwrap().append_child(&hint);
            }
        }
        click.prevent_default();
        // Another selection during the network wait can use the settled bar.
        if by_id("navCard").has_attribute("aria-busy") && destination.borrow().is_none() {
            let _ = window().location().set_href(&link.href());
            return;
        }
        if destination.borrow_mut().replace(link.href()).is_some() {
            return;
        }
        // A visitor can navigate again before the reverse motion settles.
        let nav = by_id("navCard");
        if nav.has_attribute("data-returning") {
            reset_nav();
        }
        let delay = dock::start(false);
        set_siblings_inert(true);
        // A cached page may resume timers scheduled on a previous visit.
        let id = visit.get().wrapping_add(1);
        visit.set(id);
        let current = visit.clone();
        let pending = destination.clone();
        let go = Closure::once_into_js(move || {
            if current.get() == id
                && let Some(url) = pending.borrow_mut().take()
            {
                let _ = window().location().set_href(&url);
            }
        });
        let _ = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(go.unchecked_ref(), delay);
        let current = visit.clone();
        let restore = Closure::once_into_js(move || {
            if current.get() == id {
                reset_nav();
            }
        });
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(
            restore.unchecked_ref(),
            delay + 12_000,
        );
    });
}
