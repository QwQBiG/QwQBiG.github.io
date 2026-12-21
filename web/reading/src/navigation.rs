//! Only replace the reading surface. The floating nav and animated body stay live.
//! Keep a few real DOM trees, including search marks, selections and folded code.
use crate::fetch;
use js_sys::{Object, Reflect};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    Document, DomParser, Element, Event, FocusOptions, HtmlAnchorElement, HtmlElement,
    IntersectionObserver, IntersectionObserverEntry, MouseEvent, ScrollBehavior, ScrollToOptions,
    SupportedType,
};

const SECTIONS: [&str; 6] = [
    "/cs/",
    "/poetry/",
    "/tags/",
    "/series/",
    "/archives/",
    "/search/",
];

// The public links encode plus signs in tag keys, while canonical URLs
// use literal plus signs. Never treat a space or a slash as a separator here.
fn canonical(path: &str) -> String {
    if path.starts_with("/tags/") {
        let path = path.replace("%2B", "+").replace("%2b", "+");
        format!("https://iqwqi.win{path}")
    } else {
        format!("https://iqwqi.win{path}")
    }
}

struct Page {
    visit: u32,
    path: String,
    main: Element,
    focus: Option<HtmlElement>,
    top: f64,
    columns: Vec<(Element, i32)>,
    title: String,
    description: String,
    og_type: String,
    robots: Option<Element>,
}
fn attr(doc: &Document, selector: &str, key: &str) -> Option<String> {
    doc.query_selector(selector).ok()??.get_attribute(key)
}
impl Page {
    fn capture(doc: &Document, path: String) -> Option<Self> {
        let main = doc.query_selector("main[data-reader]").ok()??;
        let focus = doc
            .active_element()
            .filter(|e| main.contains(Some(e)))
            .and_then(|e| e.dyn_into().ok());
        Some(Self {
            visit: CURRENT.get(),
            path,
            main,
            focus,
            top: window().scroll_y().unwrap_or_default(),
            columns: Vec::new(),
            title: doc.title(),
            description: attr(doc, "meta[name=description]", "content")?,
            og_type: attr(doc, "meta[property='og:type']", "content")?,
            robots: doc.head()?.query_selector("meta[name=robots]").ok()?,
        })
    }
    fn parse(path: &str, text: &str, visit: u32) -> Option<Self> {
        let next = DomParser::new()
            .ok()?
            .parse_from_string(text, SupportedType::TextHtml)
            .ok()?;
        let css = "link[rel=stylesheet]";
        if attr(&next, css, "href")? != attr(&document(), css, "href")?
            || attr(&next, "link[rel=canonical]", "href")? != canonical(path)
        {
            return None;
        }
        let mut page = Self::capture(&next, path.to_owned())?;
        page.visit = visit;
        page.top = 0.;
        Some(page)
    }
    // Detaching the reader resets nested scrollports. Read them once on
    // departure, without binding a scroll listener to every inline formula.
    fn remember_columns(&mut self) {
        let Ok(ports) = self.main.query_selector_all(
            ".article-table-scroll, .article-table-region, .ip-header-wide, .article-math",
        ) else {
            return;
        };
        for i in 0..ports.length() {
            if let Some(node) = ports.item(i) {
                let port: Element = node.unchecked_into();
                let left = port.scroll_left();
                if left != 0 {
                    self.columns.push((port, left));
                }
            }
        }
    }

