//! Read timestamps from the child timeline. Never mix its origin with the
//! enclosing page's clock used for consecutive clicks.
use crate::report::{ArticleLoad, Connection, Home, Navigation, Switch};
use js_sys::{Array, Function, Object, Reflect};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Performance, PerformanceObserver, PerformanceObserverEntryList, Window};

fn field(entry: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(entry, &key.into())
        .ok()
        .filter(|v| !v.is_null() && !v.is_undefined())
}

fn number(entry: &JsValue, key: &str) -> Option<f64> {
    let n = field(entry, key)?.as_f64()?;
    (n.is_finite() && n >= 0.).then_some(n)
}

fn time(entry: &JsValue, key: &str) -> Option<u32> {
    number(entry, key).map(|n| n.round() as u32)
}

pub fn first_paint(clock: &Performance) -> Option<u32> {
    time(
        &clock.get_entries_by_name("first-contentful-paint").get(0),
        "startTime",
    )
}

pub fn destination(clock: &Performance, elapsed: f64) -> Navigation {
    let before = elapsed - clock.now();
    Navigation {
        before: (before >= -1.).then(|| before.round() as u32),
        ttfb: connection(clock).first_byte,
        paint: first_paint(clock),
    }
}

pub fn first_article(clock: &Performance) -> ArticleLoad {
    let nav = clock.get_entries_by_type("navigation").get(0);
    ArticleLoad {
        ready: clock.now().round() as u32,
        ttfb: connection(clock).first_byte,
        fcp: first_paint(clock),
        transfer: time(&nav, "transferSize"),
    }
}

pub fn article(clock: &Performance, url: &str, click: f64, bundled: bool) -> Switch {
    let frame = clock.now();
    if bundled {
        return Switch {
            elapsed: (frame - click).round() as u32,
            bundled: true,
            wait: Some(0),
            lead: None,
        };
    }
    // Use the latest exact URL if a cancelled hint was retried on click.
    let entries = clock.get_entries_by_name(url);
    let entry = entries.length().checked_sub(1).map(|i| entries.get(i));
    let read = |key| number(entry.as_ref()?, key);
    switch_timing(click, frame, read("startTime"), read("responseEnd"))
}

fn switch_timing(click: f64, frame: f64, start: Option<f64>, end: Option<f64>) -> Switch {
    // Count only the part of the wait the reader actually experienced.
    // A missing response timestamp is different from a finished prefetch.
    let wait = end
        .filter(|&t| t > 0. && t <= frame && start.is_none_or(|s| s <= t))
        .map(|t| (t - click).max(0.).round() as u32);
    Switch {
        bundled: false,
        elapsed: (frame - click).round() as u32,
        wait,
        lead: start
            .filter(|_| wait.is_some())
            .map(|s| (click - s).max(0.).round() as u32),
    }
}

// The first request to the site is for the check page. Keep its setup
// costs separate from the later same-origin homepage navigation.
pub fn connection(clock: &Performance) -> Connection {
    let nav = clock.get_entries_by_type("navigation").get(0);
    let elapsed = |start, end| time(&nav, end)?.checked_sub(time(&nav, start)?);
    Connection {
        dns: elapsed("domainLookupStart", "domainLookupEnd"),
        connect: elapsed("connectStart", "connectEnd"),
        first_byte: time(&nav, "responseStart").filter(|t| *t > 0),
    }
}

impl Home {
    pub fn capture(&mut self, clock: &Performance) {
        let navigation = clock.get_entries_by_type("navigation").get(0);
        self.ttfb = time(&navigation, "responseStart").filter(|t| *t > 0);
        self.fcp = first_paint(clock);
        self.transfer = time(&navigation, "transferSize");
        self.after_document = time(&navigation, "responseEnd")
            .filter(|&end| end > 0)
            .and_then(|end| self.ready?.checked_sub(end));
    }
}

// A top-level observer would measure the check itself. Use the preview's
// constructor and its buffered entries, including paints before data-ready.
pub struct Paints {
    observer: PerformanceObserver,
    _callback: Closure<dyn FnMut(PerformanceObserverEntryList)>,
    latest: Rc<Cell<Option<u32>>>,
}

impl Paints {
    pub fn start(win: &Window) -> Option<Self> {
        let ctor = field(win, "PerformanceObserver")?
            .dyn_into::<Function>()
            .ok()?;
        let kind = JsValue::from_str("largest-contentful-paint");
        let kinds = field(&ctor, "supportedEntryTypes")?;
        if !Array::is_array(&kinds) || !Array::from(&kinds).includes(&kind, 0) {
            return None;
        }
        let latest = Rc::new(Cell::new(None));
        let value = latest.clone();
        let callback = Closure::<dyn FnMut(PerformanceObserverEntryList)>::new(
            move |entries: PerformanceObserverEntryList| {
                for paint in entries.get_entries().iter() {
                    value.set(time(&paint, "startTime"));
                }
            },
        );
        let observer: PerformanceObserver =
            Reflect::construct(&ctor, &Array::of1(callback.as_ref()))
                .ok()?
                .unchecked_into();
        let init = Object::new();
        Reflect::set(&init, &"type".into(), &kind).ok()?;
        Reflect::set(&init, &"buffered".into(), &JsValue::TRUE).ok()?;
        field(&observer, "observe")?
            .dyn_into::<Function>()
            .ok()?
            .call1(&observer, &init)
            .ok()?;
        Some(Self {
            observer,
            _callback: callback,
            latest,
        })
    }

    pub fn latest(&self) -> Option<u32> {
        self.latest.get()
    }
}

impl Drop for Paints {
    fn drop(&mut self) {
        self.observer.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::switch_timing;

    #[test]
    fn article_wait_excludes_work_before_the_click() {
        for (start, end, wait, lead) in
            [(20., 90., 0, 80), (20., 140., 40, 80), (105., 180., 80, 0)]
        {
            let sample = switch_timing(100., 210., Some(start), Some(end));
            assert_eq!(sample.elapsed, 110);
            assert_eq!(sample.wait, Some(wait));
            assert_eq!(sample.lead, Some(lead));
        }
    }

    #[test]
    fn an_absent_or_inconsistent_response_is_not_a_zero_wait() {
        for end in [None, Some(0.), Some(50.), Some(220.)] {
            let sample = switch_timing(100., 210., Some(65.), end);
            assert_eq!(sample.elapsed, 110);
            assert_eq!(sample.wait, None);
            assert_eq!(sample.lead, None);
        }
    }
}
