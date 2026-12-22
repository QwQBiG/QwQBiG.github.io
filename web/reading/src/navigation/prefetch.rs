//! Keep just two completed bodies. Pending URLs and the speculative
//! request budget are shared by pointer, focus and visibility hints.
use super::{INTENT, destination, history, link_path};
use crate::fetch::{self, Body};
use std::{cell::RefCell, collections::VecDeque};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, IntersectionObserver, IntersectionObserverEntry};

thread_local! {
    static WARM: RefCell<VecDeque<(String, Body)>> = const { RefCell::new(VecDeque::new()) };
}

pub(super) fn take(path: &str) -> Option<Body> {
    WARM.take()
        .into_iter()
        .find_map(|(key, body)| (key == path).then_some(body))
}

pub(super) fn clear() {
    WARM.take();
}

fn remember(path: String, body: Body, intent: u32) {
    if INTENT.get() == intent {
        WARM.with_borrow_mut(|pages| {
            pages.retain(|(key, _)| key != &path);
            pages.push_front((path, body));
            pages.truncate(2);
        });
    }
}

fn warm(event: Event) {
    if history::RESTORING.get() {
        return;
    }
    if let Some(path) = destination(&event) {
        prefetch(path);
    }
}

fn prefetch(path: String) {
    if !ui::can_prefetch() || WARM.with_borrow(|p| p.iter().any(|(cached, _)| cached == &path)) {
        return;
    }
    let Some((read, permit)) = fetch::speculative(&path) else {
        return;
    };
    let intent = INTENT.get();
    spawn_local(async move {
        let _permit = permit;
        if let Some(body) = read.body().await {
            remember(path, body, intent);
        }
    });
}

// Only the reader's own Next link gets a head start. Never parse a speculative
// response here: one visit should warm one article, not the rest of a series.
pub(super) fn next_article(main: &Element) {
    if let Ok(Some(link)) = main.query_selector("[data-post-navigation] a[rel=next]")
        && let Some(path) = link_path(link)
        && path.starts_with("/cs/posts/")
    {
        prefetch(path);
    }
}

pub(super) fn install() {
    for event in ["pointerover", "pointerdown", "focusin"] {
        listen(&document(), event, warm);
    }
    if let Ok(Some(main)) = document().query_selector("main[data-reader]") {
        next_article(&main);
    }
}

// A grid can expose many cards at once. Only the first two suggestions
// prefetch on visibility; every other card waits for explicit intent.
thread_local! {
    static SUGGESTIONS: Option<IntersectionObserver> = {
        let callback = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
            for item in entries.iter() {
                let entry: IntersectionObserverEntry = item.unchecked_into();
                let link = entry.target();
                if !entry.is_intersecting() || !link.is_connected() {
                    continue;
                }
                let intent = INTENT.get();
                let dwell = Closure::once_into_js(move || {
                    if INTENT.get() != intent || !link.is_connected() || document().hidden() {
                        return;
                    }
                    let Some(root) = document().document_element() else {
                        return;
                    };
                    let rect = link.get_bounding_client_rect();
                    if rect.bottom() <= 0. || rect.top() >= f64::from(root.client_height()) {
                        return;
                    }
                    SUGGESTIONS.with(|slot| {
                        if let Some(observer) = slot {
                            observer.unobserve(&link);
                        }
                    });
                    if let Some(path) = link_path(link) {
                        prefetch(path);
                    }
                });
                let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(dwell.unchecked_ref(), 300);
            }
        }).into_js_value();
        IntersectionObserver::new(callback.unchecked_ref()).ok()
    };
}

pub fn mount() {
    SUGGESTIONS.with(|slot| {
        if let Some(observer) = slot {
            observer.disconnect();
            if let Ok(links) = document().query_selector_all(
                "#poem-list a.poem, .post-preview, .series-overview, .archive-item, [data-post-navigation] a[rel=next]",
            ) {
                for i in 0..links.length().min(2) {
                    if let Some(link) = links.item(i) {
                        observer.observe(link.unchecked_ref());
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn only_the_two_latest_bodies_for_the_current_intent_survive() {
        let intent = INTENT.get();
        let a = Rc::new("a".to_owned());
        let b = Rc::new("b".to_owned());
        remember("a".into(), a.clone(), intent);
        remember("b".into(), b.clone(), intent);
        remember("c".into(), Rc::new("c".into()), intent);
        remember("b".into(), Rc::new("stale".into()), intent.wrapping_sub(1));
        assert_eq!(Rc::strong_count(&a), 1);
        assert!(Rc::ptr_eq(&take("b").unwrap(), &b));
        assert!(take("c").is_none());
    }
}