    fn activate(self) -> Option<()> {
        let doc = document();
        let mut old = Self::capture(&doc, PATH.with_borrow(Clone::clone))?;
        old.remember_columns();
        old.main.replace_with_with_node_1(&self.main).ok()?;
        // Keep the directive with its document, including cached Back visits.
        if let Some(meta) = &old.robots {
            meta.remove();
        }
        if let Some(meta) = &self.robots {
            doc.head()?.append_child(meta).ok()?;
        }
        BACK.with_borrow_mut(|pages| {
            pages.retain(|p| p.visit != old.visit);
            pages.push_front(old);
            pages.truncate(3);
        });
        CURRENT.set(self.visit);
        PATH.set(self.path.clone());
        doc.set_title(&self.title);
        let url = canonical(&self.path);
        for (selector, key, value) in [
            ("link[rel=canonical]", "href", url.as_str()),
            ("meta[property='og:url']", "content", &url),
            ("meta[property='og:type']", "content", &self.og_type),
            ("meta[name=description]", "content", &self.description),
            (
                "meta[property='og:description']",
                "content",
                &self.description,
            ),
            (
                "meta[name='twitter:description']",
                "content",
                &self.description,
            ),
            ("meta[property='og:title']", "content", &self.title),
            ("meta[name='twitter:title']", "content", &self.title),
        ] {
            if let Ok(Some(meta)) = doc.query_selector(selector) {
                let _ = meta.set_attribute(key, value);
            }
        }
        for section in SECTIONS {
            let selector = format!("#floatingNavCard .nav-link-item[href='{section}']");
            if let Ok(Some(link)) = doc.query_selector(&selector) {
                let active = self.path.starts_with(section);
                let _ = link.class_list().toggle_with_force("is-active", active);
                if active {
                    let _ = link.set_attribute("aria-current", "page");
                } else {
                    let _ = link.remove_attribute("aria-current");
                }
            }
        }
        crate::mount();
        for (port, left) in self.columns {
            port.set_scroll_left(left);
        }
        let restored = self.focus.as_ref().or_else(|| self.main.dyn_ref());
        if let Some(focus) = restored {
            let options = FocusOptions::new();
            options.set_prevent_scroll(true);
            RESTORING.set(true);
            let _ = focus.focus_with_options(&options);
            RESTORING.set(false);
        }
        let position = ScrollToOptions::new();
        position.set_top(self.top);
        position.set_behavior(ScrollBehavior::Instant);
        window().scroll_to_with_scroll_to_options(&position);
        Some(())
    }
}

thread_local! {
    static PATH: RefCell<String> = RefCell::new(window().location().pathname().unwrap_or_default());
    static BACK: RefCell<VecDeque<Page>> = const {RefCell::new(VecDeque::new())};
    static WARM: RefCell<VecDeque<(String, String)>> = const { RefCell::new(VecDeque::new()) };
    // Separate visits to the same article can have different search and fold state.
    static CURRENT: Cell<u32> = const{Cell::new(0)};
    static RESTORING: Cell<bool> = const{Cell::new(false)};
    static INTENT: Cell<u32> = const{Cell::new(0)};
}

// Keep the query per entry, including on reload or when the DOM cache evicts
// an old listing. Numeric state is still valid on unfiltered visits.
fn visit_id() -> Option<u32> {
    let state = window().history().ok()?.state().ok()?;
    let id = if state.is_object() {
        Reflect::get(&state, &"readerVisit".into()).ok()?
    } else {
        state
    };
    id.as_f64().map(|n| n as u32)
}

pub(crate) fn saved_query(key: &str) -> Option<String> {
    let state = window().history().ok()?.state().ok()?;
    Reflect::get(&state, &key.into()).ok()?.as_string()
}

pub(crate) fn remember_query(key: &str, value: &str) {
    let Ok(history) = window().history() else {
        return;
    };
    let state = history
        .state()
        .ok()
        .filter(JsValue::is_object)
        .unwrap_or_else(|| Object::new().into());
    let _ = Reflect::set(&state, &"readerVisit".into(), &CURRENT.get().into());
    let _ = Reflect::set(&state, &key.into(), &value.into());
    let _ = history.replace_state(&state, "");
}

fn reader_path(path: &str) -> bool {
    path.ends_with('/')
        && !path.contains(['?', '#'])
        && (SECTIONS.contains(&path)
            || path
                .strip_prefix("/tags/")
                .and_then(|key| key.strip_suffix('/'))
                .is_some_and(|key| !matches!(key, "" | "." | "..") && !key.contains('/'))
            || ["/cs/posts/", "/poetry/posts/", "/poetry/genres/"]
                .iter()
                .any(|prefix| path.starts_with(prefix) && path.len() > prefix.len()))
}

