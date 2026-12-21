//! Keep the thread keyed by its details node. Pages only materialize on a
//! click or permalink; returning to a page preserves its likes and folds.
use super::{append, attr_id, comment, content, get, number, text};
use js_sys::{Array, WeakMap};
use ui::document;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Element;

const SIZE: u32 = 5;
thread_local! {
    static REPLIES: WeakMap<Element, Array> = WeakMap::new_typed();
}

pub(super) fn attach(card: &Element, root: u32, replies: Array) {
    let count = replies.length();
    let details = append(card, "details", "wl-thread", "");
    let summary = append(&details, "summary", "comment-thread-toggle", "");
    let label = if count == 1 {
        "Show 1 reply".into()
    } else {
        format!("Show {count} replies")
    };
    append(&summary, "span", "thread-show", &label);
    append(&summary, "span", "thread-hide", "Hide replies");
    let _ = details.set_attribute("data-root", &root.to_string());
    REPLIES.with(|map| {
        map.set(&details, &replies);
    });
}

fn page_for(index: u32) -> u32 {
    index / SIZE + 1
}

fn show(details: &Element, replies: &Array, page: u32) -> Option<Element> {
    let pages = replies.length().div_ceil(SIZE);
    if page == 0 || page > pages {
        return None;
    }
    let root = attr_id(details, "data-root")?;
    if let Some(old) = details.query_selector(":scope > .discussion-pages").ok()? {
        old.remove();
    }
    if let Some(current) = details
        .query_selector(":scope > [data-group]:not([hidden])")
        .ok()?
    {
        let _ = current.set_attribute("hidden", "");
    }
    let group = match details
        .query_selector(&format!(":scope > [data-group='{page}']"))
        .ok()?
    {
        Some(group) => {
            let _ = group.remove_attribute("hidden");
            group
        }
        None => {
            let group = append(details, "div", "", "");
            let _ = group.set_attribute("data-group", &page.to_string());
            let start = (page - 1) * SIZE;
            for i in start..start.saturating_add(SIZE).min(replies.length()) {
                let item = replies.get(i);
                let card = comment(&group, &item, root);
                reference(&card, &item, replies);
            }
            group
        }
    };
    if pages > 1 {
        let nav = append(details, "nav", "discussion-pages", "");
        let _ = nav.set_attribute("aria-label", "Reply pages");
        if page > 1 {
            let prev = append(&nav, "button", "discussion-action", "Previous");
            let _ = prev.set_attribute("data-reply-page", &(page - 1).to_string());
        }
        append(&nav, "span", "", &format!("{page} / {pages}"));
        if page < pages {
            let next = append(&nav, "button", "discussion-action", "Next");
            let _ = next.set_attribute("data-reply-page", &(page + 1).to_string());
        }
    }
    group.first_element_child()
}

pub(super) fn open(details: &Element, page: u32) -> Option<Element> {
    let replies = REPLIES.with(|map| map.get_checked(details))?;
    show(details, &replies, page)
}

pub(super) fn reveal(panel: &Element, id: u32) -> Option<Element> {
    let threads = panel.query_selector_all(".wl-thread").ok()?;
    for i in 0..threads.length() {
        let details: Element = threads.item(i)?.unchecked_into();
        let replies = REPLIES.with(|map| map.get_checked(&details))?;
        if let Some(index) =
            (0..replies.length()).find(|&i| number(&replies.get(i), "objectId") == id)
        {
            show(&details, &replies, page_for(index))?;
            let _ = details.set_attribute("open", "");
            break;
        }
    }
    document()
        .get_element_by_id(&id.to_string())
        .filter(|el| panel.contains(Some(el)))
}

// Waline returns a flat list. Resolve a reference even when its parent
// belongs to another reply page and has never been inserted into the DOM.
fn reference(card: &Element, reply: &JsValue, replies: &Array) {
    let pid = number(reply, "pid");
    let fallback = text(&get(reply, "reply_user"), "nick");
    let parent = document()
        .get_element_by_id(&pid.to_string())
        .filter(|el| el.class_list().contains("wl-card"))
        .map(|el| {
            let read = |selector: &str| {
                el.query_selector(selector)
                    .ok()
                    .flatten()
                    .and_then(|node| node.text_content())
                    .unwrap_or_default()
            };
            let excerpt = read(":scope > .wl-content")
                .trim()
                .chars()
                .take(96)
                .collect();
            (read(":scope > .wl-head .wl-nick"), excerpt)
        })
        .or_else(|| {
            replies
                .iter()
                .find(|item| number(item, "objectId") == pid)
                .map(|item| {
                    (
                        text(&item, "nick"),
                        content::excerpt(&text(&item, "comment")),
                    )
                })
        });
    let tag = if parent.is_some() && pid != 0 {
        "a"
    } else {
        "span"
    };
    let reference = append(card, tag, "comment-reply-reference", "");
    let nick = parent
        .as_ref()
        .map_or(fallback.as_str(), |(nick, _)| nick.as_str());
    let title = if nick.is_empty() {
        "Reply".into()
    } else {
        format!("Replying to {nick}")
    };
    append(&reference, "strong", "", &title);
    if let Some((_, preview)) = parent {
        let _ = reference.set_attribute("href", &format!("#{pid}"));
        append(
            &reference,
            "span",
            "",
            if preview.is_empty() {
                "Image"
            } else {
                &preview
            },
        );
    }
    if let Ok(Some(body)) = card.query_selector(".wl-content") {
        let _ = card.insert_before(&reference, Some(&body));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_open_only_the_matching_five_reply_page() {
        for (index, page) in [(0, 1), (4, 1), (5, 2), (6, 2), (9, 2), (10, 3)] {
            assert_eq!(page_for(index), page);
        }
    }
}
