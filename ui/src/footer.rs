//! Shared by the reading shell and static pages that render its footer.
use crate::{document, focus, scroll_behavior, window};
use std::cell::Cell;
use web_sys::{MouseEvent, ScrollToOptions};

thread_local! {
    static VISIBLE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// A replacement footer starts hidden, even when the viewport hasn't moved.
pub fn reset() {
    VISIBLE.set(None);
}

pub fn sync() {
    let visible = window().scroll_y().unwrap_or_default() > 300.;
    if VISIBLE.replace(Some(visible)) != Some(visible)
        && let Some(button) = document().get_element_by_id("back-to-top")
    {
        for (class, show) in [
            ("visible", visible),
            ("opacity-100", visible),
            ("invisible", !visible),
            ("opacity-0", !visible),
        ] {
            let _ = button.class_list().toggle_with_force(class, show);
        }
    }
}

pub fn activate(event: &MouseEvent) {
    if event.detail() == 0
        && let Ok(Some(start)) = document().query_selector("main h1")
    {
        if !start.has_attribute("tabindex") {
            let _ = start.set_attribute("tabindex", "-1");
        }
        focus(&start);
    }
    let options = ScrollToOptions::new();
    options.set_top(0.);
    options.set_behavior(scroll_behavior());
    window().scroll_to_with_scroll_to_options(&options);
}
