//! The month's markers and the reading strip share one publication index.
//! Daily verses fill quiet days but never create publication markers.
use crate::{date_label, find, parse_date};
use chrono::{Datelike, NaiveDate};
use js_sys::{Array, JSON, Object, Reflect};
use std::{cell::Cell, rc::Rc, slice};
use ui::{document, listen, query, window};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Element, Event, HtmlElement, ScrollBehavior, ScrollToOptions};

pub(super) struct Marks {
    pub(super) post: bool,
    pub(super) poem: bool,
    pub(super) past: bool,
    pub(super) count: usize,
}

struct Work {
    date: NaiveDate,
    poem: bool,
    title: String,
    url: String,
    verse: Option<String>,
}

fn field(item: &JsValue, name: &str) -> Option<String> {
    Reflect::get(item, &name.into()).ok()?.as_string()
}

impl Work {
    fn read(item: JsValue) -> Option<Self> {
        Some(Self {
            date: parse_date(&field(&item, "date")?)?,
            poem: field(&item, "kind")? == "poem",
            title: field(&item, "title")?,
            url: field(&item, "url")?,
            verse: field(&item, "verse").filter(|s| !s.is_empty()),
        })
    }
}

#[derive(Debug, PartialEq)]
enum Source {
    Exact,
    History,
    Verse,
}

struct Reading<'a> {
    source: Source,
    entries: &'a [Work],
}

impl Reading<'_> {
    fn marks(&self) -> Marks {
        let exact = self.source == Source::Exact;
        Marks {
            post: exact && self.entries.iter().any(|work| !work.poem),
            poem: exact && self.entries.iter().any(|work| work.poem),
            past: self.source == Source::History && !self.entries.is_empty(),
            count: self.entries.len(),
        }
    }

    fn position(&self, url: &str) -> Option<usize> {
        self.entries.iter().position(|work| work.url == url)
    }
}

// Index by month and day, not by ordinal: March 1 has the same key in leap years.
fn day_key(date: NaiveDate) -> usize {
    (date.month0() * 31 + date.day0()) as usize
}

struct Library {
    days: Vec<Vec<Work>>,
    verses: Vec<(usize, usize)>,
    latest: Option<NaiveDate>,
}

impl Library {
    fn new(works: impl IntoIterator<Item = Work>) -> Self {
        let mut days: Vec<Vec<Work>> = (0..12 * 31).map(|_| Vec::new()).collect();
        let mut verses = Vec::new();
        let mut latest = None;
        // The build supplies newest first. Keep its tie order and its original
        // sequence of excerpts, even when several poems share a publication day.
        for work in works {
            latest.get_or_insert(work.date);
            let key = day_key(work.date);
            if work.poem && work.verse.is_some() {
                verses.push((key, days[key].len()));
            }
            days[key].push(work);
        }
        Self {
            days,
            verses,
            latest,
        }
    }

    fn matches(&self, date: NaiveDate) -> Reading<'_> {
        let all = &self.days[day_key(date)];
        let eligible = &all[all.partition_point(|w| w.date > date)..];
        let exact = eligible.partition_point(|w| w.date == date);
        if exact == 0 {
            Reading {
                source: Source::History,
                entries: eligible,
            }
        } else {
            Reading {
                source: Source::Exact,
                entries: &eligible[..exact],
            }
        }
    }

    fn reading(&self, date: NaiveDate) -> Reading<'_> {
        let matches = self.matches(date);
        if !matches.entries.is_empty() || self.verses.is_empty() {
            return matches;
        }
        // The original rotation starts on 1970-01-01, independent of local time.
        let index = date.to_epoch_days().rem_euclid(self.verses.len() as i32) as usize;
        let (day, slot) = self.verses[index];
        Reading {
            source: Source::Verse,
            entries: slice::from_ref(&self.days[day][slot]),
        }
    }
}

fn bookmark(state: &JsValue, date: &str) -> Option<String> {
    let saved = Reflect::get(state, &"calendarReading".into()).ok()?;
    if field(&saved, "date")? == date {
        field(&saved, "url")
    } else {
        None
    }
}

fn remember(date: NaiveDate, url: &str) {
    let Ok(history) = window().history() else {
        return;
    };
    let date = date.to_string();
    let state = Object::new();
    if let Ok(current) = history.state()
        && current.is_object()
    {
        if bookmark(&current, &date).as_deref() == Some(url) {
            return;
        }
        Object::assign(&state, current.unchecked_ref());
    }
    let reading = Object::new();
    let _ = Reflect::set(&reading, &"date".into(), &date.into());
    let _ = Reflect::set(&reading, &"url".into(), &url.into());
    let _ = Reflect::set(&state, &"calendarReading".into(), &reading);
    // Browsers may throttle replaceState. The visible position still changes.
    let _ = history.replace_state(&state, "");
}

