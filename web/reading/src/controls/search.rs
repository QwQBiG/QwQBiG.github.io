//! Search without flattening the syntax, line-number or bracket DOM. Search
//! state belongs to the article so Back can restore an open bar in place.
use super::{elements, focus, fold, motion, one, target};
use std::{cell::RefCell, ops::Range};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{
    Element, HtmlElement, HtmlInputElement, InputEvent, IntersectionObserver,
    IntersectionObserverEntry, IntersectionObserverInit, KeyboardEvent, ScrollBehavior,
    ScrollIntoViewOptions, ScrollLogicalPosition, ScrollToOptions,
};

const SHOW_TEXT: u32 = 4;

fn open_overlay() -> Option<Element> {
    OPEN_OVERLAY.with_borrow(Clone::clone)
}

fn input() -> Option<HtmlInputElement> {
    one(".code-search-input")?.dyn_into().ok()
}

fn lowercase(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    text.chars().flat_map(char::to_lowercase).collect()
}

struct Query(String);

impl Query {
    fn new(text: &str) -> Option<Self> {
        // Match the input's minimum length in UTF-16 units before casing.
        text.encode_utf16().nth(1).map(|_| Self(lowercase(text)))
    }

    fn locate(&self, source: &str) -> Vec<Range<usize>> {
        // DOM text nodes are sliced as Rust strings in mark(). Lowercasing
        // can shrink a character (K) or expand it (İ). Walk the original once
        // in match order, accepting only whole source characters.
        let ascii = source.is_ascii();
        let mut chars = source.char_indices();
        let mut folded = 0;
        let mut original = |offset| {
            if ascii {
                return Some(offset);
            }
            while folded < offset {
                let (_, ch) = chars.next()?;
                folded += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
            }
            (folded == offset).then_some(chars.offset())
        };
        lowercase(source)
            .match_indices(&self.0)
            .filter_map(|(start, text)| Some(original(start)?..original(start + text.len())?))
            .collect()
    }
}

// Each token contributes a slice of each match it overlaps. A hit like
// "Router::new" still counts as one match even if it spans four tokens.
fn mark(code: &Element, matches: &[Range<usize>], first: usize) {
    let doc = document();
    let walker = doc
        .create_tree_walker_with_what_to_show(code, SHOW_TEXT)
        .unwrap();
    let mut next = walker.next_node().ok().flatten();
    let (mut index, mut offset) = (0, 0);
    while let Some(node) = next
        && index < matches.len()
    {
        // Advance before replacing the current node.
        next = walker.next_node().ok().flatten();
        let text = node.node_value().unwrap_or_default();
        let end = offset + text.len();
        if text.is_empty() || matches[index].start >= end {
            offset = end;
            continue;
        }
        let parent = node.parent_node().unwrap();
        let mut consumed = 0;
        while let Some(hit) = matches.get(index)
            && hit.start < end
        {
            let start = hit.start.saturating_sub(offset);
            let stop = hit.end.min(end) - offset;
            if start > consumed {
                let prefix = doc.create_text_node(&text[consumed..start]);
                let _ = parent.insert_before(&prefix, Some(&node));
            }
            let piece = doc.create_element("span").unwrap();
            piece.set_class_name("token search-match");
            let _ = piece.set_attribute("data-match-index", &(first + index).to_string());
            piece.set_text_content(Some(&text[start..stop]));
            let _ = parent.insert_before(&piece, Some(&node));
            consumed = stop;
            if hit.end > end {
                break;
            }
            index += 1;
        }
        node.set_node_value(Some(&text[consumed..]));
        offset = end;
    }
}

