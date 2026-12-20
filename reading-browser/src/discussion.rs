//! Lazy, anonymous reads of Waline's public comment list. Sign-in, moderation
//! and posting remain on the production article with the same canonical path.
use js_sys::{Array, JSON, JsString, Reflect, RegExp};
use std::cell::OnceCell;
use ui::{document, listen};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
    ResizeObserver,
};

const SORT: [(&str, &str); 3] = [
    ("Newest", "insertedAt_desc"),
    ("Oldest", "insertedAt_asc"),
    ("Most popular", "like_desc"),
];

thread_local! {
    static VIEW: OnceCell<IntersectionObserver> = const { OnceCell::new() };
    static SIZES: OnceCell<ResizeObserver> = const { OnceCell::new() };
    static SYMBOLS: RegExp = RegExp::new(r"(?:[0-9#*]\uFE0F?\u20E3|\p{Emoji_Presentation}|\p{Extended_Pictographic}\uFE0F|[\u200D\uFE0F])+", "gu");
}

pub fn install() {
    let callback = Closure::wrap(Box::new(|entries: Array, observer: IntersectionObserver| {
        for item in entries.iter() {
            let entry: IntersectionObserverEntry = item.unchecked_into();
            let panel = entry.target();
            if entry.is_intersecting() && panel.is_connected() {
                observer.unobserve(&panel);
                load(panel, 1, 0);
            }
        }
    }) as Box<dyn FnMut(Array, IntersectionObserver)>);
    let options = IntersectionObserverInit::new();
    options.set_root_margin("500px 0px");
    if let Ok(observer) =
        IntersectionObserver::new_with_options(callback.as_ref().unchecked_ref(), &options)
    {
        VIEW.with(|slot| {
            let _ = slot.set(observer);
        });
        callback.forget();
    }
    // Measure the inner content, independent of the clipping on its parent.
    let sizes = Closure::wrap(Box::new(|entries: Array| {
        for entry in entries.iter() {
            let Ok(inner) = get(&entry, "target").dyn_into::<Element>() else {
                continue;
            };
            let Some(body) = inner.parent_element() else {
                continue;
            };
            let Some(button) = body.next_element_sibling() else {
                continue;
            };
            let tall = inner.scroll_height() > 240;
            let _ = button.toggle_attribute_with_force("hidden", !tall);
            let folded = button.get_attribute("aria-expanded").as_deref() == Some("false");
            let _ = body
                .class_list()
                .toggle_with_force("comment-content-folded", tall && folded);
        }
    }) as Box<dyn FnMut(Array)>);
    if let Ok(observer) = ResizeObserver::new(sizes.as_ref().unchecked_ref()) {
        SIZES.with(|slot| {
            let _ = slot.set(observer);
        });
        sizes.forget();
    }
    listen(&document(), "click", |event| {
        let Some(target) = event.target().and_then(|x| x.dyn_into::<Element>().ok()) else {
            return;
        };
        if target.class_list().contains("comment-fold-button")
            && let Some(body) = target.previous_element_sibling()
        {
            let collapsed = body
                .class_list()
                .toggle("comment-content-folded")
                .unwrap_or_default();
            target.set_text_content(Some(if collapsed { "Read more" } else { "Show less" }));
            let _ = target.set_attribute("aria-expanded", if collapsed { "false" } else { "true" });
            return;
        }
        let Some(value) = target.get_attribute("data-comment-page") else {
            return;
        };
        let Ok(Some(panel)) = target.closest("[data-discussion]") else {
            return;
        };
        let sort = target
            .get_attribute("data-sort")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let Ok(page) = value.parse() else { return };
        load(panel, page, sort);
    });
}

fn watch_sizes() {
    SIZES.with(|slot| {
        let Some(observer) = slot.get() else { return };
        observer.disconnect();
        if let Ok(nodes) = document().query_selector_all("#waline .wl-content > div") {
            for index in 0..nodes.length() {
                if let Some(node) = nodes.item(index) {
                    observer.observe(node.unchecked_ref());
                }
            }
        }
    });
}

pub fn mount() {
    watch_sizes();
    VIEW.with(|slot| {
        if let Some(observer) = slot.get() {
            observer.disconnect();
        }
        let Ok(Some(panel)) = document().query_selector("#waline [data-discussion]") else {
            return;
        };
        if panel.has_attribute("data-loaded") || panel.has_attribute("aria-busy") {
            return;
        }
        if let Some(observer) = slot.get() {
            observer.observe(&panel);
        } else {
            load(panel, 1, 0);
        }
    });
}

fn append(parent: &Element, tag: &str, class: &str, text: &str) -> Element {
    let node = document().create_element(tag).unwrap();
    node.set_class_name(class);
    if !text.is_empty() {
        let display: String = SYMBOLS.with(|pattern| {
            JsString::from(text)
                .replace_by_pattern(pattern, "[emoji]")
                .into()
        });
        node.set_text_content(Some(&display));
    }
    parent.append_child(&node).unwrap();
    node
}

