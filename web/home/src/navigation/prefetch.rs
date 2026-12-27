//! Overlap the chosen page with the dock motion. These hints do not execute
//! the destination, and a browser that ignores them still navigates normally.
use ui::{Prefetch, by_id, document, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, HtmlAnchorElement, HtmlTemplateElement};

fn section(path: &str) -> Option<&'static str> {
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

#[derive(Debug, PartialEq, Eq)]
enum Plan {
    Inline,
    DocumentAndStyle,
    DocumentFirst,
}

fn plan(section: &str, speculative: bool) -> Plan {
    match section {
        "timer" | "calendar" | "article" => Plan::Inline,
        _ if !speculative => Plan::DocumentAndStyle,
        _ => Plan::DocumentFirst,
    }
}

pub(super) fn clear() {
    if let Some(hints) = document().get_element_by_id(ID) {
        hints.remove();
    }
}

pub(super) fn cancel_press() {
    // After the click the dock owns the hints until navigation or reset.
    if let Some(group) = document().get_element_by_id(ID)
        && !by_id("navCard").has_attribute("aria-busy")
    {
        group.remove();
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

pub(super) fn target(link: &HtmlAnchorElement) -> Option<(String, &'static str)> {
    let path = link.pathname();
    let section = section(&path)?;
    (link.origin() == window().location().origin().ok()?).then(|| (path + &link.search(), section))
}

pub(super) fn prepare((url, section): (String, &str), kind: Prefetch) {
    let doc = document();
    if !ui::can_prefetch(kind) {
        clear();
        return;
    }
    if let Some(previous) = doc.get_element_by_id(ID) {
        if previous.get_attribute("data-url").as_deref() == Some(url.as_str()) {
            return;
        }
        previous.remove();
    }
    let Ok(group) = doc.create_element("div") else {
        return;
    };
    group.set_id(ID);
    let _ = group.set_attribute("hidden", "");
    let _ = group.set_attribute("data-url", &url);
    // Start HTML before the module queue, including on single-package pages.
    hint(&group, &url, false);
    let plan = plan(
        section,
        kind == Prefetch::Speculative || ui::can_prefetch(Prefetch::Speculative),
    );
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
    if kind == Prefetch::Speculative {
        // Releasing outside the link need not deliver a click or pointercancel.
        // Never expire another press or a committed navigation.
        let expiry = Closure::once_into_js(move || {
            if group.is_connected() {
                cancel_press();
            }
        });
        let _ = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(expiry.unchecked_ref(), 1_500);
    }
}

#[cfg(test)]
mod tests {
    use super::{Plan, plan, section};

    #[test]
    fn prioritize_documents_for_all_destinations_and_limit_weak_links() {
        for name in ["article", "calendar", "timer"] {
            assert_eq!(plan(name, true), Plan::Inline);
            assert_eq!(plan(name, false), Plan::Inline);
        }
        for name in ["search", "gallery", "profile", "reading"] {
            assert_eq!(plan(name, true), Plan::DocumentFirst);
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
