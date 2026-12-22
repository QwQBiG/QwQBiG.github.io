//! Read timestamps from the child timeline. Never mix its origin with the
//! enclosing page's clock used for consecutive clicks.
use crate::report::{Connection, Home, Navigation, Switch};
use js_sys::{Array, Function, Object, Reflect};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Performance, PerformanceObserver, PerformanceObserverEntryList, Window};

fn field(entry: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(entry, &key.into())
        .ok()
        .filter(|v| !v.is_null() && !v.is_undefined())
}

fn time(entry: &JsValue, key: &str) -> Option<u32> {
    let n = field(entry, key)?.as_f64()?;
    (n.is_finite() && n >= 0.).then(|| n.round() as u32)
}

fn resource(clock: &Performance, suffix: &str) -> Option<JsValue> {
    clock.get_entries_by_type("resource").iter().find(|entry| {
        field(entry, "name")
            .and_then(|value| value.as_string())
            .is_some_and(|url| url.ends_with(suffix))
    })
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

pub fn article(clock: &Performance, path: &str, click: f64) -> Switch {
    let frame = clock.now();
    let entry = resource(clock, path);
    let read = |key| time(entry.as_ref()?, key);
    Switch {
        elapsed: (frame - click).round() as u32,
        request: read("duration"),
        after_response: read("responseEnd")
            .filter(|&end| end > 0 && f64::from(end) >= click)
            .and_then(|end| (frame.round() as u32).checked_sub(end)),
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
        if let Some(wasm) = resource(clock, "/home_bg.wasm") {
            self.wasm = time(&wasm, "duration");
            self.transfer = time(&wasm, "transferSize");
            self.after_wasm = self
                .ready
                .and_then(|ready| ready.checked_sub(time(&wasm, "responseEnd")?));
        }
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
