//! Overlap the chosen page with the dock motion. These hints do not execute
//! the destination, and a browser that ignores them still navigates normally.
use ui::{by_id, document};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlTemplateElement};

pub(super) fn section(path: &str) -> Option<&'static str> {
    match path {
        "/timer/" => Some("timer"),
        "/calendar/" => Some("calendar"),
        "/gallery/" => Some("gallery"),
        "/about/" => Some("profile"),
        "/search/" => Some("search"),
        "/archives/" | "/series/" | "/projects/" => Some("reading"),
        _ if ["/cs/", "/poetry/", "/tags/"]
            .iter()
            .any(|prefix| path.starts_with(prefix)) =>
        {
            Some("reading")
        }
        _ => None,
    }
}

const ID: &str = "destination-prefetch";

pub(super) fn clear() {
    if let Some(hints) = document().get_element_by_id(ID) {
        hints.remove();
    }
}

fn hint(group: &Element, url: &str, cors: bool) {
    let Ok(link) = document().create_element("link") else {
        return;
    };
    let _ = link.set_attribute("rel", "prefetch");
    if cors {
        let _ = link.set_attribute("crossorigin", "anonymous");
    }
    let _ = link.set_attribute("href", url);
    let _ = group.append_child(&link);
}

fn module(group: &Element, name: &str) {
    let Some(pkg) = by_id("home-module").get_attribute(&format!("data-{name}")) else {
        return;
    };
    if name != "search" {
        let sheet = if name == "profile" { "about" } else { name };
        hint(group, &format!("{pkg}/{sheet}.css"), false);
    }
    hint(group, &format!("{pkg}/{name}_bg.wasm"), true);
    hint(group, &format!("{pkg}/{name}.js"), true);
}

pub(super) fn prepare(url: &str, section: &str) {
    let doc = document();
    if let Some(previous) = doc.get_element_by_id(ID) {
        if previous.get_attribute("data-url").as_deref() == Some(url) {
            return;
        }
        previous.remove();
    }
    if !ui::can_prefetch() {
        return;
    }
    let Ok(group) = doc.create_element("div") else {
        return;
    };
    group.set_id(ID);
    let _ = group.set_attribute("hidden", "");
    let _ = group.set_attribute("data-url", url);
    hint(&group, url, false);
    if section == "search" {
        // Search mounts inside the reader and uses its own index.
        module(&group, "reading");
        hint(&group, "/posts.json", true);
    }
    // The timer and calendar already contain their complete application.
    if !matches!(section, "timer" | "calendar") {
        module(&group, section);
    }
    if section == "gallery"
        && let Some(template) = doc
            .get_element_by_id("gallery-thumbnail")
            .and_then(|node| node.dyn_into::<HtmlTemplateElement>().ok())
        && let Ok(photo) = template.content().clone_node_with_deep(true)
    {
        let _ = group.append_child(&photo);
    }
    let _ = doc.body().unwrap().append_child(&group);
}

#[cfg(test)]
mod tests {
    use super::section;

    #[test]
    fn only_home_destinations_select_an_entry() {
        for path in [
            "/cs/",
            "/cs/posts/post/",
            "/tags/c%2B%2B/",
            "/projects/",
            "/poetry/",
            "/series/",
            "/archives/",
        ] {
            assert_eq!(section(path), Some("reading"));
        }
        assert_eq!(section("/about/"), Some("profile"));
        assert_eq!(section("/search/"), Some("search"));
        for path in [
            "/",
            "/diagnostics/",
            "/timer/settings/",
            "/projects/java/car-sales-management-system/",
            "/unknown/",
        ] {
            assert_eq!(section(path), None);
        }
    }
}
