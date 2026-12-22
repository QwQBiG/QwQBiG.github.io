//! Keep Waline's recent-like list compatible with the original client.
use crate::{api, session};
use js_sys::{Array, JSON};
use ui::window;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::Element;

const KEY: &str = "WALINE_LIKE";
const LIMIT: usize = 50;

fn recent() -> Vec<u32> {
    let stored = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|store| store.get_item(KEY).ok().flatten())
        .and_then(|value| JSON::parse(&value).ok())
        .and_then(|list| list.dyn_into::<Array>().ok());
    let Some(list) = stored else { return vec![] };
    list.iter()
        .filter_map(|id| {
            id.as_f64()
                .map(|n| n as u32)
                .or_else(|| id.as_string()?.parse().ok())
        })
        .take(LIMIT)
        .collect()
}

fn update(ids: &mut Vec<u32>, id: u32, liked: bool) {
    ids.retain(|old| *old != id);
    if liked {
        ids.insert(0, id);
    }
    ids.truncate(LIMIT);
}

fn record(id: u32, liked: bool) {
    let mut ids = recent();
    update(&mut ids, id, liked);
    let list: Array = ids.into_iter().map(wasm_bindgen::JsValue::from).collect();
    if let Ok(Some(store)) = window().local_storage()
        && let Ok(s) = JSON::stringify(&list)
    {
        let _ = store.set_item(KEY, &String::from(s));
    }
}

fn description(count: u32) -> String {
    let unit = if count == 1 { "like" } else { "likes" };
    format!("{count} {unit}")
}

fn label(button: &Element, count: u32, liked: bool) {
    let _ = button.set_attribute("aria-pressed", if liked { "true" } else { "false" });
    let _ = button.set_attribute("aria-description", &description(count));
    let _ = button.set_attribute("title", if liked { "Unlike" } else { "Like" });
    let count = count.to_string();
    let _ = button.set_attribute("data-count", &count);
    // Keep the icon mounted when a like succeeds or is undone.
    if let Ok(Some(value)) = button.query_selector(".wl-like-count") {
        value.set_text_content(Some(&count));
    }
}

pub fn init(button: &Element, id: u32, count: u32) {
    let _ = button.set_attribute("data-like", &id.to_string());
    label(button, count, recent().contains(&id));
}

fn next_count(count: u32, liked: bool) -> u32 {
    if liked {
        count.saturating_add(1)
    } else {
        count.saturating_sub(1)
    }
}

pub fn toggle(button: Element, panel: Element, id: u32) {
    if button.has_attribute("disabled") || panel.has_attribute("aria-busy") {
        return;
    }
    let Ok(Some(card)) = button.closest(".wl-card") else {
        return;
    };
    let Ok(Some(status)) = card.query_selector(":scope > .discussion-error") else {
        return;
    };
    let liked = button.get_attribute("aria-pressed").as_deref() != Some("true");
    let count = button
        .get_attribute("data-count")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or_default();
    let revision = session::revision();
    let _ = button.set_attribute("disabled", "");
    status.set_text_content(None);
    spawn_local(async move {
        let result = api::like(id, liked).await;
        let _ = button.remove_attribute("disabled");
        if revision != session::revision() {
            return;
        }
        match result {
            Ok(()) => {
                record(id, liked);
                label(&button, next_count(count, liked), liked);
                if panel.contains(Some(&button)) && !panel.has_attribute("aria-busy") {
                    let _ = panel.set_attribute("data-epoch", &api::epoch());
                }
            }
            Err(message) => status.set_text_content(Some(&message)),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_and_undo_keep_the_accessible_count_in_sync() {
        let liked = next_count(0, true);
        assert_eq!(description(liked), "1 like");
        assert_eq!(description(next_count(liked, true)), "2 likes");
        assert_eq!(description(next_count(liked, false)), "0 likes");
        assert_eq!(next_count(0, false), 0);
        assert_eq!(next_count(u32::MAX, true), u32::MAX);
    }

    #[test]
    fn recent_likes_are_unique_bounded_and_reversible() {
        let mut ids = (1..=50).collect();
        update(&mut ids, 2, true);
        assert_eq!(ids[0], 2);
        assert_eq!(ids.iter().filter(|id| **id == 2).count(), 1);
        update(&mut ids, 51, true);
        assert!(!ids.contains(&50));
        update(&mut ids, 2, false);
        assert!(!ids.contains(&2));
        assert_eq!(ids.len(), 49);
    }
}