// Count all occurrences immediately. On a long tutorial most matching blocks
// are far offscreen. Defer touching their syntax trees until they approach the
// viewport or a reader jumps straight to one of their results.
thread_local! {
    // Updated on open, close and every article swap, including Back. The
    // viewport and intersection callbacks must not scan an entire tutorial.
    static OPEN_OVERLAY: RefCell<Option<Element>> = const { RefCell::new(None) };
    static VIEW: Option<IntersectionObserver> = {
        let callback = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
            for item in entries.iter() {
                let entry: IntersectionObserverEntry = item.unchecked_into();
                if entry.is_intersecting() {
                    let code = entry.target();
                    if code.is_connected() {
                        materialize(&code);
                    }
                }
            }
        }).into_js_value();
        let options = IntersectionObserverInit::new();
        options.set_root_margin("300px 0px");
        IntersectionObserver::new_with_options(callback.unchecked_ref(), &options).ok()
    };
}

fn pending() -> impl Iterator<Item = Element> {
    elements(
        document()
            .query_selector_all("code[data-first-hit]")
            .unwrap(),
    )
}

fn unqueue(code: &Element) {
    let _ = code.remove_attribute("data-first-hit");
    let _ = code.remove_attribute("data-end-hit");
}

fn number(el: &Element, attr: &str) -> usize {
    el.get_attribute(attr)
        .and_then(|s| s.parse().ok())
        .unwrap_or_default()
}

fn materialize(code: &Element) {
    if !code.has_attribute("data-first-hit") {
        return;
    }
    VIEW.with(|view| {
        if let Some(observer) = view {
            observer.unobserve(code);
        }
    });
    if let Some(query) = open_overlay()
        .and_then(|el| el.get_attribute("data-query"))
        .and_then(|text| Query::new(&text))
    {
        let hits = query.locate(&code.text_content().unwrap_or_default());
        mark(code, &hits, number(code, "data-first-hit"));
    }
    unqueue(code);
}

fn observe(active: bool) {
    VIEW.with(|view| {
        if let Some(observer) = view {
            observer.disconnect();
        }
        // Back may restore an open search. A new article has no queued hits.
        if !active {
            return;
        }
        for code in pending() {
            if let Some(observer) = view {
                observer.observe(&code);
            } else {
                materialize(&code);
            }
        }
    });
}

fn clear() {
    for code in pending() {
        unqueue(&code);
    }
    let doc = document();
    for piece in elements(doc.query_selector_all(".prose code .search-match").unwrap()) {
        if let Some(parent) = piece.parent_node() {
            let raw = doc.create_text_node(&piece.text_content().unwrap_or_default());
            let _ = parent.replace_child(&raw, &piece);
            parent.normalize();
        }
    }
}

fn position(overlay: &Element, adjust: bool) {
    let Some(viewport) = window().visual_viewport() else {
        return;
    };
    let top = viewport.offset_top();
    let style = overlay.unchecked_ref::<HtmlElement>().style();
    let _ = style.set_property(
        "--search-viewport-top",
        &format!("{}px", top.round() as i32),
    );
    if adjust
        && viewport.scale() == 1.
        && keyboard()
        && let Some(hit) = one(".prose .search-match.current")
    {
        let bounds = hit.get_bounding_client_rect();
        let first = overlay.get_bounding_client_rect().bottom();
        let last = top + viewport.height();
        if bounds.top() < first || bounds.bottom() > last {
            let options = ScrollToOptions::new();
            options.set_top((bounds.top() + bounds.bottom() - first - last) / 2.);
            options.set_behavior(ScrollBehavior::Instant);
            window().scroll_by_with_scroll_to_options(&options);
        }
    }
}

fn keyboard() -> bool {
    window().visual_viewport().is_some_and(|vp| {
        vp.height()
            < window()
                .inner_height()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or_default()
    })
}

