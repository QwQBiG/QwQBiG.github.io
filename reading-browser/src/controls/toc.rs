//! Keep a single set of contents links across the 1024px layout change.
use super::{elements, focus, motion, one};
use std::cell::{Cell, RefCell};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, MediaQueryList, MouseEvent, ResizeObserver, ScrollToOptions};

struct Toc {
    links: Vec<(Element, Element)>,
    sidebar: Element,
    mobile: Element,
    active: Option<Element>,
}

impl Toc {
    fn mount() -> Option<Self> {
        let nav = one("[data-article-toc]")?;
        let sidebar = one("[data-toc-sidebar]")?;
        let mobile = one("[data-mobile-toc]")?;
        if let Some(fallback) = one("[data-toc-fallback]") {
            fallback.remove();
        }
        let desktop = DESKTOP.with(MediaQueryList::matches);
        let container = if desktop { &sidebar } else { &mobile };
        if nav.parent_element().as_ref() != Some(container) {
            let _ = container.append_child(&nav);
        }
        let _ = sidebar.toggle_attribute_with_force("hidden", !desktop);
        if desktop {
            let _ = mobile.remove_attribute("open");
        }
        let links = elements(nav.query_selector_all("a[href^='#']").ok()?)
            .filter_map(|link| {
                let href = link.get_attribute("href")?;
                let heading = document().get_element_by_id(href.strip_prefix('#')?)?;
                Some((heading, link))
            })
            .collect();
        let active = nav.query_selector("a.active").ok().flatten();
        let toc = Self {
            links,
            sidebar,
            mobile,
            active,
        };
        if let Some(link) = &toc.active {
            toc.reveal(link);
        }
        Some(toc)
    }

    fn reveal(&self, link: &Element) {
        let sidebar = &self.sidebar;
        if sidebar.has_attribute("hidden")
            || sidebar.matches(":hover, :focus-within").unwrap_or(false)
            || sidebar.scroll_height() <= sidebar.client_height()
        {
            return;
        }
        let row = link.get_bounding_client_rect();
        if row.height() == 0. {
            return;
        }
        let top = sidebar.get_bounding_client_rect().top() + f64::from(sidebar.client_top());
        let bottom = top + f64::from(sidebar.client_height());
        let offset = (row.top() - top).min(0.) + (row.bottom() - bottom).max(0.);
        if offset.abs() > 0.5 {
            sidebar.set_scroll_top(sidebar.scroll_top() + offset.round() as i32);
        }
    }

    fn highlight(&mut self) {
        if self.sidebar.has_attribute("hidden") && !self.mobile.has_attribute("open") {
            return;
        }
        // Positions change on folding, image load and font changes. Read only
        // the headings needed for a binary search, once per animation frame.
        let end = self.links.partition_point(|(heading, _)| {
            heading.get_bounding_client_rect().top().round() <= 100.
        });
        let next = self.links[..end].last().map(|(_, link)| link);
        if self.active.as_ref() == next {
            return;
        }
        let chapter = |link: &Element| link.closest(".toc-chapter").ok().flatten();
        let previous = self.active.as_ref().and_then(chapter);
        let current = next.and_then(chapter);
        if let Some(link) = self.active.take() {
            let _ = link.class_list().remove_1("active");
            let _ = link.remove_attribute("aria-current");
        }
        if previous != current {
            // Leave sections that were opened by the reader alone.
            if let Some(chapter) = previous
                && let Ok(Some(details)) = chapter.query_selector("details[data-auto-open]")
            {
                if !details.matches(":focus-within").unwrap_or(false) {
                    let _ = details.remove_attribute("open");
                }
                let _ = details.remove_attribute("data-auto-open");
            }
            if let Some(chapter) = current
                && let Ok(Some(details)) = chapter.query_selector("details:not([open])")
            {
                let _ = details.set_attribute("open", "");
                let _ = details.set_attribute("data-auto-open", "");
            }
        }
        if let Some(link) = next {
            let _ = link.class_list().add_1("active");
            let _ = link.set_attribute("aria-current", "location");
            self.active = Some(link.clone());
            self.reveal(link);
        }
    }
}