fn destination(event: &Event) -> Option<String> {
    link_path(
        event
            .target()?
            .dyn_into::<Element>()
            .ok()?
            .closest("a[href]")
            .ok()??,
    )
}

fn link_path(el: Element) -> Option<String> {
    let link = el.dyn_into::<HtmlAnchorElement>().ok()?;
    let path = link.pathname();
    if !link.target().is_empty()
        || link.has_attribute("download")
        || !link.search().is_empty()
        || !link.hash().is_empty()
        || link.origin() != window().location().origin().ok()?
        || !reader_path(&path)
        || PATH.with_borrow(|current| current == &path)
    {
        return None;
    }
    Some(path)
}

fn advance() -> u32 {
    let id = INTENT.get().wrapping_add(1);
    INTENT.set(id);
    id
}
fn warm(event: Event) {
    if RESTORING.get() {
        return;
    }
    if let Some(path) = destination(&event) {
        prefetch(path);
    }
}

fn prefetch(path: String) {
    if WARM.with_borrow(|p| p.iter().any(|(cached, _)| cached == &path)) {
        return;
    }
    let id = INTENT.get();
    spawn_local(async move {
        if let Ok(text) = fetch::read(path.clone()).await
            && INTENT.get() == id
        {
            WARM.with_borrow_mut(|pages| {
                pages.retain(|(key, _)| key != &path);
                pages.push_front((path, text));
                pages.truncate(2);
            });
        }
    });
}
// Direct entries and native jumps such as #month-2026-03 can have null
// history state. Identify them before leaving so a second visit to the
// same URL cannot replace the first one's filter and scroll position.
fn push_visit(path: &str, id: u32) -> Result<(), JsValue> {
    let history = window().history()?;
    if history.state()?.is_null() {
        history.replace_state(&CURRENT.get().into(), "")?;
    }
    history.push_state_with_url(&id.into(), "", Some(path))
}

fn click(event: Event) {
    let Some(m) = event.dyn_ref::<MouseEvent>() else {
        return;
    };
    if m.default_prevented()
        || m.button() != 0
        || m.alt_key()
        || m.shift_key()
        || m.ctrl_key()
        || m.meta_key()
    {
        return;
    }
    let Some(path) = destination(&event) else {
        return;
    };
    event.prevent_default();
    let id = advance();
    fetch::cancel_other_pages(&path);
    let cached = WARM.take().into_iter().find(|(key, _)| key == &path);
    spawn_local(async move {
        let text = match cached {
            Some((_, text)) => Some(text),
            None => fetch::read(path.clone()).await.ok(),
        };
        if INTENT.get() != id {
            return;
        }
        if let Some(page) = text.and_then(|t| Page::parse(&path, &t, id))
            && push_visit(&path, id).is_ok()
            && page.activate().is_some()
        {
            return;
        }
        // Network failure, incompatible build, or History API unavailable.
        let _ = window().location().assign(&path);
    });
}
fn traverse(_: Event) {
    advance();
    let Ok(path) = window().location().pathname() else {
        return;
    };
    fetch::cancel_other_pages("");
    WARM.take();
    let visit = visit_id();
    if PATH.with_borrow(|current| current == &path) && visit.is_none_or(|id| id == CURRENT.get()) {
        return;
    }
    let page = BACK.with_borrow_mut(|pages| {
        // Hash-only history entries can have a null state.
        let i = pages
            .iter()
            .position(|p| p.path == path && visit.is_none_or(|id| p.visit == id))?;
        pages.remove(i)
    });
    if page.and_then(Page::activate).is_none() {
        // A cache miss becomes a reload. Preserve the distinction from a
        // manual refresh for one keyboard return to a search result.
        if path == "/search/"
            && let Ok(history) = window().history()
            && let Ok(state) = history.state()
            && state.is_object()
            && Reflect::set(&state, &"readerReturn".into(), &true.into()).is_ok()
        {
            let _ = history.replace_state(&state, "");
        }
        let _ = window().location().reload();
    }
}
pub fn install() {
    PATH.set(window().location().pathname().unwrap_or_default());
    if let Some(id) = visit_id() {
        CURRENT.set(id);
        INTENT.set(id);
    }
    for event in ["pointerover", "pointerdown", "focusin"] {
        listen(&document(), event, warm);
    }
    listen(&document(), "click", click);
    listen(&window(), "popstate", traverse);
    listen(&window(), "pagehide", |_| {
        advance();
        fetch::cancel_other_pages("");
    });
}

