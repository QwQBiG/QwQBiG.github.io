//! Click the actual homepage controls so the site's transition and prefetch
//! policies also run. Never follow social links or start a timer or player.
use super::{Probe, Result, TIMEOUT, clock, path};
use crate::{
    report::{CardResult, CardTiming, Frames, Report},
    timing,
};
use ui::by_id;
use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlAnchorElement, HtmlElement};

#[derive(Clone, Copy)]
pub struct Card {
    pub name: &'static str,
    selector: &'static str,
    ready: &'static str,
}

const fn card(name: &'static str, selector: &'static str, ready: &'static str) -> Card {
    Card {
        name,
        selector,
        ready,
    }
}

const READER: &str = "html[data-reader-ready] main[data-reader]";
const PORTRAIT: &str = ".portrait-expression-button";
pub const DEFAULT_COUNT: usize = 7;
pub const CARDS: &[Card] = &[
    card(
        "Timer",
        ".home-clock-slot a[href^='/timer/']",
        "html[data-ready=true] [data-primary]:enabled",
    ),
    card(
        "Calendar",
        "#calendar-month-year",
        ".calendar-card[data-ready]",
    ),
    card(
        "Portrait",
        PORTRAIT,
        "character-portrait:not([data-expression=Smile]) button[aria-busy=false]",
    ),
    card("About", "#navCard a[href='/about/']", ".folio[data-ready]"),
    card("Projects", "#navCard a[href='/projects/']", READER),
    card(
        "Search",
        "#navCard a[href='/search/']",
        "#search-results[data-query]",
    ),
    card(
        "Gallery",
        "a[href='/gallery/']",
        "html[data-wall-placed]:not([data-gallery-entrance]) [data-photo-wall][data-interactive] .gallery-image img[data-decoded]",
    ),
    card("Posts", "a[data-stat=posts]", READER),
    card("Series", "a[data-stat=series]", READER),
    card("Tags", "a[data-stat=tags]", READER),
    card("Archives", "#navCard a[href='/archives/']", READER),
    card("Poetry", "a[data-stat=poetry]", READER),
    card("Top tag", "a.tag[href^='/tags/']", READER),
    card("Latest post", "a[data-latest-posts]", READER),
    // Keep the original stat-card probes comparable and the default run short.
    card(
        "Welcome · Posts",
        ".welcome-card-offset a[href='/cs/']",
        READER,
    ),
    card(
        "Welcome · Series",
        ".welcome-card-offset a[href='/series/']",
        READER,
    ),
];

fn matches(doc: &Document, selector: &str) -> bool {
    doc.query_selector(selector).ok().flatten().is_some()
}

impl Card {
    fn control(self, doc: &Document) -> Result<(HtmlElement, Option<String>)> {
        let element = doc
            .query_selector(self.selector)
            .ok()
            .flatten()
            .ok_or("Missing link")?;
        if self.selector == PORTRAIT {
            return Ok((element.unchecked_into(), None));
        }
        // instanceof checks use the outer realm. Verify the tag in the preview.
        if element.local_name() != "a" {
            return Err("Not a link");
        }
        let anchor: HtmlAnchorElement = element.unchecked_into();
        let origin = ui::window()
            .location()
            .origin()
            .map_err(|_| "Origin unavailable")?;
        if anchor.origin() != origin
            || !anchor.target().is_empty()
            || anchor.has_attribute("download")
        {
            return Err("Skipped external link");
        }
        let target = anchor.pathname();
        Ok((anchor.into(), Some(target)))
    }
}

impl Probe {
    async fn prepare_home(&mut self) -> Result<Document> {
        let home = self.open("/").await?;
        let deadline = self.clock.now() + TIMEOUT;
        while !matches(&home, "html[data-ready=true]") {
            self.tick(deadline).await?;
        }
        Ok(home)
    }

    async fn measure_card(&mut self, card: Card, home: Document) -> Result<CardTiming> {
        let (control, target) = card.control(&home)?;
        let deadline = self.clock.now() + TIMEOUT;
        control.scroll_into_view();
        self.tick(deadline).await?;
        self.tick(deadline).await?;
        by_id("phase").set_inner_text(&format!("Opening {}", card.name));
        self.frames = Frames::default();
        let start = self.clock.now();
        self.frames.tick(start);
        control.click();

        let deadline = start + TIMEOUT;
        let page = if let Some(ref expected) = target {
            loop {
                self.tick(deadline).await?;
                if let Some(doc) = self.frame.content_document()
                    && doc != home
                    && path(&doc).as_ref() == Some(expected)
                {
                    break doc;
                }
            }
        } else {
            home
        };
        let perf = clock(&page)?;
        while !matches(&page, card.ready) {
            if matches(
                &page,
                "#search-results [data-retry], .portrait-expression-button[title^='Image unavailable']",
            ) {
                return Err("Content unavailable");
            }
            self.tick(deadline).await?;
        }
        self.tick(deadline).await?;
        let elapsed = self.clock.now() - start;
        // Both clocks advance at the same rate, but each navigation starts
        // a new child timeline. An in-place expression has no navigation.
        let frames = std::mem::take(&mut self.frames);
        let mut navigation = target.map(|_| timing::destination(&perf, elapsed));
        // A cached page can become interactive before the browser publishes
        // its paint entries. Keep this grace period out of both measurements.
        if let Some(nav) = &mut navigation {
            let until = self.clock.now() + 150.;
            while nav.paint.is_none() && self.clock.now() < until && self.tick(until).await.is_ok()
            {
                nav.paint = timing::first_paint(&perf);
            }
        }
        Ok(CardTiming {
            elapsed: elapsed.round() as u32,
            navigation,
            frames,
        })
    }

    pub(super) async fn cards(&mut self, report: &mut Report, cards: &[Card]) -> Result<()> {
        for (i, &card) in cards.iter().enumerate() {
            by_id("step").set_inner_text(&format!("Card {} of {}", i + 1, cards.len()));
            by_id("phase").set_inner_text(&format!("Preparing {}", card.name));
            if i > 0 {
                // A fresh frame drops the previous navigation and any unfinished
                // loads, including when the previous destination timed out.
                *self = Self::new(true)?;
            }
            // The homepage is required for every sample. If it cannot load,
            // don't repeat the same timeout for every remaining selection.
            let home = match self.prepare_home().await {
                Ok(home) => home,
                Err(error) => {
                    report.cards.push(CardResult {
                        name: card.name,
                        result: Err("Home unavailable"),
                    });
                    return Err(error);
                }
            };
            let result = self.measure_card(card, home).await;
            if !self.connected() {
                return Err("Interrupted");
            }
            report.cards.push(CardResult {
                name: card.name,
                result,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_card_has_a_distinct_home_control() {
        for (i, card) in CARDS.iter().enumerate() {
            assert!(
                CARDS[..i]
                    .iter()
                    .all(|c| c.name != card.name && c.selector != card.selector)
            );
        }
        assert!(CARDS[..DEFAULT_COUNT].iter().any(|c| c.name == "Gallery"));
    }
}
