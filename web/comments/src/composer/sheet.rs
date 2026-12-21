//! Keep a single field (selection, attachment and draft) across both layouts.
use super::{editor, preview};
use ui::{by_id, document, listen, query, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    Element, Event, FocusOptions, HtmlDialogElement, MouseEvent, ScrollIntoViewOptions,
    ScrollLogicalPosition,
};

fn dialog() -> HtmlDialogElement {
    by_id("comment-sheet").unchecked_into()
}

fn resize() {
    let Some(sheet) = document().get_element_by_id("comment-sheet") else {
        return;
    };
    let sheet: HtmlDialogElement = sheet.unchecked_into();
    if !sheet.open() {
        return;
    }
    if !query("(max-width: 640px)").matches() {
        sheet.close();
        return;
    }
    if let Some(viewport) = window().visual_viewport() {
        let height = viewport.height().round() as i32;
        let layout = window()
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or_default();
        let inset = (layout - viewport.offset_top() - viewport.height())
            .max(0.)
            .round() as i32;
        let _ = sheet
            .style()
            .set_property("--comment-viewport-height", &format!("{height}px"));
        let _ = sheet
            .style()
            .set_property("--comment-keyboard-inset", &format!("{inset}px"));
    }
}

fn restore() {
    let dock = by_id("comment-dock");
    let _ = dock.append_child(&by_id("comment-box"));
    let _ = dock.style().remove_property("min-height");
}

pub(super) fn mount() {
    let sheet = dialog();
    // Detached dialogs lose their place in the browser's top layer.
    if sheet.open() && sheet.matches(":modal") == Ok(false) {
        sheet.close();
    }
    if !sheet.open() && sheet.contains(Some(&by_id("comment-box"))) {
        restore();
    }
    if sheet.onclose().is_some() {
        return;
    }
    // The browser also closes a dialog on Escape or Android's Back action.
    let closed = Closure::<dyn FnMut(Event)>::new(|event: Event| {
        if let Some(sheet) = event
            .target()
            .and_then(|t| t.dyn_into::<HtmlDialogElement>().ok())
            && sheet.is_connected()
            && !sheet.open()
        {
            restore();
        }
    })
    .into_js_value();
    sheet.set_onclose(Some(closed.unchecked_ref()));
}

pub(super) fn close() {
    if dialog().open() {
        dialog().close();
    }
}

pub(super) fn focus() {
    preview(false);
    let sheet = dialog();
    let panel = by_id("comment-box");
    if !sheet.contains(Some(&panel)) {
        if query("(max-width: 640px)").matches() {
            let dock = by_id("comment-dock");
            let height = dock.offset_height();
            let _ = dock
                .style()
                .set_property("min-height", &format!("{height}px"));
            let _ = sheet.append_child(&panel);
            if sheet.show_modal().is_err() {
                restore();
                return;
            }
            resize();
        } else {
            let scroll = ScrollIntoViewOptions::new();
            scroll.set_block(ScrollLogicalPosition::Center);
            panel.scroll_into_view_with_scroll_into_view_options(&scroll);
        }
    }
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = editor().focus_with_options(&options);
}

pub(super) fn install() {
    super::listen_reentrant("focusin", |event| {
        if let Some(el) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
            && el.id() == "comment-text"
            && !dialog().contains(Some(&el))
            && query("(max-width: 640px)").matches()
        {
            focus();
        }
    });
    listen(&document(), "click", |event| {
        let Some(dialog) = event
            .target()
            .and_then(|t| t.dyn_into::<HtmlDialogElement>().ok())
        else {
            return;
        };
        if !matches!(dialog.id().as_str(), "comment-sheet" | "comment-portrait") {
            return;
        }
        let Some(point) = event.dyn_ref::<MouseEvent>() else {
            return;
        };
        let rect = dialog.get_bounding_client_rect();
        let (x, y) = (point.client_x() as f64, point.client_y() as f64);
        if x < rect.left() || x > rect.right() || y < rect.top() || y > rect.bottom() {
            dialog.close();
        }
    });
    listen(&window(), "resize", |_| resize());
    if let Some(viewport) = window().visual_viewport() {
        listen(&viewport, "resize", |_| resize());
        listen(&viewport, "scroll", |_| resize());
    }
}