fn control(parent: &Element, title: &str, page: u32, sort: usize) -> Element {
    let button = append(parent, "button", "discussion-action", title);
    let _ = button.set_attribute("data-comment-page", &page.to_string());
    let _ = button.set_attribute("data-sort", &sort.to_string());
    button
}

fn load(panel: Element, page: u32, sort: usize) {
    let Some(path) = panel
        .parent_element()
        .and_then(|p| p.get_attribute("data-path"))
    else {
        return;
    };
    let Some((_, ordering)) = SORT.get(sort) else {
        return;
    };
    if page == 0 || panel.has_attribute("aria-busy") {
        return;
    }
    let path = js_sys::encode_uri_component(&path);
    let url = format!(
        "https://waline.iqwqi.win/api/comment?path={path}&pageSize=8&page={page}&lang=en-US&sortBy={ordering}"
    );
    let _ = panel.set_attribute("aria-busy", "true");
    let follow = panel.has_attribute("data-loaded");
    if !follow {
        panel.set_text_content(None);
        append(&panel, "p", "discussion-status", "Loading comments…");
    }
    spawn_local(async move {
        let response = crate::fetch::read(url).await.and_then(|s| JSON::parse(&s));
        let _ = panel.remove_attribute("aria-busy");
        // Navigation can detach this article while another list is loading.
        // Never look up the destination by id after awaiting the response.
        if !panel.is_connected() {
            if !follow {
                panel.set_text_content(None);
            }
            return;
        }
        panel.set_text_content(None);
        if let Some(data) = response
            .ok()
            .filter(|r| number(r, "errno") == 0)
            .map(|r| get(&r, "data"))
            && let Ok(rows) = get(&data, "data").dyn_into::<Array>()
        {
            render(&panel, &data, rows, page, sort);
            let _ = panel.set_attribute("data-loaded", "");
        } else {
            append(&panel, "p", "discussion-status", "Couldn’t load comments.");
            control(&panel, "Try again", page, sort);
        }
        watch_sizes();
        if follow {
            panel.scroll_into_view();
        }
    });
}

fn get(object: &JsValue, key: &str) -> JsValue {
    Reflect::get(object, &key.into()).unwrap_or(JsValue::UNDEFINED)
}
fn number(object: &JsValue, key: &str) -> u32 {
    get(object, key).as_f64().unwrap_or_default() as u32
}
fn text(object: &JsValue, key: &str) -> String {
    get(object, key).as_string().unwrap_or_default()
}

fn render(panel: &Element, data: &JsValue, rows: Array, page: u32, sort: usize) {
    let count = number(data, "count");
    let title = match count {
        0 => "Comments".into(),
        1 => "1 Comment".into(),
        _ => format!("{count} Comments"),
    };
    let head = append(panel, "div", "discussion-head", "");
    append(&head, "h2", "wl-count", &title);
    let actions = append(&head, "div", "wl-sort", "");
    for (index, (label, _)) in SORT.iter().enumerate() {
        let button = control(&actions, label, 1, index);
        let _ = button.set_attribute("aria-pressed", if index == sort { "true" } else { "false" });
    }
    if rows.length() == 0 {
        append(panel, "p", "discussion-status", "No comments yet.");
    }
    for item in rows.iter() {
        let card = comment(panel, &item, None);
        if let Ok(replies) = get(&item, "children").dyn_into::<Array>()
            && replies.length() > 0
        {
            let count = replies.length();
            let details = append(&card, "details", "wl-thread", "");
            let summary = append(&details, "summary", "comment-thread-toggle", "");
            let label = if count == 1 {
                "Show 1 reply".into()
            } else {
                format!("Show {count} replies")
            };
            append(&summary, "span", "thread-show", &label);
            append(&summary, "span", "thread-hide", "Hide replies");
            let mut group = details;
            for (i, reply) in replies.iter().enumerate() {
                if i > 0 && i % 5 == 0 {
                    group = append(&group, "details", "wl-thread", "");
                    append(&group, "summary", "comment-thread-toggle", "More replies");
                }
                let mut nick = text(&get(&reply, "reply_user"), "nick");
                if nick.is_empty() && number(&reply, "pid") == number(&item, "objectId") {
                    nick = text(&item, "nick");
                }
                comment(&group, &reply, Some(&nick));
            }
        }
    }
    let pages = number(data, "totalPages");
    if pages > 1 {
        let nav = append(panel, "nav", "discussion-pages", "");
        let _ = nav.set_attribute("aria-label", "Comment pages");
        if page > 1 {
            control(&nav, "Previous", page - 1, sort);
        }
        append(&nav, "span", "", &format!("{page} / {pages}"));
        if page < pages {
            control(&nav, "Next", page + 1, sort);
        }
    }
}

