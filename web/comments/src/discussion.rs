//! List requests, root cards and the lifetime of the mounted discussion.
mod anchor;
mod content;
mod replies;
use crate::{
    api::{self, get},
    composer, reactions, session,
};
use js_sys::{Array, JsString, RegExp};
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
            if entry.is_intersecting()
                && panel.is_connected()
                && !panel.has_attribute("data-loaded")
            {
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
    listen(&document(), "reader:comment", |_| mount());
    listen(&document(), "click", |event| {
        let Some(target) = event.target().and_then(|x| x.dyn_into::<Element>().ok()) else {
            return;
        };
        let Ok(Some(panel)) = target.closest("#waline [data-discussion]") else {
            return;
        };
        if let Ok(Some(summary)) = target.closest(".comment-thread-toggle") {
            if let Some(details) = summary.parent_element()
                && summary.next_element_sibling().is_none()
            {
                replies::open(&details, 1);
                watch_sizes();
            }
            return;
        }
        // A click may land on the SVG path or the number inside a button.
        let Ok(Some(target)) = target.closest("button") else {
            return;
        };
        if let Some(id) = attr_id(&target, "data-like") {
            reactions::toggle(target, panel, id);
            return;
        }
        if let Some(page) = attr_id(&target, "data-reply-page")
            && let Ok(Some(details)) = target.closest(".wl-thread")
            && let Some(first) = replies::open(&details, page)
        {
            watch_sizes();
            anchor::focus(&first);
            return;
        }
        if let Some(id) = attr_id(&target, "data-reply")
            && let Some(root) = attr_id(&target, "data-root")
            && let Some(nick) = target.get_attribute("data-nick")
        {
            composer::reply(id, root, &nick);
            return;
        }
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

fn attr_id(node: &Element, name: &str) -> Option<u32> {
    node.get_attribute(name)?.parse().ok()
}

pub fn refresh() {
    if let Ok(Some(panel)) = document().query_selector("#waline [data-discussion]") {
        let _ = panel.remove_attribute("data-loaded");
        let _ = panel.remove_attribute("aria-busy");
        panel.set_text_content(None);
        load(panel, 1, 0);
    }
}

pub fn mount() {
    VIEW.with(|slot| {
        if let Some(observer) = slot.get() {
            observer.disconnect();
        }
        let Ok(Some(panel)) = document().query_selector("#waline [data-discussion]") else {
            return;
        };
        if panel
            .get_attribute("data-epoch")
            .is_some_and(|epoch| epoch != api::epoch())
        {
            panel.set_text_content(None);
            let _ = panel.remove_attribute("data-loaded");
            let _ = panel.remove_attribute("aria-busy");
            let _ = panel.remove_attribute("data-epoch");
        }
        if panel.has_attribute("aria-busy") {
            return;
        }
        if panel.has_attribute("data-loaded") {
            anchor::follow(&panel);
        } else if panel.has_attribute("data-comment-target")
            || ui::window().location().hash().as_deref() == Ok("#waline")
        {
            load(panel, 1, 0);
        } else if let Some(observer) = slot.get() {
            observer.observe(&panel);
        } else {
            load(panel, 1, 0);
        }
    });
    watch_sizes();
}

fn display_text(text: &str) -> String {
    SYMBOLS.with(|pattern| {
        JsString::from(text)
            .replace_by_pattern(pattern, "[emoji]")
            .into()
    })
}

fn append(parent: &Element, tag: &str, class: &str, text: &str) -> Element {
    let node = document().create_element(tag).unwrap();
    node.set_class_name(class);
    if !text.is_empty() {
        node.set_text_content(Some(&display_text(text)));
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
    let epoch = api::epoch();
    let _ = panel.set_attribute("data-epoch", &epoch);
    let _ = panel.set_attribute("aria-busy", "true");
    let follow = panel.has_attribute("data-loaded");
    if !follow {
        panel.set_text_content(None);
        append(&panel, "p", "discussion-status", "Loading comments…");
    }
    spawn_local(async move {
        let response = api::list(&path, page, ordering).await;
        if panel.get_attribute("data-epoch").as_deref() != Some(&epoch) {
            return;
        }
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
        if let Ok(data) = response
            && let Ok(rows) = get(&data, "data").dyn_into::<Array>()
        {
            render(&panel, &data, rows, page, sort);
            watch_sizes();
            if panel.has_attribute("data-comment-target") {
                anchor::follow(&panel);
            } else if follow {
                anchor::focus(&panel);
            }
        } else {
            let _ = panel.remove_attribute("data-loaded");
            append(&panel, "p", "discussion-status", "Couldn’t load comments.");
            let retry = control(&panel, "Try again", page, sort);
            if let Some(id) = panel.get_attribute("data-comment-target") {
                let _ = retry.set_attribute("data-retry-fragment", &format!("#{id}"));
            }
            if follow || panel.has_attribute("data-comment-target") {
                anchor::focus(&panel);
            }
        }
    });
}

fn number(object: &JsValue, key: &str) -> u32 {
    let value = get(object, key);
    value
        .as_f64()
        .map(|n| n as u32)
        .or_else(|| value.as_string()?.parse().ok())
        .unwrap_or_default()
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
    if session::user().is_some_and(|u| u.admin) {
        let admin = append(&head, "a", "discussion-action", "Manage comments");
        let _ = admin.set_attribute("href", "https://waline.iqwqi.win/ui");
        let _ = admin.set_attribute("target", "_blank");
        let _ = admin.set_attribute("rel", "noopener noreferrer");
    }
    let actions = append(&head, "div", "wl-sort", "");
    for (index, (label, _)) in SORT.iter().enumerate() {
        let button = control(&actions, label, 1, index);
        let _ = button.set_attribute("aria-pressed", if index == sort { "true" } else { "false" });
    }
    if rows.length() == 0 {
        append(panel, "p", "discussion-status", "No comments yet.");
    }
    for item in rows.iter() {
        let root = number(&item, "objectId");
        let card = comment(panel, &item, root);
        if let Ok(replies) = get(&item, "children").dyn_into::<Array>()
            && replies.length() > 0
        {
            replies::attach(&card, root, replies);
        }
    }
    let pages = number(data, "totalPages");
    let _ = panel.set_attribute("data-loaded", &page.to_string());
    let _ = panel.set_attribute("data-pages", &pages.to_string());
    let _ = panel.set_attribute("data-sort", &sort.to_string());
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

fn icon_button(parent: &Element, title: &str, path: &str) -> Element {
    const SVG: Option<&str> = Some("http://www.w3.org/2000/svg");
    let button = append(parent, "button", "wl-action", "");
    let _ = button.set_attribute("type", "button");
    let _ = button.set_attribute("title", title);
    let _ = button.set_attribute("aria-label", title);
    let svg = document().create_element_ns(SVG, "svg").unwrap();
    let _ = svg.set_attribute("viewBox", "0 0 24 24");
    let _ = svg.set_attribute("aria-hidden", "true");
    let icon = document().create_element_ns(SVG, "path").unwrap();
    let _ = icon.set_attribute("d", path);
    svg.append_child(&icon).unwrap();
    button.append_child(&svg).unwrap();
    button
}

fn comment(parent: &Element, item: &JsValue, root: u32) -> Element {
    let card = append(parent, "div", "wl-card", "");
    let id = number(item, "objectId");
    if id > 0 && document().get_element_by_id(&id.to_string()).is_none() {
        card.set_id(&id.to_string());
    }
    let head = append(&card, "div", "wl-head", "");
    let avatar = text(item, "avatar");
    if session::safe_avatar(&avatar) {
        let img = append(&head, "img", "wl-avatar", "");
        let _ = img.set_attribute("alt", "");
        let _ = img.set_attribute("loading", "lazy");
        let _ = img.set_attribute("referrerpolicy", "no-referrer");
        let _ = img.set_attribute("src", &avatar);
    }
    let nick = text(item, "nick");
    append(&head, "strong", "wl-nick", &nick);
    if text(item, "type") == "administrator" {
        append(&head, "span", "wl-badge", "Admin");
    } else if session::user().is_some_and(|u| u.id == number(item, "user_id")) {
        append(&head, "span", "wl-badge", "You");
    }
    if text(item, "status") == "waiting" {
        append(&head, "span", "wl-badge", "Pending review");
    }
    if get(item, "sticky").is_truthy() {
        append(&head, "span", "wl-badge", "Pinned");
    }
    let meta = append(&head, "div", "discussion-meta", "");
    if let Some(ms) = get(item, "time").as_f64().filter(|ms| ms.abs() <= 8.64e15) {
        let date = js_sys::Date::new(&ms.into());
        append(
            &meta,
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
    if id > 0 && root > 0 {
        let tools = append(&meta, "div", "discussion-tools", "");
        let like = icon_button(
            &tools,
            "Like",
            "M12 21C8 18.5 2 14 2 8.5a5.5 5.5 0 0 1 10-3 5.5 5.5 0 0 1 10 3C22 14 16 18.5 12 21Z",
        );
        append(&like, "span", "wl-like-count", "");
        reactions::init(&like, id, number(item, "like"));
        let reply = icon_button(&tools, "Reply", "M2 3h20v15H12l-6 4v-4H2ZM7 8h10M7 13h6");
        let _ = reply.set_attribute("data-reply", &id.to_string());
        let _ = reply.set_attribute("data-root", &root.to_string());
        let _ = reply.set_attribute("data-nick", &nick);
        if !nick.is_empty() {
            let _ = reply.set_attribute("aria-label", &format!("Reply to {nick}"));
        }
        let status = append(&card, "div", "discussion-error", "");
        let _ = status.set_attribute("role", "status");
    }
    let wrapper = append(&card, "div", "wl-content", "");
    let body = append(&wrapper, "div", "", "");
    content::render(&body, &text(item, "comment"), &text(item, "orig"));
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
