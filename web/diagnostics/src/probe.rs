//! Exercise the deployed pages in a visible, full-size preview. All probes
//! exercise the same controls as a reader without posting any data.
mod cards;
use crate::{
    report::{Frames, Home, Report, SWITCHES, Switch},
    timing::{self, Paints},
};
pub use cards::{CARDS, Card, DEFAULT_COUNT};
use js_sys::{Promise, Reflect};
use std::{cell::Cell, rc::Rc};
use ui::{by_id, document, window};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Document, HtmlElement, HtmlIFrameElement, HtmlImageElement, Performance};

type Result<T> = std::result::Result<T, &'static str>;
const FIRST: &str = "/cs/posts/cppseries/cppbasics/";
const NEXT: &str = "main[data-reader] [data-post-navigation] a[rel=next]";
const COMMENTS: &str = "/cs/posts/webcommentssection/";
const TIMEOUT: f64 = 25_000.;

pub struct Probe {
    frame: HtmlIFrameElement,
    clock: Performance,
    frames: Frames,
}

fn phase(step: usize, title: &str) {
    by_id("step").set_inner_text(&format!("Step {step} of {}", SWITCHES + 3));
    by_id("phase").set_inner_text(title);
}

fn path(doc: &Document) -> Option<String> {
    doc.location()?.pathname().ok()
}

fn clock(doc: &Document) -> Result<Performance> {
    doc.default_view()
        .and_then(|w| w.performance())
        .ok_or("Browser timing unavailable")
}

impl Probe {
    pub fn new(cards: bool) -> Result<Self> {
        let clock = window().performance().ok_or("Browser timing unavailable")?;
        let frame: HtmlIFrameElement = document()
            .create_element("iframe")
            .map_err(|_| "Preview unavailable")?
            .unchecked_into();
        frame.set_title("Live speed check");
        frame.set_tab_index(-1);
        let _ = frame.set_attribute("inert", "");
        if cards {
            let _ = frame.set_attribute("data-defer-audio", "");
        }
        by_id("screen").set_text_content(None);
        frame.set_src("/");
        by_id("screen")
            .append_child(&frame)
            .map_err(|_| "Cannot open preview")?;
        Ok(Self {
            frame,
            clock,
            frames: Frames::default(),
        })
    }

    pub fn connected(&self) -> bool {
        self.frame.is_connected()
    }

    async fn tick(&mut self, deadline: f64) -> Result<()> {
        let next = Promise::new(&mut |resolve, reject| {
            if window().request_animation_frame(&resolve).is_err() {
                let _ = reject.call0(&wasm_bindgen::JsValue::UNDEFINED);
            }
        });
        JsFuture::from(next)
            .await
            .map_err(|_| "Frame timing unavailable")?;
        if !self.connected() || document().hidden() {
            return Err("Interrupted");
        }
        let now = self.clock.now();
        if now > deadline {
            return Err("Timed out");
        }
        self.frames.tick(now);
        Ok(())
    }

    async fn open(&mut self, url: &str) -> Result<Document> {
        if url != "/" {
            self.frame
                .content_window()
                .ok_or("Preview unavailable")?
                .location()
                .replace(url)
                .map_err(|_| "Cannot load page")?;
        }
        let expected = url.split('#').next();
        let deadline = self.clock.now() + TIMEOUT;
        loop {
            self.tick(deadline).await?;
            if let Some(doc) = self.frame.content_document()
                && path(&doc).as_deref() == expected
                && doc.document_element().is_some()
            {
                return Ok(doc);
            }
        }
    }

    async fn home(&mut self, report: &mut Report) -> Result<()> {
        phase(1, "Opening home");
        let doc = self.open("/").await?;
        let perf = clock(&doc)?;
        let root = doc.document_element().ok_or("Homepage unavailable")?;
        let paints = doc.default_view().as_ref().and_then(Paints::start);
        let mut image_started = false;
        let decoded = Rc::new(Cell::new(None));
        let home = report.home.insert(Home::default());
        let deadline = self.clock.now() + TIMEOUT;
        loop {
            if !image_started
                && let Ok(Some(img)) = doc.query_selector(".portrait-image.is-visible")
            {
                image_started = true;
                let image: HtmlImageElement = img.unchecked_into();
                if Reflect::has(&image, &"decode".into()).unwrap_or(false) {
                    let (done, clock) = (decoded.clone(), perf.clone());
                    spawn_local(async move {
                        if JsFuture::from(image.decode()).await.is_ok() {
                            done.set(Some(clock.now().round() as u32));
                        }
                    });
                }
            }
            let status = root.get_attribute("data-ready");
            if status.as_deref() == Some("true") && home.ready.is_none() {
                home.ready = Some(perf.now().round() as u32);
            }
            // Give buffered paints and asynchronous image decoding time to settle.
            let settled = home
                .ready
                .is_some_and(|t| perf.now() >= f64::from(t) + 1200.);
            let frame = self.tick(deadline).await;
            if settled || frame.is_err() {
                if !self.connected() {
                    return Err("Interrupted");
                }
                home.cutoff = perf.now().round() as u32;
                home.capture(&perf);
                home.largest = paints.as_ref().and_then(Paints::latest);
                home.portrait = decoded.get();
                return match frame {
                    Err("Timed out") if home.ready.is_none() => Err("Homepage module timed out"),
                    other => other,
                };
            }
        }
    }

