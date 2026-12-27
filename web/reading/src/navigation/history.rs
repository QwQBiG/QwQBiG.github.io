//! Keep a few real DOM trees, including search marks, selections and folded code.
use super::{SECTIONS, canonical};
use crate::payload;
use js_sys::{Object, Reflect};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
};
use ui::{document, window};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, FocusOptions, HtmlElement, ScrollBehavior, ScrollToOptions};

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
    fn capture(doc: &Document, path: String, visit: u32) -> Option<Self> {
        let main = doc.query_selector("main[data-reader]").ok()??;
        Some(Self {
            visit,
            path,
            main,
            focus: None,
            top: 0.,
            columns: Vec::new(),
            title: doc.title(),
            description: attr(doc, "meta[name=description]", "content")?,
            og_type: attr(doc, "meta[property='og:type']", "content")?,
            robots: doc.head()?.query_selector("meta[name=robots]").ok()?,
        })
    }
    fn parse(path: &str, body: &payload::Payload, visit: u32) -> Option<Self> {
        let next = payload::document(body)?;
        // An idle parse can be older than the click. Validate both paths here.
        if attr(&next, "#reader-module", "data-revision")?
            != attr(&document(), "#reader-module", "data-revision")?
            || attr(&next, "link[rel=canonical]", "href")? != canonical(path)
        {
            return None;
        }
        Self::capture(&next, path.to_owned(), visit)
    }
    // Detaching the reader resets nested scrollports. Read them once on
    // departure, without binding a scroll listener to every inline formula.
    fn remember_position(&mut self, doc: &Document) {
        self.focus = doc
            .active_element()
            .filter(|e| self.main.contains(Some(e)))
            .and_then(|e| e.dyn_into().ok());
        self.top = window().scroll_y().unwrap_or_default();
        let Ok(ports) = self.main.query_selector_all(
            ".code-content, .article-table-scroll, .article-table-region, .ip-header-wide, .article-math, .mermaid-container",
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
        // Keep zero as an explicit position. A second Back/Forward before
        // the first frame must not overwrite a still-pending restoration.
        if let Ok(Some(list)) = self.main.query_selector("[data-series-navigation] ol")
            && !list.has_attribute("data-series-top")
        {
            let _ = list.set_attribute("data-series-top", &list.scroll_top().to_string());
        }
    }

    fn activate(self) -> Option<()> {
        let doc = document();
        let mut old = Self::capture(&doc, PATH.with_borrow(Clone::clone), CURRENT.get())?;
        old.remember_position(&doc);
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
        let previous_path = PATH.replace(self.path.clone());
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
            let active = self.path.starts_with(section);
            if active == previous_path.starts_with(section) {
                continue;
            }
            let selector = format!("#floatingNavCard .nav-link-item[href='{section}']");
            if let Ok(Some(link)) = doc.query_selector(&selector) {
                let _ = link.class_list().toggle_with_force("is-active", active);
                if active {
                    let _ = link.set_attribute("aria-current", "page");
                } else {
                    let _ = link.remove_attribute("aria-current");
                }
            }
        }
        crate::mount();
        // Resolve all skipped widths together before scrollLeft can be
        // clamped to zero. Don't invalidate layout between scroll writes.
        let mut deferred = Vec::new();
        for (port, _) in &self.columns {
            let classes = port.class_list();
            if classes.contains("long-code") {
                let _ = classes.remove_1("long-code");
                deferred.push(classes);
            }
        }
        for (port, left) in self.columns {
            port.set_scroll_left(left);
        }
        for classes in deferred {
            let _ = classes.add_1("long-code");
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
    // Separate visits to the same article can have different search and fold state.
    static CURRENT: Cell<u32> = const{Cell::new(0)};
    pub(super) static RESTORING: Cell<bool> = const{Cell::new(false)};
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

pub(super) fn open(path: &str, body: &payload::Payload, id: u32) -> Option<()> {
    let page = Page::parse(path, body, id)?;
    // Overlap the next HTML read with the transition and incoming layout.
    // Only a validated, explicitly requested article may extend the sequence.
    super::prefetch::next_article(&page.main, None);
    super::transition::present(move || {
        // An intervening click, Back or pagehide invalidates this snapshot.
        if !super::finish(id) {
            return;
        }
        let target = page.path.clone();
        if push_visit(&target, id).is_err() || page.activate().is_none() {
            let _ = window().location().assign(&target);
        }
    });
    Some(())
}

pub(super) fn is_current(path: &str) -> bool {
    PATH.with_borrow(|current| current == path)
}

pub(super) fn traverse() {
    let Ok(path) = window().location().pathname() else {
        super::history_changed(false);
        return;
    };
    let visit = visit_id();
    let same_visit = is_current(&path) && visit.is_none_or(|id| id == CURRENT.get());
    super::history_changed(same_visit);
    if same_visit {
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

pub(super) fn install() -> u32 {
    PATH.set(window().location().pathname().unwrap_or_default());
    let visit = visit_id().unwrap_or_default();
    CURRENT.set(visit);
    visit
}
