//! Load the optional discussion on approach, or immediately for a permalink.
//! Record the intent before downloading the module so input can cancel a late jump.
use js_sys::Array;
use std::cell::{Cell, OnceCell, RefCell};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    Element, Event, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
};

thread_local! {
    static VIEW: OnceCell<IntersectionObserver> = const { OnceCell::new() };
    static PENDING: Cell<Option<Element>> = const { Cell::new(None) };
    static HASH: RefCell<String> = const { RefCell::new(String::new()) };
}

fn cancel() {
    if let Some(panel) = PENDING.take() {
        let _ = panel.remove_attribute("data-comment-target");
    }
}

fn comment_number(hash: &str) -> Option<u32> {
    let id = hash.strip_prefix('#')?;
    if id.starts_with('0') || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    id.parse().ok()
}

fn request_fragment(panel: &Element, hash: &str) -> bool {
    if hash != "#waline" {
        let Some(id) = comment_number(hash) else {
            return false;
        };
        let id = id.to_string();
        // Numeric headings still belong to the article.
        if document()
            .get_element_by_id(&id)
            .is_some_and(|el| !panel.contains(Some(&el)))
        {
            return false;
        }
        let _ = panel.set_attribute("data-comment-target", &id);
        PENDING.set(Some(panel.clone()));
    }
    let _ = crate::modules::request("comments");
    true
}

fn follow(hash: &str) {
    cancel();
    if let Ok(Some(panel)) = document().query_selector("#waline [data-discussion]")
        && request_fragment(&panel, hash)
        && let Ok(event) = Event::new("reader:comment")
    {
        let _ = document().dispatch_event(&event);
    }
}

// An explicit retry or a second click on the same reference does not
// produce a hashchange. Re-arm only that intent, after input cancelled it.
fn repeat_fragment(event: Event) {
    let Some(mouse) = event.dyn_ref::<web_sys::MouseEvent>() else {
        return;
    };
    if mouse.default_prevented()
        || mouse.button() != 0
        || mouse.ctrl_key()
        || mouse.meta_key()
        || mouse.alt_key()
        || mouse.shift_key()
    {
        return;
    }
    let Some(target) = event.target().and_then(|v| v.dyn_into::<Element>().ok()) else {
        return;
    };
    // A second navigation to the same fragment cannot retry a failed
    // module. Reload the document and keep the reader's comment permalink.
    if target.has_attribute("data-discussion-fallback") && window().location().reload().is_ok() {
        event.prevent_default();
        return;
    }
    let Ok(Some(action)) =
        target.closest("#waline :is(a.comment-reply-reference, [data-retry-fragment])")
    else {
        return;
    };
    let hash = window().location().hash().unwrap_or_default();
    if action.get_attribute("href").as_deref() == Some(&hash) {
        follow(&hash);
    } else if action.get_attribute("data-retry-fragment").as_deref() == Some(&hash)
        && let Ok(Some(panel)) = action.closest("[data-discussion]")
    {
        // The comment module owns the retry's page and sort order.
        request_fragment(&panel, &hash);
    }
}

pub fn install() {
    for input in ["pointerdown", "wheel", "keydown", "touchstart"] {
        listen(&window(), input, |_| cancel());
    }
    listen(&window(), "hashchange", |_| {
        let hash = window().location().hash().unwrap_or_default();
        // Back can fire hashchange after the reader has already restored a visit.
        if HASH.replace(hash.clone()) == hash {
            return;
        }
        follow(&hash);
    });
    listen(&document(), "click", repeat_fragment);
    let callback = Closure::wrap(Box::new(|entries: Array, observer: IntersectionObserver| {
        for item in entries.iter() {
            let entry: IntersectionObserverEntry = item.unchecked_into();
            if entry.is_intersecting() && entry.target().is_connected() {
                observer.disconnect();
                let _ = crate::modules::request("comments");
                break;
            }
        }
    }) as Box<dyn FnMut(Array, IntersectionObserver)>);
    let options = IntersectionObserverInit::new();
    options.set_root_margin("900px 0px");
    if let Ok(observer) =
        IntersectionObserver::new_with_options(callback.as_ref().unchecked_ref(), &options)
    {
        VIEW.with(|slot| {
            let _ = slot.set(observer);
        });
        callback.forget();
    }
}

pub fn mount() {
    cancel();
    let hash = window().location().hash().unwrap_or_default();
    HASH.set(hash.clone());
    let doc = document();
    VIEW.with(|slot| {
        if let Some(observer) = slot.get() {
            observer.disconnect();
        }
        let Ok(Some(panel)) = doc.query_selector("#waline [data-discussion]") else {
            return;
        };
        if panel.has_attribute("data-loaded")
            || request_fragment(&panel, &hash)
            || doc.get_element_by_id("comments-module").is_some()
        {
            return;
        }
        if let Some(observer) = slot.get() {
            observer.observe(&panel);
        } else {
            let _ = crate::modules::request("comments");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_canonical_waline_ids_request_the_discussion() {
        assert_eq!(comment_number("#1241"), Some(1241));
        for hash in [
            "#",
            "#0",
            "#012",
            "#+1",
            "#4294967296",
            "#17-ip",
            "#%31",
            "#waline",
            "12",
        ] {
            assert_eq!(comment_number(hash), None, "{hash}");
        }
    }
}
