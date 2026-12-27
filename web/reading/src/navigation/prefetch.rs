//! Keep just two completed bodies. Pending URLs and the speculative
//! request budget are shared by pointer, focus and visibility hints.
use super::{INTENT, anchor, history, link_path, navigating};
use crate::{
    fetch,
    payload::{self, Body},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};
use ui::{Prefetch, document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, IntersectionObserver, IntersectionObserverEntry, PointerEvent};

struct WarmPage {
    path: String,
    body: Body,
    bundled_link: Option<Element>,
    following: Option<Rc<Hint>>,
}

// When B is included with A, use the ordinary Next request budget for C.
// Only a click consuming B can transfer that hint to a new navigation.
struct Hint {
    path: String,
    intent: Cell<u32>,
}

// Back restores the original DOM. Its marker must not survive consumption,
// eviction or a cancelled navigation that cleared the warm bodies.
impl Drop for WarmPage {
    fn drop(&mut self) {
        if let Some(link) = &self.bundled_link {
            let _ = link.remove_attribute("data-bundled");
        }
    }
}

thread_local! {
    static WARM: RefCell<VecDeque<WarmPage>> = const { RefCell::new(VecDeque::new()) };
}

pub(super) fn take(path: &str) -> (Option<Body>, Option<String>) {
    let mut pages = WARM.take();
    let Some(index) = pages.iter().position(|page| page.path == path) else {
        return (None, None);
    };
    let page = pages.remove(index).unwrap();
    let following = page.following.as_ref().map(|hint| {
        hint.intent.set(INTENT.get());
        hint.path.clone()
    });
    // If C already finished, preserve its body. Otherwise the same in-flight
    // read will deliver it to B under the updated intent.
    pages.retain(|page| Some(&page.path) == following.as_ref());
    WARM.set(pages);
    (Some(page.body.clone()), following)
}

pub(super) fn clear() {
    WARM.take();
}

fn remember(
    path: String,
    body: Body,
    intent: u32,
    bundled_link: Option<Element>,
    following: Option<Rc<Hint>>,
) {
    if INTENT.get() == intent {
        WARM.with_borrow_mut(|pages| {
            pages.retain(|page| page.path != path);
            if let Some(link) = &bundled_link {
                let _ = link.set_attribute("data-bundled", "");
            }
            let page = WarmPage {
                path,
                body,
                bundled_link,
                following,
            };
            // Hovering a series link may replace the hint, never the included article.
            let pinned = pages.front().is_some_and(|p| p.bundled_link.is_some());
            pages.insert(usize::from(pinned), page);
            pages.truncate(2);
        });
    }
}

fn warm(event: Event) {
    // The outgoing DOM stays interactive until commit. Reserve bandwidth
    // for the selected destination and its validated successor.
    if navigating() || history::RESTORING.get() {
        return;
    }
    // Touch sends both over and down before a scroll can cancel the gesture.
    // A real tap still reaches focus or click, including on hybrid devices.
    if event
        .dyn_ref::<PointerEvent>()
        .is_some_and(|pointer| pointer.pointer_type() == "touch")
    {
        return;
    }
    if let Some(link) = anchor(&event)
        && link.id() != "reader-retry"
        && let Some(path) = link_path(link)
    {
        let kind = if event.type_() == "pointerover" {
            Prefetch::Speculative
        } else {
            Prefetch::Intent
        };
        let _ = prefetch(path, kind);
    }
}

fn is_warm(path: &str) -> bool {
    WARM.with_borrow(|pages| pages.iter().any(|page| page.path == path))
}

fn prefetch(path: String, kind: Prefetch) -> Option<Rc<Hint>> {
    if is_warm(&path) || !ui::can_prefetch(kind) {
        return None;
    }
    let (read, permit) = fetch::speculative(&path)?;
    let hint = Rc::new(Hint {
        path,
        intent: Cell::new(INTENT.get()),
    });
    let pending = hint.clone();
    spawn_local(async move {
        let _permit = permit;
        if let Ok(body) = read.body().await {
            remember(pending.path.clone(), body, pending.intent.get(), None, None);
            // A slow response can arrive after the destination has mounted.
            #[cfg(not(test))]
            if pending.intent.get() == INTENT.get() && pending.path.starts_with("/cs/posts/") {
                prepare_after_paint();
            }
        }
    });
    Some(hint)
}

fn bundled_body(script: &Element, path: &str) -> Option<Body> {
    if script.get_attribute("data-path")? != path {
        return None;
    }
    payload::bundled(script)
}

// A rapid Next caught up with its prefetch. Overlap the following
// small article with the remaining wait, never with a cold start.
pub(super) fn promote(link: &Element, path: &str) -> Rc<fetch::Read> {
    let read = fetch::foreground(path);
    if read.in_flight() {
        following_hint(link, path);
    }
    read
}