thread_local! {
    static DESKTOP: MediaQueryList = ui::query("(min-width: 1024px)");
    static TOC: RefCell<Option<Toc>> = const { RefCell::new(None) };
    static PENDING: Cell<bool> = const { Cell::new(false) };
    static TOP_VISIBLE: Cell<Option<bool>> = const { Cell::new(None) };
    static FRAME: Closure<dyn FnMut()> = Closure::new(|| {
        PENDING.set(false);
        TOC.with_borrow_mut(|toc| {
            if let Some(toc) = toc {
                toc.highlight();
            }
        });
        let visible = window().scroll_y().unwrap_or_default() > 300.;
        if TOP_VISIBLE.replace(Some(visible)) != Some(visible)
            && let Some(button) = document().get_element_by_id("back-to-top")
        {
            for (class, show) in [("visible", visible), ("opacity-100", visible), ("invisible", !visible), ("opacity-0", !visible)] {
                let _ = button.class_list().toggle_with_force(class, show);
            }
        }
    });
    static OBSERVER: Option<ResizeObserver> = {
        let callback = Closure::<dyn FnMut()>::new(schedule).into_js_value();
        ResizeObserver::new(callback.unchecked_ref()).ok()
    };
}

fn schedule() {
    if !PENDING.replace(true) {
        FRAME.with(|callback| {
            let _ = window().request_animation_frame(callback.as_ref().unchecked_ref());
        });
    }
}

fn reveal_series() {
    let Some(list) = one("[data-series-navigation] ol") else {
        return;
    };
    if list.scroll_height() > list.client_height()
        && let Ok(Some(current)) = list.query_selector("[aria-current='page']")
    {
        let row = current.get_bounding_client_rect();
        let bounds = list.get_bounding_client_rect();
        if row.top() < bounds.top() || row.bottom() > bounds.bottom() {
            let offset = row.top() - bounds.top() - (bounds.height() - row.height()) / 2.;
            list.set_scroll_top(list.scroll_top() + offset.round() as i32);
        }
    }
}

pub(super) fn mount() {
    TOP_VISIBLE.set(None);
    TOC.with(|state| state.replace(Toc::mount()));
    OBSERVER.with(|observer| {
        if let Some(observer) = observer {
            observer.disconnect();
            if let Some(article) = one("main article") {
                observer.observe(&article);
            }
        }
    });
    reveal_series();
    schedule();
}

pub(super) fn install() {
    for event in ["scroll", "resize", "pageshow"] {
        listen(&window(), event, |_| schedule());
    }
    DESKTOP.with(|desktop| listen(desktop, "change", |_| mount()));
}

pub(super) fn click(event: &MouseEvent, target: &Element) {
    if event.default_prevented()
        || event.button() != 0
        || event.ctrl_key()
        || event.meta_key()
        || event.shift_key()
        || event.alt_key()
    {
        return;
    }
    if let Ok(Some(summary)) = target.closest(".toc summary") {
        if let Some(details) = summary.parent_element() {
            let _ = details.remove_attribute("data-auto-open");
        }
        schedule();
    } else if target
        .closest("[data-article-toc] a")
        .ok()
        .flatten()
        .is_some()
    {
        if let Ok(Some(mobile)) = target.closest("[data-mobile-toc]") {
            let _ = mobile.remove_attribute("open");
        }
    } else if target.closest("#back-to-top").ok().flatten().is_some() {
        if event.detail() == 0
            && let Some(start) = one("main h1")
        {
            let _ = start.set_attribute("tabindex", "-1");
            focus(&start);
        }
        let options = ScrollToOptions::new();
        options.set_top(0.);
        options.set_behavior(motion());
        window().scroll_to_with_scroll_to_options(&options);
    }
}
