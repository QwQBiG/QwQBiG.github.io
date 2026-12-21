use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    Document, Element, Event, EventTarget, FocusOptions, HtmlElement, ScrollBehavior, Window,
};

pub fn window() -> Window {
    web_sys::window().expect("browser window")
}

pub fn document() -> Document {
    window().document().expect("HTML document")
}

pub fn by_id(id: &str) -> HtmlElement {
    document()
        .get_element_by_id(id)
        .unwrap_or_else(|| panic!("Missing #{id}"))
        .unchecked_into()
}

/// Page-scoped handlers live for the lifetime of this single, static page.
/// Do not use for per-frame callbacks, dynamic elements or temporary listeners.
pub fn listen(target: &EventTarget, event: &str, f: impl FnMut(Event) + 'static) {
    let callback = Closure::wrap(Box::new(f) as Box<dyn FnMut(Event)>);
    target
        .add_event_listener_with_callback(event, callback.as_ref().unchecked_ref())
        .unwrap();
    callback.forget();
}

pub fn focus(element: &Element) {
    if let Some(el) = element.dyn_ref::<HtmlElement>() {
        let options = FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = el.focus_with_options(&options);
    }
}

pub fn scroll_behavior() -> ScrollBehavior {
    if crate::query("(prefers-reduced-motion: reduce)").matches() {
        ScrollBehavior::Instant
    } else {
        ScrollBehavior::Smooth
    }
}