fn show(overlay: &Element, index: usize, total: usize) {
    let _ = overlay.set_attribute("data-current", &index.to_string());
    if let Some(counter) = one(".code-search-count") {
        let ordinal = if total == 0 { 0 } else { index + 1 };
        counter.set_text_content(Some(&format!("{ordinal}/{total}")));
    }
    if total == 0 {
        return;
    }
    if let Some(code) = pending().find(|code| {
        (number(code, "data-first-hit")..number(code, "data-end-hit")).contains(&index)
    }) {
        materialize(&code);
    }
    let doc = document();
    for previous in elements(
        doc.query_selector_all(".prose .search-match.current")
            .unwrap(),
    ) {
        let _ = previous.class_list().remove_1("current");
    }
    let selector = format!(".prose .search-match[data-match-index='{index}']");
    let pieces = doc.query_selector_all(&selector).unwrap();
    for piece in elements(pieces.clone()) {
        let _ = piece.class_list().add_1("current");
    }
    if let Some(first) = pieces.item(0) {
        let first: Element = first.unchecked_into();
        if let Ok(Some(pre)) = first.closest("pre.folded") {
            fold(&pre, false);
        }
        let options = ScrollIntoViewOptions::new();
        options.set_behavior(if keyboard() {
            ScrollBehavior::Instant
        } else {
            motion()
        });
        options.set_block(ScrollLogicalPosition::Center);
        first.scroll_into_view_with_scroll_into_view_options(&options);
        position(overlay, true);
    }
}

pub(super) fn step(reverse: bool) {
    let Some(overlay) = open_overlay() else {
        return;
    };
    let total = number(&overlay, "data-count");
    if total > 0 {
        let delta = if reverse { total - 1 } else { 1 };
        show(
            &overlay,
            (number(&overlay, "data-current") + delta) % total,
            total,
        );
    }
}

fn search(overlay: &Element, text: &str) {
    if overlay.get_attribute("data-query").as_deref() == Some(text) {
        return;
    }
    let _ = overlay.set_attribute("data-query", text);
    clear();
    let mut total = 0;
    if let Some(query) = Query::new(text) {
        let selector = if one("[data-search-scope]").is_some() {
            ".prose pre[data-search-scope] code[data-code-lines]"
        } else {
            ".prose pre code[data-code-lines]"
        };
        for block in elements(document().query_selector_all(selector).unwrap()) {
            let hits = query.locate(&block.text_content().unwrap_or_default());
            if !hits.is_empty() {
                let _ = block.set_attribute("data-first-hit", &total.to_string());
                total += hits.len();
                let _ = block.set_attribute("data-end-hit", &total.to_string());
            }
        }
    }
    let _ = overlay.set_attribute("data-count", &total.to_string());
    show(overlay, 0, total);
    observe(total > 0);
}

fn reset_scope() {
    if let Some(block) = one("[data-search-scope]") {
        let _ = block.remove_attribute("data-search-scope");
    }
}

pub(super) fn open(button: Option<Element>) {
    let (Some(overlay), Some(input)) = (one(".code-search-overlay"), input()) else {
        return;
    };
    reset_scope();
    let label = if let Some(block) = button
        .as_ref()
        .and_then(|b| b.closest("pre").ok().flatten())
    {
        let _ = block.set_attribute("data-search-scope", "");
        "Find in this block"
    } else {
        "Find in code"
    };
    let active = document().active_element();
    if button.is_some() || !overlay.contains(active.as_deref()) {
        if let Some(previous) = one("[data-search-opener]") {
            let _ = previous.remove_attribute("data-search-opener");
        }
        if let Some(opener) = button.or(active) {
            let _ = opener.set_attribute("data-search-opener", "");
        }
    }
    if let Some(title) = one(".code-search-label") {
        title.set_text_content(Some(label));
    }
    let _ = input.set_attribute("aria-label", label);
    let _ = overlay.remove_attribute("hidden");
    let _ = overlay.remove_attribute("data-query");
    sync(Some(overlay.clone()));
    // Synchronous focus keeps the touch gesture available for the keyboard.
    focus(&input);
    search(&overlay, &input.value());
}

pub(super) fn close(restore: bool) {
    let Some(overlay) = open_overlay() else {
        return;
    };
    let _ = overlay.set_attribute("hidden", "");
    if let Some(input) = input() {
        input.set_value("");
    }
    clear();
    reset_scope();
    sync(None);
    if let Some(opener) = one("[data-search-opener]") {
        let _ = opener.remove_attribute("data-search-opener");
        if restore {
            focus(&opener);
        }
    }
}

pub(super) fn mount() {
    sync(one(".code-search-overlay:not([hidden])"));
}

