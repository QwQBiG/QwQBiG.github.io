//! Warm the routes actually linked from this homepage. Let the browser decide
//! whether to honor each low priority hint. A click can always skip the queue.
use super::{Hint, Hints, plan, target};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};
use ui::{Prefetch, by_id, document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event};

const LIMIT: usize = 2;

fn destinations() -> VecDeque<Hint> {
    let mut hints = Hints::default();
    // The calendar header already points to the document for every date.
    if let Ok(links) =
        by_id("home-cards").query_selector_all("a[href]:not([download], [target], .calendar-day)")
    {
        for i in 0..links.length() {
            if let Some(link) = links.item(i)
                && let Some((url, section)) = target(link.unchecked_ref())
            {
                hints.destination(url, section, plan(section, true));
            }
        }
    }
    hints.0.into()
}

#[derive(Default)]
struct Queue {
    pending: RefCell<Option<VecDeque<Hint>>>,
    in_flight: Cell<usize>,
    enabled: Cell<bool>,
}

impl Queue {
    fn pump(&self, group: &Element) {
        if !self.enabled.get() || !ui::can_prefetch(Prefetch::Speculative) {
            return;
        }
        let mut pending = self.pending.borrow_mut();
        let hints = pending.get_or_insert_with(destinations);
        while self.in_flight.get() < LIMIT {
            let Some(hint) = hints.pop_front() else { break };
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
