//! A permalink may name an unrendered reply on a later Waline page. Search
//! sequentially without replacing the visible page on a miss or cancellation.
use super::{SORT, api, attr_id, get, number, render, replies, watch_sizes};
use js_sys::Array;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, ScrollBehavior, ScrollIntoViewOptions};

const TARGET: &str = "data-comment-target";

pub(super) fn focus(card: &Element) {
    let _ = card.set_attribute("tabindex", "-1");
    ui::focus(card);
    let opts = ScrollIntoViewOptions::new();
    opts.set_behavior(ScrollBehavior::Instant);
    card.scroll_into_view_with_scroll_into_view_options(&opts);
}

fn finish(panel: &Element, target: Option<Element>) {
    let _ = panel.remove_attribute(TARGET);
    watch_sizes();
    focus(target.as_ref().unwrap_or(panel));
}

// Never walk an unbounded server list for a missing fragment.
fn other_pages(current: u32, total: u32) -> impl Iterator<Item = u32> {
    (1..=total).filter(move |p| *p != current).take(4)
}

pub(super) fn follow(panel: &Element) {
    let Some(id) = attr_id(panel, TARGET) else {
        return;
    };
    let Some(page) = attr_id(panel, "data-loaded") else {
        return;
    };
    if let Some(target) = replies::reveal(panel, id) {
        finish(panel, Some(target));
        return;
    }
    let pages = attr_id(panel, "data-pages").unwrap_or(1);
    let sort = attr_id(panel, "data-sort").unwrap_or_default() as usize;
    let Some((_, order)) = SORT.get(sort) else {
        return;
    };
    let Some(path) = panel
        .parent_element()
        .and_then(|p| p.get_attribute("data-path"))
    else {
        return;
    };
    let panel = panel.clone();
    let epoch = api::epoch();
    spawn_local(async move {
        let waiting = || {
            panel.is_connected()
                && !panel.has_attribute("aria-busy")
                && attr_id(&panel, TARGET) == Some(id)
                && epoch == api::epoch()
        };
        for next in other_pages(page, pages) {
            if !waiting() {
                return;
            }
            let Ok(data) = api::list(&path, next, order).await else {
                break;
            };
            if !waiting() {
                return;
            }
            let Ok(rows) = get(&data, "data").dyn_into::<Array>() else {
                break;
            };
            let matches = rows.iter().any(|row| {
                number(&row, "objectId") == id
                    || get(&row, "children")
                        .dyn_into::<Array>()
                        .is_ok_and(|list| list.iter().any(|item| number(&item, "objectId") == id))
            });
            if matches {
                panel.set_text_content(None);
                render(&panel, &data, rows, next, sort);
                finish(&panel, replies::reveal(&panel, id));
                return;
            }
        }
        if waiting() {
            finish(&panel, None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_skips_the_current_page_and_limits_work_on_a_bad_link() {
        assert_eq!(other_pages(1, 1).count(), 0);
        assert_eq!(other_pages(2, 3).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(other_pages(1, u32::MAX).collect::<Vec<_>>(), [2, 3, 4, 5]);
    }
}