    async fn switch(&mut self, doc: &Document, perf: &Performance) -> Result<Switch> {
        let next = doc
            .query_selector(NEXT)
            .ok()
            .flatten()
            .ok_or("Next link missing")?;
        let target = next
            .get_attribute("href")
            .filter(|href| href.starts_with("/cs/posts/") && href.ends_with('/'))
            .ok_or("Unexpected article link")?;
        let bundled = next.has_attribute("data-bundled");
        let origin = window().location().origin().map_err(|_| "Missing origin")?;
        let url = format!("{origin}{}", ui::reader_resource(&target));
        // The element belongs to a different Window. Call the native click in
        // that realm so the real reader's MouseEvent checks and handlers run.
        let click = perf.now();
        let started = self.clock.now();
        next.unchecked_ref::<HtmlElement>().click();
        let deadline = started + TIMEOUT;
        loop {
            self.tick(deadline).await?;
            if self.frame.content_document().as_ref() != Some(doc) {
                return Err("Reader fell back to a full reload");
            }
            if !next.is_connected()
                && path(doc).as_deref() == Some(&target)
                && doc
                    .query_selector("main[data-reader]")
                    .ok()
                    .flatten()
                    .is_some()
            {
                // Leave a paint opportunity after the reader replaced the body.
                self.tick(deadline).await?;
                return Ok(timing::article(perf, &url, click, bundled));
            }
        }
    }

    async fn reader(&mut self, report: &mut Report) -> Result<()> {
        phase(2, "Opening the first article");
        let doc = self.open(FIRST).await?;
        let perf = clock(&doc)?;
        let deadline = self.clock.now() + TIMEOUT;
        while !doc
            .document_element()
            .is_some_and(|e| e.has_attribute("data-reader-ready"))
        {
            self.tick(deadline).await?;
        }
        report.reader = Some(timing::first_article(&perf));
        for index in 0..SWITCHES {
            phase(
                index + 3,
                &format!("Next article · {} of {SWITCHES}", index + 1),
            );
            let pause = self.clock.now() + 180.;
            while self.clock.now() < pause {
                self.tick(pause + TIMEOUT).await?;
            }
            // Some browsers paint the document after the module becomes ready.
            if index == 0
                && let Some(first) = &mut report.reader
            {
                first.fcp = timing::first_paint(&perf);
            }
            report.switches.push(self.switch(&doc, &perf).await?);
        }
        Ok(())
    }

    async fn comments(&mut self, report: &mut Report) -> Result<()> {
        phase(SWITCHES + 3, "Loading comments");
        let doc = self.open(&format!("{COMMENTS}#waline")).await?;
        let perf = clock(&doc)?;
        let deadline = self.clock.now() + 16_000.;
        loop {
            self.tick(deadline).await?;
            if let Ok(Some(panel)) = doc.query_selector("#waline [data-discussion]") {
                if panel.has_attribute("data-loaded") {
                    report.comments = Some(perf.now().round() as u32);
                    return Ok(());
                }
                if panel
                    .query_selector("[data-comment-page]")
                    .ok()
                    .flatten()
                    .is_some()
                {
                    return Err("Comments unavailable");
                }
            }
        }
    }

    pub async fn run(&mut self, report: &mut Report, cards: &[Card]) -> Result<()> {
        report.connection = timing::connection(&self.clock);
        if !cards.is_empty() {
            return self.cards(report, cards).await;
        }
        let outcome = async {
            self.home(report).await?;
            self.reader(report).await
        }
        .await;
        report.frames = std::mem::take(&mut self.frames);
        outcome?;
        self.comments(report).await
    }
}
