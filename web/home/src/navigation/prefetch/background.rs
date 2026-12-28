//! Warm the routes actually linked from this homepage. Let the browser decide
//! whether to honor each low priority hint. A click can always skip the queue.
use super::{Hint, Hints, Plan, home_transfer_ms, plan, reader_plan, target};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    vec::IntoIter,
};
use ui::{Prefetch, by_id, document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlAnchorElement, PointerEvent};

const LIMIT: usize = 2;

fn order(section: &str, reader: Plan) -> Plan {
    if section == "reading" {
        reader
    } else {
        plan(section, true)
    }
}

fn destinations(reader: Plan) -> IntoIter<Hint> {
    let mut hints = Hints::default();
    // Keep Posts and the shared reader first, then the latest work, even
    // though its card follows all the individual tags in the home grid.
    let cards = by_id("home-cards");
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
                hints.destination(url, section, order(section, reader));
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
    reader: OnceCell<Plan>,
    pending: RefCell<Option<IntoIter<Hint>>>,
    in_flight: Cell<usize>,
    enabled: Cell<bool>,
    ready: Cell<bool>,
}

impl Queue {
    // Sample after load. Hover and focus only change the destination, not
    // the measured order of the shared resources.
    fn reader(&self) -> Plan {
        *self
            .reader
            .get_or_init(|| reader_plan(home_transfer_ms(), true))
    }

    fn prioritize(&self, event: Event) {
        if !self.enabled.get()
            || event
                .dyn_ref::<PointerEvent>()
                .is_some_and(|p| p.pointer_type() == "touch")
        {
            return;
        }
        if let Some(el) = event
            .target()
            .and_then(|node| node.dyn_into::<Element>().ok())
            && let Ok(Some(link)) = el.closest("a[href]:not([target], [download])")
            && let Some((url, section)) = link.dyn_ref().and_then(target)
        {
            // While the player buffers, focus and hover only reorder pending work.
            let mut pending = self.pending.borrow_mut();
            let hints = pending
                .get_or_insert_with(|| destinations(self.reader()))
                .as_mut_slice();
            if hints.is_empty() {
                return;
            }
            let mut chosen = Hints::default();
            chosen.destination(url, section, order(section, self.reader()));
            promote(hints, chosen);
        }
    }

    fn issue(&self, group: &Element, hint: &Hint) {
        let Some(link) = hint.link() else { return };
        let _ = link.set_attribute("fetchpriority", "low");
        if group.append_child(&link).is_ok() {
            self.in_flight.set(self.in_flight.get() + 1);
        }
    }

    fn pump(&self, group: &Element) {
        if !self.enabled.get() || !self.ready.get() || !ui::can_prefetch(Prefetch::Speculative) {
            return;
        }
        let mut pending = self.pending.borrow_mut();
        let hints = pending.get_or_insert_with(|| destinations(self.reader()));
        while self.in_flight.get() < LIMIT {
            let Some(hint) = hints.next() else { break };
            self.issue(group, &hint);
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

// Delays are relative to the previous stage. Let audio and CSS start
// together, then stagger the unseen portrait and speculative links.
// Never depend on a media event: the browser can ignore preload.
fn warmup_delays(reader: Plan, first: bool) -> (i32, i32) {
    if first && reader == Plan::SmallFirst {
        (350, 350)
    } else {
        (0, 250)
    }
}

pub(in crate::navigation) fn install(
    music: impl Fn(bool) + 'static,
    portrait: Option<Rc<crate::portrait::Portrait>>,
) -> impl Fn() {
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
        queue.ready.set(false);
        music(enabled);
        if !enabled {
            return;
        }
        let (portrait_ms, links_ms) =
            warmup_delays(queue.reader(), queue.pending.borrow().is_none());
        if portrait_ms > 0 {
            let mut style = Hints::default();
            style.package("reading", Plan::DocumentAndStyle);
            if let Some(hint) = style.0.first() {
                queue.issue(&group, hint);
            }
        }
        let portrait = portrait.clone();
        let queue = queue.clone();
        let group = group.clone();
        spawn_local(async move {
            if portrait_ms > 0 {
                crate::wait(portrait_ms).await;
            }
            if queue.enabled.get()
                && let Some(portrait) = &portrait
            {
                portrait.warm_next();
            }
            crate::wait(links_ms).await;
            // Yield only speculative links to a confirmed tap. Resume on decode
            // or after half a second even if the image server stalls.
            for _ in 0..4 {
                if !queue.enabled.get() || !portrait.as_ref().is_some_and(|p| p.waiting()) {
                    break;
                }
                crate::wait(125).await;
            }
            if queue.enabled.get() && !queue.ready.replace(true) {
                queue.pump(&group);
            }
        });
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
    fn only_a_cold_slow_transfer_defers_the_unseen_expression() {
        assert_eq!(warmup_delays(Plan::SmallFirst, true), (350, 350));
        for plan in [Plan::SmallFirst, Plan::WasmFirst, Plan::StyleFirst] {
            assert_eq!(warmup_delays(plan, false), (0, 250));
        }
        assert_eq!(warmup_delays(Plan::WasmFirst, true), (0, 250));
        assert_eq!(warmup_delays(Plan::StyleFirst, true), (0, 250));
    }

    #[test]
    fn focus_keeps_the_shared_reader_order_for_every_list() {
        for (transfer, second) in [
            (200., "reading.css"),
            (700., "reading_bg.wasm"),
            (1400., "reading.css"),
        ] {
            let reader = reader_plan(Some(transfer), true);
            let mut links = Hints::default();
            links.add("/cs/".into(), false);
            links.assets("/r", "reading", reader);
            links.add("/tags/".into(), false);
            let mut chosen = Hints::default();
            chosen.add("/tags/".into(), false);
            chosen.assets("/r", "reading", order("reading", reader));
            promote(&mut links.0, chosen);
            assert_eq!(links.0[0].url, "/tags/");
            assert_eq!(links.0[1].url, format!("/r/{second}"));
            assert_eq!(order("gallery", reader), Plan::StyleFirst);
        }
    }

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
