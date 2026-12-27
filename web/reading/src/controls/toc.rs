//! Keep a single set of contents links across the 1024px layout change.
use super::{elements, one};
use std::cell::{Cell, RefCell};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, MediaQueryList, MouseEvent, ResizeObserver};

struct Toc {
    links: Vec<(Element, Element)>,
    sidebar: Element,
    mobile: Element,
    end: usize,
}

// Recheck the two live boundaries of the current section. Cached pixel
// positions would go stale after folding code, font swaps or image loads.
fn section_end<T>(links: &[T], end: usize, mut reached: impl FnMut(&T) -> bool) -> usize {
    if end > 0 && !reached(&links[end - 1]) {
        return links[..end - 1].partition_point(reached);
    }
    if end < links.len() && reached(&links[end]) {
        return end + 1 + links[end + 1..].partition_point(reached);
    }
    end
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
        let doc = document();
        let links = elements(nav.query_selector_all("a[href^='#']").ok()?)
            .filter_map(|link| {
                let href = link.get_attribute("href")?;
                let heading = doc.get_element_by_id(href.strip_prefix('#')?)?;
                Some((heading, link))
            })
            .collect::<Vec<_>>();
        let end = nav
            .query_selector("a.active")
            .ok()
            .flatten()
            .and_then(|active| links.iter().position(|(_, link)| link == &active))
            .map_or(0, |index| index + 1);
        let toc = Self {
            links,
            sidebar,
            mobile,
            end,
        };
        if let Some(link) = toc.active(end) {
            toc.reveal(link);
        }
        Some(toc)
    }

    fn active(&self, end: usize) -> Option<&Element> {
        self.links[..end].last().map(|(_, link)| link)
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
        let end = section_end(&self.links, self.end, |(heading, _)| {
            heading.get_bounding_client_rect().top().round() <= 100.
        });
        if self.end == end {
            return;
        }
        let active = self.active(self.end);
        let next = self.active(end);
        let chapter = |link: &Element| link.closest(".toc-chapter").ok().flatten();
        let previous = active.and_then(chapter);
        let current = next.and_then(chapter);
        if let Some(link) = active {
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
            self.reveal(link);
        }
        self.end = end;
    }
}

thread_local! {
    static DESKTOP: MediaQueryList = ui::query("(min-width: 1024px)");
    static TOC: RefCell<Option<Toc>> = const { RefCell::new(None) };
    static PENDING: Cell<bool> = const { Cell::new(false) };
    static SERIES_PENDING: Cell<bool> = const { Cell::new(false) };
    static FRAME: Closure<dyn FnMut()> = Closure::new(|| {
        PENDING.set(false);
        if SERIES_PENDING.replace(false) {
            reveal_series();
        }
        TOC.with_borrow_mut(|toc| {
            if let Some(toc) = toc {
                toc.highlight();
            }
        });
        ui::footer::sync();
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
    // A cached visit owns its list position, even when the current title
    // is outside the visible rows. Only new visits need automatic centering.
    if let Some(saved) = list.get_attribute("data-series-top") {
        let _ = list.remove_attribute("data-series-top");
        if let Ok(top) = saved.parse() {
            list.set_scroll_top(top);
            return;
        }
    }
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
    ui::footer::reset();
    TOC.with(|state| state.replace(Toc::mount()));
    OBSERVER.with(|observer| {
        if let Some(observer) = observer {
            observer.disconnect();
            if let Some(article) = one("main article") {
                observer.observe(&article);
            }
        }
    });
    // Wait for the incoming article's focus and scroll restoration before
    // measuring the list. Narrow screens can also have a scrollable series.
    SERIES_PENDING.set(true);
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
        ui::footer::activate(event);
    }
}

#[cfg(test)]
mod tests {
    use super::section_end;

    #[test]
    fn live_boundaries_track_reflow_and_jumps_in_both_directions() {
        let headings = [0, 10, 20, 20, 50, 90, 100];
        for len in 0..=headings.len() {
            let links = &headings[..len];
            for previous in 0..=len {
                for offset in -1..=101 {
                    let mut reads = 0;
                    let end = section_end(links, previous, |&top| {
                        reads += 1;
                        top <= offset
                    });
                    assert_eq!(end, links.partition_point(|&top| top <= offset));
                    if end == previous {
                        assert!(reads <= 2);
                    }
                }
            }
        }
    }
}
