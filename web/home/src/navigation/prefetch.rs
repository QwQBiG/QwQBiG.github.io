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
    StyleFirst,
    SmallFirst,
    WasmFirst,
    StyleOrBindings,
}

enum Asset {
    Style,
    Wasm,
    Bindings,
}

impl Plan {
    fn assets(self) -> &'static [Asset] {
        use Asset::*;
        match self {
            Self::Inline => &[],
            Self::DocumentAndStyle => &[Style],
            Self::StyleFirst => &[Style, Wasm, Bindings],
            Self::SmallFirst => &[Style, Bindings, Wasm],
            Self::WasmFirst => &[Wasm, Style, Bindings],
            Self::StyleOrBindings => &[Style, Bindings],
        }
    }
}

// The compressed homepage and reader binary are comparable in size. Use
// body transfer time only: a slow DNS lookup says little about a warm socket.
fn home_transfer_ms() -> Option<f64> {
    let nav = window()
        .performance()?
        .get_entries_by_type("navigation")
        .get(0);
    let time = |key: &str| js_sys::Reflect::get(&nav, &key.into()).ok()?.as_f64();
    let start = time("responseStart")?;
    let end = time("responseEnd")?;
    (start > 0. && end > start).then_some(end - start)
}

// If the binary is unlikely to finish even with a head start, finish the
// small shared files first. Do not add bindings on top of a slow CSS read.
fn reader_plan(transfer: Option<f64>, background: bool) -> Plan {
    const DOCK_MS: f64 = 450.;
    match transfer {
        Some(ms) if ms > 2. * DOCK_MS => {
            if background {
                Plan::SmallFirst
            } else {
                Plan::DocumentAndStyle
            }
        }
        Some(ms) if ms > DOCK_MS && !background => Plan::StyleOrBindings,
        Some(ms) if ms > DOCK_MS => Plan::WasmFirst,
        _ => Plan::StyleFirst,
    }
}

fn plan(section: &str, speculative: bool) -> Plan {
    match section {
        "timer" | "calendar" | "article" => Plan::Inline,
        _ if !speculative => Plan::DocumentAndStyle,
        _ => Plan::StyleFirst,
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

    // The document is always first. During a short press budget, spend
    // one more request on CSS, or on bindings if CSS is already covered.
    fn select(&self, plan: Plan, mut issue: impl FnMut(&Hint) -> bool) {
        for (index, hint) in self.0.iter().enumerate() {
            if issue(hint) && index > 0 && plan == Plan::StyleOrBindings {
                break;
            }
        }
    }

    fn package(&mut self, name: &str, plan: Plan) {
        let Some(pkg) = by_id("home-module").get_attribute(&format!("data-{name}")) else {
            return;
        };
        self.assets(&pkg, name, plan);
    }

    fn assets(&mut self, pkg: &str, name: &str, plan: Plan) {
        for asset in plan.assets() {
            match asset {
                Asset::Style if name == "search" => continue,
                Asset::Style => {
                    let sheet = if name == "profile" { "about" } else { name };
                    self.add(format!("{pkg}/{sheet}.css"), false);
                }
                Asset::Wasm => self.add(format!("{pkg}/{name}_bg.wasm"), true),
                Asset::Bindings => self.add(format!("{pkg}/{name}.js"), true),
            }
        }
    }

    fn destination(&mut self, url: String, section: &str, plan: Plan) {
        self.add(url, false);
        if plan == Plan::Inline {
            return;
        }
        if section == "search" {
            self.package("reading", plan);
            if plan == Plan::StyleFirst {
                self.add("/posts.json".into(), true);
                self.package("search", plan);
            }
        } else {
            self.package(section, plan);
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
    let speculative = ui::can_prefetch(Prefetch::Speculative);
    let plan = if section == "reading" && speculative {
        reader_plan(home_transfer_ms(), false)
    } else {
        plan(section, speculative)
    };
    let mut hints = Hints::default();
    let posts = url == "/cs/" && plan == Plan::StyleFirst;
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
    hints.select(plan, |hint| {
        hint.link()
            .is_some_and(|link| group.append_child(&link).is_ok())
    });
    if plan == Plan::StyleFirst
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
    use super::{Hints, Plan, plan, reader_plan, section};

    #[test]
    fn give_the_reader_a_head_start_only_when_there_is_time() {
        use Plan::*;
        for (transfer, queued, pressed) in [
            (None, StyleFirst, StyleFirst),
            (Some(200.), StyleFirst, StyleFirst),
            (Some(450.), StyleFirst, StyleFirst),
            (Some(650.), WasmFirst, StyleOrBindings),
            (Some(900.), WasmFirst, StyleOrBindings),
            (Some(901.), SmallFirst, DocumentAndStyle),
            (Some(1200.), SmallFirst, DocumentAndStyle),
        ] {
            assert_eq!(reader_plan(transfer, true), queued);
            assert_eq!(reader_plan(transfer, false), pressed);
        }
    }

    #[test]
    fn the_two_initial_slots_hold_the_list_and_its_largest_dependency() {
        let mut hints = Hints::default();
        hints.add("/cs/".into(), false);
        hints.assets("/r", "reading", Plan::WasmFirst);
        hints.assets("/r", "reading", Plan::StyleFirst);
        let paths: Vec<_> = hints.0.iter().map(|h| (h.url.as_str(), h.cors)).collect();
        assert_eq!(
            paths,
            [
                ("/cs/", false),
                ("/r/reading_bg.wasm", true),
                ("/r/reading.css", false),
                ("/r/reading.js", true)
            ]
        );
        let mut press = Hints::default();
        press.assets("/r", "reading", Plan::StyleOrBindings);
        assert_eq!(press.0.len(), 2);
        assert_eq!(press.0[0].url, "/r/reading.css");
        assert_eq!(press.0[1].url, "/r/reading.js");
        assert!(press.0[1].cors);
    }

    #[test]
    fn a_limited_press_adds_only_the_first_missing_asset_after_the_document() {
        let mut hints = Hints::default();
        hints.add("/cs/".into(), false);
        hints.assets("/r", "reading", Plan::StyleOrBindings);
        for (covered, expected) in [
            ("", vec!["/cs/", "/r/reading.css"]),
            ("/cs/", vec!["/r/reading.css"]),
            ("/r/reading.css", vec!["/cs/", "/r/reading.js"]),
        ] {
            let mut issued = Vec::new();
            hints.select(Plan::StyleOrBindings, |hint| {
                if hint.url == covered {
                    return false;
                }
                issued.push(hint.url.clone());
                true
            });
            assert_eq!(issued, expected);
        }
    }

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
            assert_eq!(plan(name, true), Plan::StyleFirst);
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