fn link_target(event: Event) -> Option<String> {
    event
        .target()?
        .dyn_into::<Element>()
        .ok()?
        .closest("a[href]")
        .ok()??
        .get_attribute("href")
}

// Keep one speculative document at a time. Poem and unpublished local routes
// point at the original site and must not trigger cross-origin speculation.
fn prefetch(event: Event) {
    let Some(path) = link_target(event).filter(|p| p.starts_with("/cs/")) else {
        return;
    };
    let doc = document();
    let hint = doc
        .get_element_by_id("calendar-prefetch")
        .unwrap_or_else(|| {
            let hint = doc.create_element("link").unwrap();
            hint.set_id("calendar-prefetch");
            let _ = hint.set_attribute("rel", "prefetch");
            let _ = doc.body().unwrap().append_child(&hint);
            hint
        });
    if hint.get_attribute("href").as_deref() != Some(path.as_str()) {
        let _ = hint.set_attribute("href", &path);
    }
}

pub(super) struct Shelf {
    library: Library,
    strip: HtmlElement,
    pager: HtmlElement,
    position: HtmlElement,
    back: HtmlElement,
    next: HtmlElement,
    selected: Cell<Option<NaiveDate>>,
    index: Cell<usize>,
}

impl Shelf {
    pub(super) fn install() -> Rc<Self> {
        let json = find("#calendar-index").text_content().unwrap_or_default();
        let works = JSON::parse(&json)
            .ok()
            .and_then(|v| v.dyn_into::<Array>().ok())
            .unwrap_or_default();
        let shelf = Rc::new(Self {
            library: Library::new(works.iter().filter_map(Work::read)),
            strip: find("[data-works]"),
            pager: find("[data-pager]"),
            position: find("[data-position]"),
            back: find("[data-older]"),
            next: find("[data-newer]"),
            selected: Cell::new(None),
            index: Cell::new(0),
        });

        // One listener for all dates, including descendants of the link.
        let view = shelf.clone();
        listen(&shelf.strip, "click", move |event| {
            if let Some(date) = view.selected.get()
                && let Some(url) = link_target(event)
                && let Some(index) = view.library.reading(date).position(&url)
            {
                view.set_position(index, true);
            }
        });
        for event in ["pointerover", "focusin"] {
            listen(&shelf.strip, event, prefetch);
        }
        for (button, delta) in [(&shelf.back, -1), (&shelf.next, 1)] {
            let view = shelf.clone();
            listen(button, "click", move |_| {
                // Count from the last requested work, not the intermediate
                // scroll offset of an unfinished smooth movement.
                if let Some(i) = view.index.get().checked_add_signed(delta)
                    && i < view.strip.child_element_count() as usize
                {
                    view.set_position(i, true);
                    view.align(!query("(prefers-reduced-motion: reduce)").matches());
                }
            });
        }
        let view = shelf.clone();
        listen(&window(), "resize", move |_| view.align(false));

        let view = shelf.clone();
        if Reflect::has(&shelf.strip, &"onscrollend".into()).unwrap_or(false) {
            listen(&shelf.strip, "scrollend", move |_| view.sync());
        } else {
            let sync = Closure::<dyn Fn()>::new(move || view.sync());
            let mut timer = None;
            listen(&shelf.strip, "scroll", move |_| {
                if let Some(id) = timer.take() {
                    window().clear_timeout_with_handle(id);
                }
                timer = window()
                    .set_timeout_with_callback_and_timeout_and_arguments_0(
                        sync.as_ref().unchecked_ref(),
                        120,
                    )
                    .ok();
            });
        }
        shelf
    }

    pub(super) fn latest(&self) -> Option<NaiveDate> {
        self.library.latest
    }

    pub(super) fn marks(&self, date: NaiveDate) -> Marks {
        self.library.matches(date).marks()
    }

