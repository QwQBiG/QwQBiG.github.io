//! The reader caches live DOMs. History covers reloads and older visits
//! which no longer have a DOM to restore.
use js_sys::{Object, Reflect};
use ui::{document, window};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, FocusOptions, HtmlElement, NavigationType, PerformanceNavigationTiming,
    ScrollBehavior, ScrollToOptions,
};

const QUERY: &str = "postSearchQuery";
const RESULT: &str = "postSearchResult";
const TOP: &str = "postSearchY";

fn get(state: &JsValue, key: &str) -> JsValue {
    Reflect::get(state, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

fn traversed() -> bool {
    window()
        .performance()
        .and_then(|p| {
            p.get_entries_by_type("navigation")
                .get(0)
                .dyn_into::<PerformanceNavigationTiming>()
                .ok()
        })
        .is_some_and(|nav| nav.type_() == NavigationType::BackForward)
}

pub struct Saved {
    pub query: String,
    pub top: f64,
    pub result: Option<String>,
}

impl Saved {
    pub fn read() -> Option<Self> {
        let history = window().history().ok()?;
        let state = history.state().ok()?;
        let returning = get(&state, "readerReturn").is_truthy();
        if returning {
            let _ =
                Reflect::delete_property(state.unchecked_ref::<Object>(), &"readerReturn".into());
            let _ = history.replace_state(&state, "");
        }
        let query = get(&state, QUERY).as_string()?;
        let top = get(&state, TOP)
            .as_f64()
            .or_else(|| get(&state, "scrollY").as_f64())
            .unwrap_or_default();
        let result = get(&state, RESULT)
            .as_string()
            .filter(|_| returning || traversed());
        Some(Self { query, top, result })
    }

    pub fn restore(self, results: &Element) {
        if self.top > 0. {
            let pos = ScrollToOptions::new();
            pos.set_behavior(ScrollBehavior::Instant);
            pos.set_top(self.top);
            window().scroll_to_with_scroll_to_options(&pos);
        }
        // History data is untrusted. Compare URLs without interpolating a selector.
        if let Some(href) = self.result
            && let Ok(links) = results.query_selector_all("a.search-result-item")
            && document()
                .active_element()
                .is_some_and(|e| e.tag_name() == "BODY")
        {
            for i in 0..links.length() {
                if let Some(link) = links
                    .item(i)
                    .and_then(|node| node.dyn_into::<HtmlElement>().ok())
                    && link.get_attribute("href").as_ref() == Some(&href)
                {
                    let options = FocusOptions::new();
                    options.set_prevent_scroll(true);
                    let _ = link.focus_with_options(&options);
                    return;
                }
            }
            remember(&self.query, None, 0.);
        }
    }
}

pub fn remember(query: &str, result: Option<String>, top: f64) {
    let Ok(history) = window().history() else {
        return;
    };
    let Ok(previous) = history.state() else {
        return;
    };
    let state: Object = if previous.is_object() && !previous.is_null() {
        previous.unchecked_into()
    } else {
        let state = Object::new();
        let visit = previous.as_f64().unwrap_or_default();
        let _ = Reflect::set(&state, &"readerVisit".into(), &visit.into());
        state
    };
    let _ = Reflect::set(&state, &QUERY.into(), &query.into());
    let _ = Reflect::set(&state, &TOP.into(), &top.into());
    if let Some(href) = result {
        let _ = Reflect::set(&state, &RESULT.into(), &href.into());
    } else {
        let _ = Reflect::delete_property(&state, &RESULT.into());
    }
    // Browsers may rate-limit writes. Typing and filtering must continue.
    let _ = history.replace_state(&state, "");
}