// A grid can expose many cards at once. Only the first two suggestions
// prefetch on visibility; every other card waits for explicit intent.
thread_local! {
    static SUGGESTIONS: Option<IntersectionObserver> = {
        let callback = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
            for item in entries.iter() {
                let entry: IntersectionObserverEntry = item.unchecked_into();
                let link = entry.target();
                if !entry.is_intersecting() || !link.is_connected() {
                    continue;
                }
                let intent = INTENT.get();
                let dwell = Closure::once_into_js(move || {
                    if INTENT.get() != intent || !link.is_connected() || document().hidden() {
                        return;
                    }
                    let rect = link.get_bounding_client_rect();
                    if rect.bottom() <= 0. || rect.top() >= f64::from(document().document_element().unwrap().client_height()) {
                        return;
                    }
                    SUGGESTIONS.with(|slot| {
                        if let Some(observer) = slot {
                            observer.unobserve(&link);
                        }
                    });
                    if let Some(path) = link_path(link) {
                        prefetch(path);
                    }
                });
                let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(dwell.unchecked_ref(), 300);
            }
        }).into_js_value();
        IntersectionObserver::new(callback.unchecked_ref()).ok()
    };
}

pub fn mount() {
    SUGGESTIONS.with(|slot| {
        if let Some(observer) = slot {
            observer.disconnect();
            if let Ok(links) = document().query_selector_all(
                "#poem-list a.poem, .post-preview, .series-overview, .archive-item",
            ) {
                for i in 0..links.length().min(2) {
                    if let Some(link) = links.item(i) {
                        observer.observe(link.unchecked_ref());
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{canonical, reader_path};

    #[test]
    fn tag_canonicals_only_decode_plus_signs() {
        for key in ["c++", "c%2B%2B", "c%2b%2b"] {
            assert_eq!(
                canonical(&format!("/tags/{key}/")),
                "https://iqwqi.win/tags/c++/"
            );
        }
        assert_eq!(
            canonical("/tags/github%20pages/"),
            "https://iqwqi.win/tags/github%20pages/"
        );
        assert_eq!(
            canonical("/tags/%E8%AF%8D/"),
            "https://iqwqi.win/tags/%E8%AF%8D/"
        );
        assert_eq!(
            canonical("/cs/posts/x%2B/"),
            "https://iqwqi.win/cs/posts/x%2B/"
        );
    }

    #[test]
    fn only_routes_with_a_shared_reader_surface_swap_in_place() {
        for path in [
            "/cs/",
            "/cs/posts/rustseries/rustbasics/",
            "/poetry/",
            "/poetry/posts/first/",
            "/poetry/genres/%E8%AF%8D/",
            "/series/",
            "/search/",
            "/archives/",
            "/tags/",
            "/tags/c%2B%2B/",
            "/tags/github%20pages/",
            "/tags/%E8%AF%8D/",
        ] {
            assert!(reader_path(path), "{path}");
        }
        for path in [
            "/poetry",
            "/poetry/genres/",
            "/poetry/posts/",
            "/poetry/tags/abc/",
            "/tags",
            "/tags//",
            "/tags/rust/other/",
            "/series/other/",
            "/archives/#year-2026",
            "/archives/2026/",
            "/calendar/",
            "/",
        ] {
            assert!(!reader_path(path), "{path}");
        }
    }
}