    pub(super) fn show(&self, date: NaiveDate) {
        self.selected.set(Some(date));
        let reading = self.library.reading(date);
        self.strip.set_text_content(None);
        let doc = document();
        for work in reading.entries {
            let link = doc.create_element("a").unwrap();
            let _ = link.set_attribute("href", &work.url);
            let label = doc.create_element("span").unwrap();
            let text = doc.create_element("strong").unwrap();
            let title = match reading.source {
                Source::Verse => format!("Daily verse · {}", work.title),
                Source::History => format!("On this day · {}", date_label(work.date)),
                Source::Exact => {
                    let kind = if work.poem { "Poem" } else { "Post" };
                    format!("{kind} · {}", date_label(work.date))
                }
            };
            label.set_text_content(Some(&title));
            text.set_text_content(if reading.source == Source::Verse {
                work.verse.as_deref()
            } else {
                Some(&work.title)
            });
            let _ = link.append_child(&label);
            let _ = link.append_child(&text);
            let _ = self.strip.append_child(&link);
        }
        if reading.entries.is_empty() {
            self.strip
                .set_text_content(Some("No writing for this date."));
        }
        self.pager.set_hidden(reading.entries.len() < 2);
        self.index.set(0);
        if !self.pager.hidden() {
            // Resolve by URL: newly added works must not shift the bookmark.
            let saved = window()
                .history()
                .ok()
                .and_then(|h| h.state().ok())
                .and_then(|state| bookmark(&state, &date.to_string()))
                .and_then(|url| reading.position(&url))
                .unwrap_or(0);
            self.set_position(saved, false);
            self.align(false);
        } else {
            self.strip.set_scroll_left(0);
        }
    }

    fn set_position(&self, index: usize, save: bool) {
        if self.pager.hidden() {
            return;
        }
        self.index.set(index);
        let count = self.strip.child_element_count() as usize;
        self.position
            .set_text_content(Some(&format!("{} / {count}", index + 1)));
        let _ = self
            .back
            .toggle_attribute_with_force("disabled", index == 0);
        let _ = self
            .next
            .toggle_attribute_with_force("disabled", index + 1 >= count);
        if save
            && let Some(date) = self.selected.get()
            && let Some(work) = self.library.reading(date).entries.get(index)
        {
            remember(date, &work.url);
        }
    }

    fn align(&self, animate: bool) {
        if self.pager.hidden() {
            return;
        }
        let left = self.index.get() as i32 * self.strip.client_width();
        if !animate {
            self.strip.set_scroll_left(left);
            return;
        }
        let options = ScrollToOptions::new();
        options.set_behavior(ScrollBehavior::Smooth);
        options.set_left(left as f64);
        self.strip.scroll_to_with_scroll_to_options(&options);
    }

    fn sync(&self) {
        if self.pager.hidden() {
            return;
        }
        let width = self.strip.client_width();
        if width > 0 {
            let left = self.strip.scroll_left().max(0);
            let nearest = ((left + width / 2) / width) as usize;
            let index = nearest.min(self.strip.child_element_count().saturating_sub(1) as usize);
            if self.index.get() != index {
                self.set_position(index, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn work(date: NaiveDate, url: &str, poem: bool, verse: Option<&str>) -> Work {
        Work {
            date,
            poem,
            title: url.into(),
            url: url.into(),
            verse: verse.map(str::to_owned),
        }
    }

    #[test]
    fn exact_entries_win_over_anniversaries_and_url_order_is_stable() {
        let day = date(2026, 11, 8);
        let index = Library::new([
            work(day, "/new", false, None),
            work(day, "/poem", true, Some("Line")),
            work(date(2024, 11, 8), "/earlier", false, None),
        ]);
        assert_eq!(index.latest, Some(day));
        let marks = index.matches(day).marks();
        assert!(marks.post && marks.poem && !marks.past);
        assert_eq!(marks.count, 2);
        assert_eq!(index.reading(day).position("/poem"), Some(1));
        assert_eq!(index.reading(day).position("/removed"), None);
        let past = index.reading(date(2025, 11, 8));
        assert_eq!(past.source, Source::History);
        assert_eq!(past.entries.len(), 1);
        assert_eq!(past.entries[0].url, "/earlier");
        let marks = index.matches(date(2027, 11, 8)).marks();
        assert!(marks.past && !marks.poem && !marks.post);
        assert_eq!(marks.count, 3);
        assert_eq!(index.matches(date(2021, 11, 8)).marks().count, 0);
    }

    #[test]
    fn verse_rotation_uses_signed_epoch_days_without_creating_markers() {
        let index = Library::new([
            work(date(2024, 2, 29), "/untitled", true, None),
            work(date(2023, 3, 1), "/a", true, Some("First")),
            work(date(2022, 4, 1), "/b", true, Some("Second")),
        ]);
        for (day, expected) in [
            (date(1969, 12, 31), "/b"),
            (date(1970, 1, 1), "/a"),
            (date(2024, 3, 2), "/a"),
        ] {
            let reading = index.reading(day);
            assert_eq!(reading.source, Source::Verse);
            assert_eq!(reading.entries[0].url, expected);
            assert_eq!(index.matches(day).marks().count, 0);
        }
        assert_eq!(index.reading(date(2024, 3, 1)).entries[0].url, "/a");
        assert_eq!(index.reading(date(2028, 2, 29)).entries[0].url, "/untitled");
        assert!(Library::new([]).reading(date(1, 1, 1)).entries.is_empty());
    }
}
