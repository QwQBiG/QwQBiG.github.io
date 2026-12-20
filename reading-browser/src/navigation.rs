//! Only replace the reading surface. The floating nav and animated body stay live.
//! Keep a few real DOM trees, including search marks, selections and folded code.
use crate::{fetch, mount};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
};
use ui::{document, listen, window};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    Document, DomParser, Element, Event, FocusOptions, HtmlAnchorElement, HtmlElement, MouseEvent,
    ScrollBehavior, ScrollToOptions, SupportedType,
};

struct Page {
    visit: u32,
    path: String,
    main: Element,
    focus: Option<HtmlElement>,
    top: f64,
    title: String,
    description: String,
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
            title: doc.title(),
            description: attr(doc, "meta[name=description]", "content")?,
        })
    }
    fn parse(path: &str, text: &str, visit: u32) -> Option<Self> {
        let next = DomParser::new()
            .ok()?
            .parse_from_string(text, SupportedType::TextHtml)
            .ok()?;
        let css = "link[rel=stylesheet]";
        if attr(&next, css, "href")? != attr(&document(), css, "href")?
            || attr(&next, "link[rel=canonical]", "href")? != format!("https://iqwqi.win{path}")
        {
            return None;
        }
        let mut page = Self::capture(&next, path.to_owned())?;
        page.visit = visit;
        page.top = 0.;
        Some(page)
    }
    fn activate(self) -> Option<()> {
        let doc = document();
        let old = Self::capture(&doc, PATH.with_borrow(Clone::clone))?;
        old.main.replace_with_with_node_1(&self.main).ok()?;
        BACK.with_borrow_mut(|pages| {
            pages.retain(|p| p.visit != old.visit);
            pages.push_front(old);
            pages.truncate(3);
        });
        CURRENT.set(self.visit);
        PATH.set(self.path.clone());
        doc.set_title(&self.title);
        let url = format!("https://iqwqi.win{}", self.path);
        for (selector, key, value) in [
            ("link[rel=canonical]", "href", url.as_str()),
            ("meta[property='og:url']", "content", &url),
            (
                "meta[property='og:type']",
                "content",
                if self.path == "/cs/" {
                    "website"
                } else {
                    "article"
                },
            ),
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
        mount();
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
    static WARM: RefCell<Option<(String,String)>>=const{RefCell::new(None)};
    // Separate visits to the same article can have different search and fold state.
    static CURRENT: Cell<u32> = const{Cell::new(0)};
    static RESTORING: Cell<bool> = const{Cell::new(false)};
    static INTENT: Cell<u32> = const{Cell::new(0)};
}

fn destination(event: &Event) -> Option<String> {
    let link = event
        .target()?
        .dyn_into::<Element>()
        .ok()?
        .closest("a[href]")
        .ok()??
        .dyn_into::<HtmlAnchorElement>()
        .ok()?;
    let path = link.pathname();
    if !link.target().is_empty()
        || link.has_attribute("download")
        || !link.search().is_empty()
        || !link.hash().is_empty()
        || link.origin() != window().location().origin().ok()?
        || !(path == "/cs/" || path.starts_with("/cs/posts/"))
        || !path.ends_with('/')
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
    let Some(path) = destination(&event) else {
        return;
    };
    if WARM.with_borrow(|p| p.as_ref().is_some_and(|(cached, _)| cached == &path)) {
        return;
    }
    let id = INTENT.get();
    spawn_local(async move {
        if let Ok(text) = fetch::read(path.clone()).await
            && INTENT.get() == id
        {
            WARM.set(Some((path, text)));
        }
    });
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
    let cached = WARM.take().filter(|(key, _)| key == &path);
    spawn_local(async move {
        let text = match cached {
            Some((_, text)) => Some(text),
            None => fetch::read(path.clone()).await.ok(),
        };
        if INTENT.get() != id {
            return;
        }
        if let Some(page) = text.and_then(|t| Page::parse(&path, &t, id))
            && let Ok(history) = window().history()
            && history
                .push_state_with_url(&wasm_bindgen::JsValue::from(id), "", Some(&path))
                .is_ok()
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
    let visit = window()
        .history()
        .ok()
        .and_then(|h| h.state().ok())
        .and_then(|s| s.as_f64())
        .map(|n| n as u32);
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
        let _ = window().location().reload();
    }
}
pub fn install() {
    PATH.set(window().location().pathname().unwrap_or_default());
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