fn following_hint(link: &Element, next: &str) -> Option<Rc<Hint>> {
    let path = link.get_attribute("data-following")?;
    if !link.matches("[data-post-navigation] a[rel=next]").ok()? {
        return None;
    }
    let origin = window().location().origin().ok()?;
    let url = web_sys::Url::new_with_base(&path, &origin).ok()?;
    if !path.starts_with("/cs/posts/")
        || !super::reader_path(&path)
        || url.pathname() != path
        || path == next
        || history::is_current(&path)
    {
        return None;
    }
    prefetch(path, Prefetch::Speculative)
}

// The first idle slice often contains only the tail of the startup frame.
// Allow two more slices, never a timeout that could force a busy main thread.
#[cfg(not(test))]
fn prepare_when_idle(intent: u32, retries: u8) {
    let idle = Closure::once(move |deadline: web_sys::IdleDeadline| {
        if INTENT.get() != intent || navigating() || document().hidden() {
            return;
        }
        if deadline.time_remaining() < 12. {
            if retries > 0 {
                prepare_when_idle(intent, retries - 1);
            }
            return;
        }
        // Only the live Next link or the first Posts card can opt in. The
        // payload check also excludes oversized and media-bearing articles.
        let Ok(Some(next)) = document().query_selector(
            "[data-post-navigation] a[rel=next]:is([data-bundled],[data-following]), .post-index a.post-preview:first-child",
        ) else {
            return;
        };
        let Some(path) = next.get_attribute("href") else {
            return;
        };
        WARM.with_borrow_mut(|pages| {
            if let Some(page) = pages.iter_mut().find(|page| page.path == path) {
                payload::prepare_next(&mut page.body);
            }
        });
    });
    // Unsupported browsers keep the ordinary click-time parser.
    if window()
        .request_idle_callback(idle.as_ref().unchecked_ref())
        .is_ok()
    {
        let _ = idle.into_js_value();
    }
}

// Capture only the intent, so eviction can release the body at once.
#[cfg(not(test))]
fn prepare_after_paint() {
    if navigating() || WARM.with_borrow(|pages| pages.is_empty()) {
        return;
    }
    let intent = INTENT.get();
    let frame = Closure::once(move || prepare_when_idle(intent, 2));
    if window()
        .request_animation_frame(frame.as_ref().unchecked_ref())
        .is_ok()
    {
        let _ = frame.into_js_value();
    }
}

// Only the initial document may carry a successor. Check the canonical URL
// and revision on click, just as for an ordinary network navigation.
pub(super) fn next_article(main: &Element, bundle: Option<Element>) {
    if let Ok(Some(link)) = main.query_selector("[data-post-navigation] a[rel=next]")
        && let Some(path) = link_path(link.clone())
        && path.starts_with("/cs/posts/")
    {
        if let Some(script) = bundle
            && let Some(body) = bundled_body(&script, &path)
        {
            let following = following_hint(&link, &path);
            remember(path, body, INTENT.get(), Some(link), following);
        } else {
            let _ = prefetch(path, Prefetch::Speculative);
        }
    }
}

pub(super) fn install() {
    for event in ["pointerover", "pointerdown", "focusin"] {
        listen(&document(), event, warm);
    }
    let doc = document();
    let bundle = doc
        .query_selector("script#reader-next[type='application/json'][data-path]")
        .ok()
        .flatten();
    if let Some(script) = &bundle {
        script.remove();
    }
    if let Ok(Some(main)) = doc.query_selector("main[data-reader]") {
        next_article(&main, bundle);
    }
}

// A direct visit can miss the hint from Home. Start the first Posts card as
// soon as it is visible. Keep the dwell check for other suggestions.
fn suggest(link: Element) {
    SUGGESTIONS.with(|slot| {
        if let Some(observer) = slot {
            observer.unobserve(&link);
        }
    });
    if let Some(path) = link_path(link) {
        let _ = prefetch(path, Prefetch::Speculative);
    }
}

thread_local! {
    static SUGGESTIONS: Option<IntersectionObserver> = {
        let callback = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
            for item in entries.iter() {
                let entry: IntersectionObserverEntry = item.unchecked_into();
                let link = entry.target();
                if navigating() || !entry.is_intersecting() || !link.is_connected() {
                    continue;
                }
                if link.matches(".post-index a.post-preview:first-child").unwrap_or(false) {
                    suggest(link);
                    continue;
                }
                let intent = INTENT.get();
                let dwell = Closure::once_into_js(move || {
                    if INTENT.get() != intent || navigating() || !link.is_connected() || document().hidden() {
                        return;
                    }
                    let Some(root) = document().document_element() else {
                        return;
                    };
                    let rect = link.get_bounding_client_rect();
                    if rect.bottom() <= 0. || rect.top() >= f64::from(root.client_height()) {
                        return;
                    }
                    suggest(link);
                });
                let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(dwell.unchecked_ref(), 300);
            }
        }).into_js_value();
        IntersectionObserver::new(callback.unchecked_ref()).ok()
    };
}

