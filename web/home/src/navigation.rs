//! Start the return on the first layout, independent of the player and portrait download.
mod dock;
mod prefetch;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use ui::{Prefetch, by_id, document, listen, query, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, HtmlAnchorElement, MouseEvent, PageTransitionEvent, PointerEvent};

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
    prefetch::clear();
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

fn plain_link(event: &MouseEvent) -> Option<HtmlAnchorElement> {
    if event.default_prevented()
        || event.button() != 0
        || event.alt_key()
        || event.ctrl_key()
        || event.shift_key()
        || event.meta_key()
    {
        return None;
    }
    let link = event
        .target()?
        .dyn_into::<Element>()
        .ok()?
        .closest("a[href]")
        .ok()??
        .dyn_into::<HtmlAnchorElement>()
        .ok()?;
    (link.target().is_empty() && !link.has_attribute("download")).then_some(link)
}

fn can_warm(primary: bool, pointer: &str) -> bool {
    primary && matches!(pointer, "mouse" | "pen")
}

pub fn install(
    music_preload: impl Fn(bool) + 'static,
    portrait_preload: Option<impl Fn() + Clone + 'static>,
) {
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
    // Restore the dock before checking whether a cached visit can resume.
    let on_depart = prefetch::install(music_preload, portrait_preload);
    // Touch scrolling also fires pointerdown. Only a click commits the
    // selection, pauses the background queue and starts the dock motion.
    let motion = reduced.clone();
    listen(&document(), "pointerdown", move |ev| {
        if let Some(press) = ev.dyn_ref::<PointerEvent>()
            && can_warm(press.is_primary(), &press.pointer_type())
            && let Some(link) = plain_link(press)
            && !motion.matches()
            && !by_id("navCard").has_attribute("data-docking")
            && let Some(target) = prefetch::target(&link)
        {
            prefetch::prepare(target, Prefetch::Speculative);
        }
    });
    listen(&document(), "pointercancel", |_| prefetch::cancel_press());
    listen(&document(), "click", move |ev| {
        let Some(click) = ev.dyn_ref::<MouseEvent>() else {
            return;
        };
        let Some(link) = plain_link(click) else {
            return;
        };
        let target = prefetch::target(&link);
        if target.is_none() && !link.href().starts_with("https://iqwqi.win/") {
            return;
        }
        on_depart();
        if reduced.matches() {
            return;
        }
        click.prevent_default();
        // Another selection during the network wait can use the settled bar.
        if by_id("navCard").has_attribute("aria-busy") && destination.borrow().is_none() {
            prefetch::clear();
            let _ = window().location().set_href(&link.href());
            return;
        }
        // A visitor can navigate again before the reverse motion settles.
        let nav = by_id("navCard");
        if nav.has_attribute("data-returning") {
            reset_nav();
        }
        if let Some(target) = target {
            prefetch::prepare(target, Prefetch::Intent);
        } else {
            prefetch::clear();
        }
        if destination.borrow_mut().replace(link.href()).is_some() {
            return;
        }
        // The dock settles at 89% and the last staggered icon at 91%.
        // Start the navigation in the still tail, leaving at least one
        // 60 Hz frame after the hop even on the shorter touch timeline.
        let delay = dock::start(false) - 24;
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

#[cfg(test)]
mod tests {
    use super::can_warm;

    #[test]
    fn touch_scrolling_and_secondary_pointers_wait_for_click() {
        for kind in ["mouse", "pen"] {
            assert!(can_warm(true, kind));
            assert!(!can_warm(false, kind));
        }
        for kind in ["touch", ""] {
            assert!(!can_warm(true, kind));
        }
    }
}
