//! Prepare linked pages after load and let the chosen route jump the queue.
//! Hints never execute a destination or gate navigation.
mod background;
pub(super) use background::install;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

struct Hint {
    url: String,
    cors: bool,
}

impl Hint {
    fn link(&self) -> Option<Element> {
        // A press may precede the queue, or arrive while a hint is in flight.
        let id = format!("home-prefetch:{}", self.url);
        if document().get_element_by_id(&id).is_some() {
            return None;
        }
        let link = document().create_element("link").ok()?;
        link.set_id(&id);
        link.set_attribute("rel", "prefetch").ok()?;
        if self.cors {
            link.set_attribute("crossorigin", "anonymous").ok()?;
        }
        link.set_attribute("href", &self.url).ok()?;
        Some(link)
    }
}

// Both deliberate selections and the background queue use exactly the same
// document URL, package version and CORS mode. A dozen cards share one reader.
#[derive(Default)]
struct Hints(Vec<Hint>);

impl Hints {
    fn add(&mut self, url: String, cors: bool) {
        if !self.0.iter().any(|hint| hint.url == url) {
            self.0.push(Hint { url, cors });
        }
    }

    fn package(&mut self, name: &str, modules: bool) {
        let Some(pkg) = by_id("home-module").get_attribute(&format!("data-{name}")) else {
            return;
        };
        if name != "search" {
            let sheet = if name == "profile" { "about" } else { name };
            self.add(format!("{pkg}/{sheet}.css"), false);
        }
        if modules {
            self.add(format!("{pkg}/{name}_bg.wasm"), true);
            self.add(format!("{pkg}/{name}.js"), true);
        }
    }

    fn destination(&mut self, url: String, section: &str, plan: Plan) {
        self.add(url, false);
        if plan == Plan::Inline {
            return;
        }
        let modules = plan == Plan::DocumentFirst;
        if section == "search" {
            self.package("reading", modules);
            if modules {
                self.add("/posts.json".into(), true);
                self.package("search", true);
            }
        } else {
            self.package(section, modules);
        }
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
    let plan = plan(section, ui::can_prefetch(Prefetch::Speculative));
    let mut hints = Hints::default();
    let posts = url == "/cs/" && plan == Plan::DocumentFirst;
    hints.destination(url, section, plan);
    // Only a deliberate visit to Posts should warm the compact reader body.
    // Direct article links still need their standalone HTML document.
    if posts
        && let Some(path) = by_id("home-module").get_attribute("data-first-post")
        && path.starts_with("/cs/posts/")
        && path.ends_with('/')
    {
        hints.add(ui::reader_resource(&path), true);
    }
    for hint in hints.0 {
        if let Some(link) = hint.link() {
            let _ = group.append_child(&link);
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
    use super::{Hints, Plan, plan, section};

    #[test]
    fn duplicate_destinations_keep_the_first_position_and_shared_assets_are_unique() {
        let mut hints = Hints::default();
        for item in ["/timer/", "/calendar/", "/calendar/", "/timer/"] {
            hints.destination(item.into(), section(item).unwrap(), Plan::Inline);
        }
        hints.add("/pkg/r.js".into(), true);
        hints.add("/pkg/r.js".into(), true);
        assert_eq!(hints.0.len(), 3);
        assert_eq!(hints.0[0].url, "/timer/");
        assert_eq!(hints.0[1].url, "/calendar/");
        assert!(hints.0[2].cors);
    }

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