fn sync(overlay: Option<Element>) {
    OPEN_OVERLAY.set(overlay.clone());
    observe(overlay.is_some());
    if let Some(body) = document().body() {
        let _ = body.toggle_attribute_with_force("data-code-search-open", overlay.is_some());
    }
    if let Some(overlay) = overlay {
        let _ = overlay.remove_attribute("data-composing");
        position(&overlay, false);
    }
}

pub(super) fn install() {
    for event in ["compositionstart", "compositionend", "input"] {
        listen(&document(), event, move |e| {
            let Some(input) = target(&e).filter(|el| el.class_list().contains("code-search-input"))
            else {
                return;
            };
            let Some(overlay) = open_overlay() else {
                return;
            };
            if event == "compositionstart" {
                let _ = overlay.set_attribute("data-composing", "");
                return;
            }
            if event == "compositionend" {
                let _ = overlay.remove_attribute("data-composing");
            }
            if !overlay.has_attribute("data-composing")
                && !e
                    .dyn_ref::<InputEvent>()
                    .is_some_and(InputEvent::is_composing)
            {
                search(
                    &overlay,
                    &input.unchecked_into::<HtmlInputElement>().value(),
                );
            }
        });
    }
    listen(&document(), "keydown", |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        if key.default_prevented() || key.is_composing() || key.key_code() == 229 {
            return;
        }
        match key.key().as_str() {
            "Enter"
                if target(&event)
                    .is_some_and(|el| el.class_list().contains("code-search-input"))
                    && one("[data-composing]").is_none() =>
            {
                key.prevent_default();
                step(key.shift_key());
            }
            "f" | "F"
                if (key.ctrl_key() || key.meta_key()) && key.shift_key() && input().is_some() =>
            {
                key.prevent_default();
                open(None);
            }
            "Escape" if one("[data-composing], dialog[open]").is_none() => {
                close(one(".code-search-overlay:focus-within").is_some())
            }
            _ => {}
        }
    });
    if let Some(viewport) = window().visual_viewport() {
        for event in ["scroll", "resize"] {
            listen(&viewport, event, move |_| {
                if let Some(overlay) = open_overlay() {
                    position(
                        &overlay,
                        event == "resize"
                            && overlay
                                .query_selector(".code-search-input:focus")
                                .ok()
                                .flatten()
                                .is_some(),
                    );
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Query, Range};

    fn locate(source: &str, query: &str) -> Vec<Range<usize>> {
        Query::new(query).map_or_else(Vec::new, |q| q.locate(source))
    }

    #[test]
    fn literal_matches_preserve_utf8_offsets_and_token_boundaries() {
        let source = "路由 Router::new() // 路由\n";
        let hits = locate(source, "router::NEW()");
        assert_eq!(hits.len(), 1);
        assert_eq!(&source[hits[0].clone()], "Router::new()");
        assert_eq!(locate(source, "路由").len(), 2);
        assert!(locate(source, "路").is_empty());
        assert!(locate(source, ".*").is_empty());
        assert_eq!(locate("aaaa", "aa"), [0..2, 2..4]);
    }

    #[test]
    fn cyrillic_search_keeps_the_source_spelling_across_tokens() {
        let tokens = ["𐐀 // ", "Здрав", "ствуйте", "!"];
        let source = tokens.concat();
        let hits = locate(&source, "здравствуйте");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0], tokens[0].len()..source.len() - 1);
        assert_eq!(&source[hits[0].clone()], "Здравствуйте");
        assert_eq!(source[..hits[0].start].encode_utf16().count(), 6);
        assert_eq!(locate(&source, "𐐨").first(), Some(&(0..4)));
    }

    #[test]
    fn casing_width_changes_keep_adjacent_matches_aligned() {
        let source = "İKaKaKa";
        assert_eq!(locate(source, "ka"), [2..6, 6..8, 8..12]);
        assert_eq!(locate(source, "i\u{307}k").first(), Some(&(0..5)));
        assert!(locate("Aİ", "ai").is_empty());
        assert!(locate(source, "\u{307}k").is_empty());
    }
}
