//! Progressive enhancement for the server-rendered reader. Only the document
//! and the viewport own listeners. A restored article keeps its actual nodes.
mod browse;
mod search;
mod toc;

use std::cell::Cell;
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Element, Event, FocusOptions, HtmlDialogElement, HtmlElement, HtmlTextAreaElement, MouseEvent,
    NodeList, ScrollBehavior,
};

fn one(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

fn elements(nodes: NodeList) -> impl Iterator<Item = Element> {
    (0..nodes.length()).filter_map(move |i| nodes.get(i).map(JsCast::unchecked_into))
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn focus(element: &Element) {
    if let Some(el) = element.dyn_ref::<HtmlElement>() {
        let options = FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = el.focus_with_options(&options);
    }
}

fn motion() -> ScrollBehavior {
    if ui::query("(prefers-reduced-motion: reduce)").matches() {
        ScrollBehavior::Instant
    } else {
        ScrollBehavior::Smooth
    }
}

fn fold(pre: &Element, folded: bool) {
    let _ = pre.class_list().toggle_with_force("folded", folded);
    if let Ok(Some(button)) = pre.query_selector(".code-fold-toggle") {
        let _ = button.set_attribute("aria-expanded", if folded { "false" } else { "true" });
        let label = if folded {
            "Expand code"
        } else {
            "Collapse code"
        };
        let _ = button.set_attribute("title", label);
        let _ = button.set_attribute("aria-label", label);
    }
}

fn select_bracket(pre: &Element, bracket: Element) {
    for previous in elements(pre.query_selector_all(".bracket-match-highlight").unwrap()) {
        let _ = previous
            .class_list()
            .remove_2("bracket-match-highlight", "bracket-unmatched");
    }
    if let Some(pair) = bracket
        .get_attribute("data-bracket-pair")
        .and_then(|id| id.parse::<u32>().ok())
    {
        let selector = format!("[data-bracket-pair='{pair}']");
        for partner in elements(pre.query_selector_all(&selector).unwrap()) {
            let _ = partner.class_list().add_1("bracket-match-highlight");
        }
    } else {
        let _ = bracket
            .class_list()
            .add_2("bracket-match-highlight", "bracket-unmatched");
    }
}

fn line_hover(event: Event) {
    let Some(line) = target(&event).and_then(|el| el.closest(".prose pre .line").ok().flatten())
    else {
        return;
    };
    if event
        .dyn_ref::<MouseEvent>()
        .and_then(MouseEvent::related_target)
        .and_then(|el| el.dyn_into::<web_sys::Node>().ok())
        .is_some_and(|node| line.contains(Some(&node)))
    {
        return;
    }
    let _ = line
        .class_list()
        .toggle_with_force("line-current", event.type_() == "mouseover");
}

thread_local! {
    static COPY_ID: Cell<u32> = const { Cell::new(0) };
}

fn manual_copy(source: &str) {
    let Some(dialog) =
        one(".code-copy-dialog").and_then(|el| el.dyn_into::<HtmlDialogElement>().ok())
    else {
        return;
    };
    let Some(input) =
        one("#manual-copy-source").and_then(|el| el.dyn_into::<HtmlTextAreaElement>().ok())
    else {
        return;
    };
    input.set_rows(source.split('\n').take(8).count().max(2) as u32);
    input.set_value(source);
    let _ = dialog.show_modal();
    focus(&input);
    input.select();
}

fn copy(pre: &Element, button: Element) {
    let Some(source) = pre
        .query_selector("code")
        .ok()
        .flatten()
        .and_then(|code| code.text_content())
    else {
        return;
    };
    let request = COPY_ID.get().wrapping_add(1);
    COPY_ID.set(request);
    let clipboard = window().navigator().clipboard();
    if clipboard.is_undefined() || clipboard.is_null() {
        manual_copy(&source);
        return;
    }
    // Invoke writeText within the click for Safari's user activation policy.
    let written = JsFuture::from(clipboard.write_text(&source));
    spawn_local(async move {
        let result = written.await;
        if COPY_ID.get() != request || !button.is_connected() {
            return;
        }
        if result.is_err() {
            manual_copy(&source);
            return;
        }
        button.set_text_content(Some("Copied"));
        let _ = button.class_list().add_1("copied");
        let id = request.to_string();
        let _ = button.set_attribute("data-copy", &id);
        let reset = Closure::once_into_js(move || {
            if button.get_attribute("data-copy").as_ref() == Some(&id) {
                button.set_text_content(Some("Copy"));
                let _ = button.class_list().remove_1("copied");
                let _ = button.remove_attribute("data-copy");
            }
        });
        let _ = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(reset.unchecked_ref(), 1500);
    });
}

fn click(event: Event) {
    let Some(el) = target(&event) else { return };
    if let Some(event) = event.dyn_ref::<MouseEvent>() {
        toc::click(event, &el);
    }
    if let Ok(Some(button)) = el.closest("button") {
        let class = button.class_list();
        if let Ok(Some(pre)) = button.closest(".prose pre") {
            if class.contains("code-lang-btn") {
                let hidden = pre
                    .class_list()
                    .toggle("line-numbers-hidden")
                    .unwrap_or(false);
                let _ = pre.set_attribute(
                    "data-line-numbers-hidden",
                    if hidden { "true" } else { "false" },
                );
                let _ = button.set_attribute("aria-pressed", if hidden { "false" } else { "true" });
            } else if class.contains("code-fold-toggle") {
                fold(&pre, !pre.class_list().contains("folded"));
            } else if class.contains("custom-copy-code") {
                copy(&pre, button);
            } else if class.contains("code-search-btn") {
                search::open(Some(button));
            }
        } else if class.contains("code-search-prev") {
            search::step(true);
        } else if class.contains("code-search-next") {
            search::step(false);
        } else if class.contains("code-search-close") {
            search::close(true);
        }
    } else if let Ok(Some(line)) = el.closest(".prose pre .line")
        && let Ok(Some(pre)) = line.closest("pre")
    {
        if let Ok(Some(previous)) = pre.query_selector(".line-highlight")
            && previous != line
        {
            let _ = previous.class_list().remove_1("line-highlight");
        }
        let _ = line.class_list().toggle("line-highlight");
        if let Ok(Some(bracket)) = el.closest(".rainbow-bracket") {
            select_bracket(&pre, bracket);
        }
    }
}

pub fn install() {
    let doc = document();
    listen(&doc, "click", click);
    listen(&doc, "mouseover", line_hover);
    listen(&doc, "mouseout", line_hover);
    listen(&doc, "mouseup", |_| {
        let selected = window()
            .get_selection()
            .ok()
            .flatten()
            .is_some_and(|s| !s.is_collapsed());
        if let Some(body) = document().body() {
            let _ = body
                .class_list()
                .toggle_with_force("has-selection", selected);
        }
    });
    browse::install();
    search::install();
    toc::install();
}

pub fn mount() {
    COPY_ID.set(COPY_ID.get().wrapping_add(1));
    if let Some(body) = document().body() {
        let _ = body.class_list().remove_1("has-selection");
    }
    for button in elements(
        document()
            .query_selector_all(".prose .code-header button:disabled")
            .unwrap(),
    ) {
        let _ = button.remove_attribute("disabled");
    }
    toc::mount();
    search::mount();
    browse::mount();
}
