//! Overlap the chosen page with the dock motion. These hints do not execute
//! the destination, and a browser that ignores them still navigates normally.
use ui::{by_id, document, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, HtmlTemplateElement};

pub(super) fn section(path: &str) -> Option<&'static str> {
    match path {
        "/timer/" => Some("timer"),
        "/calendar/" => Some("calendar"),
        _ if path.starts_with("/cs/posts/") => Some("article"),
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
// Single-package pages can finish their modules within the dock animation.
const PACKAGE_LEAD_MS: i32 = 130;

#[derive(Debug, PartialEq, Eq)]
enum Plan {
    Inline,
    DocumentAndStyle,
    DocumentFirst,
    PackageFirst,
}

fn plan(section: &str, speculative: bool) -> Plan {
    match section {
        "timer" | "calendar" | "article" => Plan::Inline,
        _ if !speculative => Plan::DocumentAndStyle,
        // Multiple packages or photos can outlive the motion. Start the
        // destination document before those requests fill the queue.
        "search" | "gallery" => Plan::DocumentFirst,
        _ => Plan::PackageFirst,
    }
}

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

fn package(group: &Element, name: &str, modules: bool) {
    let Some(pkg) = by_id("home-module").get_attribute(&format!("data-{name}")) else {
        return;
    };
    if name != "search" {
        let sheet = if name == "profile" { "about" } else { name };
        hint(group, &format!("{pkg}/{sheet}.css"), false);
    }
    if modules {
        hint(group, &format!("{pkg}/{name}_bg.wasm"), true);
        hint(group, &format!("{pkg}/{name}.js"), true);
    }
}

pub(super) fn prepare(url: &str, section: &str) {
    let doc = document();
    if !ui::can_prefetch(ui::Prefetch::Intent) {
        clear();
        return;
    }
    if let Some(previous) = doc.get_element_by_id(ID) {
        if previous.get_attribute("data-url").as_deref() == Some(url) {
            return;
        }
        previous.remove();
    }
    let Ok(group) = doc.create_element("div") else {
        return;
    };
    group.set_id(ID);
    let _ = group.set_attribute("hidden", "");
    let _ = group.set_attribute("data-url", url);
    let plan = plan(section, ui::can_prefetch(ui::Prefetch::Speculative));
    if plan != Plan::PackageFirst {
        hint(&group, url, false);
    }
    if plan != Plan::Inline {
        let modules = plan != Plan::DocumentAndStyle;
        if section == "search" {
            // Search mounts inside the reader and uses its own index.
            package(&group, "reading", modules);
            if modules {
                hint(&group, "/posts.json", true);
                package(&group, "search", true);
            }
        } else {
            package(&group, section, modules);
        }
    }
    if plan == Plan::DocumentFirst
        && section == "gallery"
        && let Some(template) = doc
            .get_element_by_id("gallery-thumbnail")
            .and_then(|node| node.dyn_into::<HtmlTemplateElement>().ok())
        && let Ok(photo) = template.content().clone_node_with_deep(true)
    {
        let _ = group.append_child(&photo);
    }
    let _ = doc.body().unwrap().append_child(&group);
    if plan == Plan::PackageFirst {
        let page = Closure::once_into_js(move || {
            // A different card may have replaced this group in the meantime.
            if group.is_connected()
                && ui::can_prefetch(ui::Prefetch::Intent)
                && let Some(url) = group.get_attribute("data-url")
            {
                hint(&group, &url, false);
            }
        });
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(
            page.unchecked_ref(),
            PACKAGE_LEAD_MS,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Plan, plan, section};

    #[test]
    fn prioritize_documents_with_multiple_downloads_and_limit_weak_links() {
        for name in ["article", "calendar", "timer"] {
            assert_eq!(plan(name, true), Plan::Inline);
            assert_eq!(plan(name, false), Plan::Inline);
        }
        for name in ["search", "gallery"] {
            assert_eq!(plan(name, true), Plan::DocumentFirst);
            assert_eq!(plan(name, false), Plan::DocumentAndStyle);
        }
        for name in ["profile", "reading"] {
            assert_eq!(plan(name, true), Plan::PackageFirst);
            assert_eq!(plan(name, false), Plan::DocumentAndStyle);
        }
    }

    #[test]
    fn only_home_destinations_select_an_entry() {
        for path in [
            "/cs/",
            "/tags/c%2B%2B/",
            "/projects/",
            "/poetry/",
            "/series/",
            "/archives/",
        ] {
            assert_eq!(section(path), Some("reading"));
        }
        assert_eq!(section("/cs/posts/post/"), Some("article"));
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
