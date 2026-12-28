//! Warm the routes actually linked from this homepage. Let the browser decide
//! whether to honor each low priority hint. A click can always skip the queue.
use super::{Hint, Hints, home_transfer_ms, plan, reader_plan, target};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    vec::IntoIter,
};
use ui::{Prefetch, by_id, document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlAnchorElement, PointerEvent};

const LIMIT: usize = 2;

fn destinations() -> IntoIter<Hint> {
    let mut hints = Hints::default();
    // Keep Posts and the shared reader first, then the latest work, even
    // though its card follows all the individual tags in the home grid.
    let cards = by_id("home-cards");
    let posts = reader_plan(home_transfer_ms(), true);
    for selector in [
        "a[href='/cs/']",
        "a[data-latest-posts]",
        "a[href]:not(.calendar-day, [href='/cs/'], [data-latest-posts])",
    ] {
        let Ok(links) = cards.query_selector_all(selector) else {
            continue;
        };
        for i in 0..links.length() {
            if let Some(link) = links.item(i)
                && let Some(link) = link.dyn_ref::<HtmlAnchorElement>()
                && link.target().is_empty()
                && !link.has_attribute("download")
                && let Some((url, section)) = target(link)
            {
                let order = if url == "/cs/" {
                    posts
                } else {
                    plan(section, true)
                };
                hints.destination(url, section, order);
            }
        }
    }
    hints.0.into_iter()
}

// Change the order only. Already issued hints have left this queue, and
// even a long hover must not start work outside its two slots.
fn promote(pending: &mut [Hint], chosen: Hints) {
    for wanted in chosen.0.iter().rev() {
        if let Some(i) = pending.iter().position(|hint| hint.url == wanted.url) {
            pending[..=i].rotate_right(1);
        }
    }
}

#[derive(Default)]
struct Queue {
    pending: RefCell<Option<IntoIter<Hint>>>,
    in_flight: Cell<usize>,
    enabled: Cell<bool>,
}

impl Queue {
    fn prioritize(&self, event: Event) {
        if !self.enabled.get()
            || event
                .dyn_ref::<PointerEvent>()
                .is_some_and(|p| p.pointer_type() == "touch")
        {
            return;
        }
        // A focus or hover during the player's head start can order the
        // queue, but only the scheduled pump may start its first requests.
        let mut pending = self.pending.borrow_mut();
        let hints = pending.get_or_insert_with(destinations).as_mut_slice();
        if hints.is_empty() {
            return;
        }
        if let Some(el) = event
            .target()
            .and_then(|node| node.dyn_into::<Element>().ok())
            && let Ok(Some(link)) = el.closest("a[href]:not([target], [download])")
            && let Some((url, section)) = link.dyn_ref().and_then(target)
        {
            let mut chosen = Hints::default();
            chosen.destination(url, section, plan(section, true));
            promote(hints, chosen);
        }
    }

    fn pump(&self, group: &Element) {
        if !self.enabled.get() || !ui::can_prefetch(Prefetch::Speculative) {
            return;
        }
        let mut pending = self.pending.borrow_mut();
        let hints = pending.get_or_insert_with(destinations);
        while self.in_flight.get() < LIMIT {
            let Some(hint) = hints.next() else { break };
            let Some(link) = hint.link() else { continue };
            let _ = link.set_attribute("fetchpriority", "low");
            if group.append_child(&link).is_ok() {
                self.in_flight.set(self.in_flight.get() + 1);
            }
        }
    }

    fn observe(self: &Rc<Self>, group: &Element) {
        // Resource events do not bubble. One page-scoped capture listener
        // handles every hint and releases its slot on success or failure.
        let queue = self.clone();
        let parent = group.clone();
        let done = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            if event.type_() == "error"
                && let Some(link) = event.target().and_then(|el| el.dyn_into::<Element>().ok())
            {
                link.remove();
            }
            queue.in_flight.set(queue.in_flight.get().saturating_sub(1));
            queue.pump(&parent);
        });
        for name in ["load", "error"] {
            let _ = group.add_event_listener_with_callback_and_bool(
                name,
                done.as_ref().unchecked_ref(),
                true,
            );
        }
        done.forget();
    }
}

pub(in crate::navigation) fn install(music: impl Fn(bool) + 'static) -> impl Fn() {
    let queue = Rc::new(Queue::default());
    let group = document().create_element("div").unwrap();
    let _ = group.set_attribute("hidden", "");
    queue.observe(&group);
    for event in ["pointerover", "focusin"] {
        let queue = queue.clone();
        listen(&by_id("home-cards"), event, move |event| {
            queue.prioritize(event)
        });
    }
    let _ = document().body().unwrap().append_child(&group);
    let update = Rc::new(move |visible: bool| {
        let enabled = visible && crate::can_warm_home();
        if queue.enabled.replace(enabled) == enabled {
            return;
        }
        music(enabled);
        if enabled {
            let queue = queue.clone();
            let group = group.clone();
            spawn_local(async move {
                // Give the native player the first network turn.
                crate::wait(250).await;
                queue.pump(&group);
            });
        }
    });
    for event in ["load", "pageshow", "pagehide"] {
        let refresh = update.clone();
        listen(&window(), event, move |_| refresh(event != "pagehide"));
    }
    let refresh = update.clone();
    listen(&document(), "visibilitychange", move |_| refresh(true));
    update(true);
    move || update(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_moves_only_pending_resources_and_keeps_document_first() {
        let mut hints = Hints::default();
        for url in ["/series/", "/tags/", "/search/", "/search.js"] {
            hints.add(url.into(), url.ends_with(".js"));
        }
        let mut pending = hints.0;
        for _ in 0..2 {
            let mut selected = Hints::default();
            for url in ["/search/", "/already-in-flight.css", "/search.js"] {
                selected.add(url.into(), false);
            }
            promote(&mut pending, selected);
        }
        assert_eq!(
            pending.iter().map(|h| h.url.as_str()).collect::<Vec<_>>(),
            ["/search/", "/search.js", "/series/", "/tags/"]
        );
        assert!(pending[1].cors);
    }
}