// Keep this seed in main so both a direct visit and a reader swap receive
// it. Consume it once, before the visibility observer can start a fetch.
fn first_post() {
    let doc = document();
    let Ok(Some(script)) = doc.query_selector(
        "main[data-reader] > script#reader-first[type='application/json'][data-path]",
    ) else {
        return;
    };
    script.remove();
    if let Ok(Some(link)) = doc.query_selector(".post-index a.post-preview:first-child")
        && let Some(path) = link_path(link.clone())
        && path.starts_with("/cs/posts/")
        && let Some(body) = bundled_body(&script, &path)
    {
        remember(path, body, INTENT.get(), Some(link), None);
    }
}

pub fn mount() {
    first_post();
    // Covers the initial bundle and responses completed before the swap.
    #[cfg(not(test))]
    prepare_after_paint();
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

    #[test]
    fn only_idle_fragment_jumps_keep_the_current_reads() {
        use crate::navigation::{begin, history_changed};

        for (same_visit, busy) in [(true, false), (false, false), (true, true)] {
            if busy {
                begin("b").unwrap();
            }
            let intent = INTENT.get();
            remember("b".into(), Rc::new("body".into()), intent, None, None);
            let (pending, _permit) = fetch::speculative("c").unwrap();
            history_changed(same_visit);

            let keep = same_visit && !busy;
            assert_eq!(is_warm("b"), keep);
            assert_eq!(INTENT.get() == intent, keep);
            assert_eq!(Rc::ptr_eq(&pending, &fetch::foreground("c")), keep);
            assert!(!navigating());
            fetch::cancel_other_pages("", None);
            clear();
        }
    }

    #[test]
    fn following_read_survives_only_its_bundled_parent_click() {
        for completed in [false, true] {
            let hint = Rc::new(Hint {
                path: "c".into(),
                intent: Cell::new(INTENT.get()),
            });
            let body = Rc::new("c body".to_owned());
            remember(
                "b".into(),
                Rc::new("b body".into()),
                INTENT.get(),
                None,
                Some(hint.clone()),
            );
            let finish = || {
                remember(
                    hint.path.clone(),
                    body.clone(),
                    hint.intent.get(),
                    None,
                    None,
                );
            };
            if completed {
                finish();
            }
            super::super::advance();
            let (b, next) = take("b");
            assert_eq!(b.as_deref().unwrap(), "b body");
            assert_eq!(next.as_deref(), Some("c"));
            if !completed {
                finish();
            }
            super::super::advance();
            let (c, next) = take("c");
            assert!(Rc::ptr_eq(&c.unwrap(), &body));
            assert!(next.is_none());
            finish();
            assert!(!is_warm("c"));
        }
    }

    #[test]
    fn another_destination_invalidates_pending_and_completed_hints() {
        let hint = Rc::new(Hint {
            path: "c".into(),
            intent: Cell::new(INTENT.get()),
        });
        let body = Rc::new("body".to_owned());
        remember(
            "b".into(),
            body.clone(),
            INTENT.get(),
            None,
            Some(hint.clone()),
        );
        remember("c".into(), body.clone(), INTENT.get(), None, None);
        super::super::advance();
        assert_eq!(take("elsewhere"), (None, None));
        remember(hint.path.clone(), body, hint.intent.get(), None, None);
        assert!(!is_warm("c"));
    }

    #[test]
    fn repeated_hints_leave_the_seeded_body_for_one_click() {
        let path = "/cs/posts/example/";
        let next = Rc::new("next".to_owned());
        remember(path.into(), next.clone(), INTENT.get(), None, None);
        assert!(prefetch(path.into(), Prefetch::Speculative).is_none());
        assert!(prefetch(path.into(), Prefetch::Intent).is_none());
        assert!(Rc::ptr_eq(&take(path).0.unwrap(), &next));
        assert!(!is_warm(path));
        remember(path.into(), next.clone(), INTENT.get(), None, None);
        clear();
        assert_eq!(Rc::strong_count(&next), 1);
    }

    #[test]
    fn only_the_two_latest_bodies_for_the_current_intent_survive() {
        let intent = INTENT.get();
        let a = Rc::new("a".to_owned());
        let b = Rc::new("b".to_owned());
        remember("a".into(), a.clone(), intent, None, None);
        remember("b".into(), b.clone(), intent, None, None);
        remember("c".into(), Rc::new("c".into()), intent, None, None);
        remember(
            "b".into(),
            Rc::new("stale".into()),
            intent.wrapping_sub(1),
            None,
            None,
        );
        assert_eq!(Rc::strong_count(&a), 1);
        assert!(Rc::ptr_eq(&take("b").0.unwrap(), &b));
        assert!(take("c").0.is_none());
    }
}