fn comment(parent: &Element, item: &JsValue, reply_to: Option<&str>) -> Element {
    let card = append(parent, "div", "wl-card", "");
    let id = number(item, "objectId");
    if id > 0 && document().get_element_by_id(&id.to_string()).is_none() {
        card.set_id(&id.to_string());
    }
    let head = append(&card, "div", "wl-head", "");
    let avatar = text(item, "avatar");
    if avatar.starts_with("https://avatars.githubusercontent.com/") {
        let img = append(&head, "img", "wl-avatar", "");
        let _ = img.set_attribute("alt", "");
        let _ = img.set_attribute("loading", "lazy");
        let _ = img.set_attribute("referrerpolicy", "no-referrer");
        let _ = img.set_attribute("src", &avatar);
    }
    append(&head, "strong", "wl-nick", &text(item, "nick"));
    if text(item, "type") == "administrator" {
        append(&head, "span", "wl-badge", "Admin");
    }
    if get(item, "sticky").is_truthy() {
        append(&head, "span", "wl-badge", "Pinned");
    }
    if let Some(ms) = get(item, "time").as_f64().filter(|ms| ms.abs() <= 8.64e15) {
        let date = js_sys::Date::new(&ms.into());
        append(
            &head,
            "time",
            "wl-time",
            &format!(
                "{}-{:02}-{:02}",
                date.get_full_year(),
                date.get_month() + 1,
                date.get_date()
            ),
        );
    }
    if let Some(name) = reply_to.filter(|s| !s.is_empty()) {
        let pid = number(item, "pid");
        let parent = document()
            .get_element_by_id(&pid.to_string())
            .filter(|p| p.class_list().contains("wl-card"));
        let reference = append(
            &card,
            if parent.is_some() { "a" } else { "span" },
            "comment-reply-reference",
            "",
        );
        append(&reference, "strong", "", &format!("Replying to {name}"));
        if let Some(parent) = parent {
            let _ = reference.set_attribute("href", &format!("#{pid}"));
            let excerpt = parent
                .query_selector(":scope > .wl-content")
                .ok()
                .flatten()
                .and_then(|el| el.text_content())
                .unwrap_or_default();
            let preview: String = excerpt.chars().take(96).collect();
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
    }
    let (message, image) = public_text(&text(item, "comment"));
    let original = text(item, "orig");
    let wrapper = append(&card, "div", "wl-content", "");
    let body = append(
        &wrapper,
        "div",
        "",
        if message.is_empty() {
            &original
        } else {
            &message
        },
    );
    if let Some(data) = image {
        let img = append(&body, "img", "wl-image", "");
        let _ = img.set_attribute("alt", "Comment attachment");
        let _ = img.set_attribute("loading", "lazy");
        let _ = img.set_attribute("src", &data);
    }
    let fold = append(
        &card,
        "button",
        "discussion-action comment-fold-button",
        "Read more",
    );
    let _ = fold.set_attribute("aria-expanded", "false");
    let _ = fold.set_attribute("hidden", "");
    card
}

// Anonymous reads contain rendered HTML and no original Markdown. Discard all
// markup rather than inserting it. Only allow inline raster attachments.
fn public_text(html: &str) -> (String, Option<String>) {
    let mut text = String::new();
    let mut image = None;
    let mut parts = html.split('<');
    text.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let Some((tag, rest)) = part.split_once('>') else {
            continue;
        };
        if matches!(tag, "/p" | "/li" | "br" | "br/" | "br /") {
            text.push('\n');
        } else if tag.starts_with("img ") && !tag.contains("wl-emoji") {
            if let Some(src) = tag
                .split_once("src=\"")
                .and_then(|(_, s)| s.split_once('"'))
                .map(|(s, _)| s)
                && let Some((kind, payload)) = src.split_once(";base64,")
                && matches!(
                    kind,
                    "data:image/png" | "data:image/jpeg" | "data:image/webp"
                )
                && payload.len() <= 1_500_000
                && payload
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
                && image.is_none()
            {
                image = Some(src.into());
            } else {
                text.push_str("[Image]");
            }
        }
        text.push_str(rest);
    }
    (
        text.trim()
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&"),
        image,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_messages_are_text_and_never_load_external_attachments() {
        let (text, image) = public_text(
            r#"<p>1 &lt; 2<br>line<img class="wl-emoji" src="https://example.org/icon"></p><img src="https://example.org/photo">"#,
        );
        assert_eq!(text, "1 < 2\nline\n[Image]");
        assert_eq!(image, None);
        assert_eq!(
            public_text(r#"<img src="data:image/jpeg;base64,AA==">"#)
                .1
                .as_deref(),
            Some("data:image/jpeg;base64,AA==")
        );
        assert!(
            public_text(r#"<img src="data:image/svg+xml;base64,AA==">"#)
                .1
                .is_none()
        );
    }
}
