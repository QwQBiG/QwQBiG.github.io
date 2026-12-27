//! Only timings and the manually selected connection leave the running view.
use std::fmt::Write;

pub const SWITCHES: usize = 5;

#[derive(Default)]
pub struct Report {
    pub network: &'static str,
    pub proxy: bool,
    pub cards: Vec<CardResult>,
    pub connection: Connection,
    pub home: Option<Home>,
    pub reader: Option<ArticleLoad>,
    pub switches: Vec<Switch>,
    pub frames: Frames,
    pub comments: Option<u32>,
}

#[derive(Default)]
pub struct Connection {
    pub dns: Option<u32>,
    pub connect: Option<u32>,
    pub first_byte: Option<u32>,
}

#[derive(Default)]
pub struct Home {
    pub ttfb: Option<u32>,
    pub fcp: Option<u32>,
    pub largest: Option<u32>,
    pub ready: Option<u32>,
    pub transfer: Option<u32>,
    pub after_document: Option<u32>,
    pub portrait: Option<u32>,
    pub cutoff: u32,
}

pub struct ArticleLoad {
    pub ready: u32,
    pub ttfb: Option<u32>,
    pub fcp: Option<u32>,
    pub transfer: Option<u32>,
}

pub struct Switch {
    pub bundled: bool,
    pub elapsed: u32,
    pub wait: Option<u32>,
    pub lead: Option<u32>,
}

pub struct CardResult {
    pub name: &'static str,
    pub result: Result<CardTiming, &'static str>,
}

pub struct CardTiming {
    pub elapsed: u32,
    pub navigation: Option<Navigation>,
    pub frames: Frames,
}

pub struct Navigation {
    pub before: Option<u32>,
    pub ttfb: Option<u32>,
    pub paint: Option<u32>,
}

#[derive(Default)]
pub struct Frames {
    last: Option<f64>,
    samples: usize,
    slow: usize,
    worst: u32,
}

impl Frames {
    pub fn tick(&mut self, now: f64) {
        if let Some(last) = self.last.replace(now) {
            let gap = now - last;
            self.samples += 1;
            self.slow += usize::from(gap > 50.);
            self.worst = self.worst.max(gap.round() as u32);
        }
    }
}

pub fn ms(value: Option<u32>) -> String {
    value.map_or_else(|| "—".into(), |t| format!("{t} ms"))
}

impl Report {
    pub fn median(&self) -> Option<u32> {
        if self.switches.len() != SWITCHES {
            return None;
        }
        let mut values: Vec<_> = self.switches.iter().map(|s| s.elapsed).collect();
        values.sort_unstable();
        Some(values[SWITCHES / 2])
    }

    pub fn label(&self) -> String {
        let suffix = if self.proxy { " · proxy" } else { "" };
        format!("{}{suffix}", self.network)
    }

    fn card_text(&self, out: &mut String) {
        out.push_str("Home cards · simulated click to ready frame, including exit motion. Automatic home preloading off.\n");
        out.push_str("TTFB and FCP start at destination navigation. Shared files may be cached.\n");
        for sample in &self.cards {
            let _ = write!(out, "{} · ", sample.name);
            match &sample.result {
                Err(message) => {
                    let _ = writeln!(out, "{message}");
                }
                Ok(value) => {
                    let _ = write!(out, "{} ms", value.elapsed);
                    if let Some(nav) = &value.navigation {
                        let _ = write!(
                            out,
                            " · before navigation {} · TTFB {} · FCP {}",
                            ms(nav.before),
                            ms(nav.ttfb),
                            ms(nav.paint)
                        );
                    }
                    let _ = writeln!(
                        out,
                        " · gaps >50 ms {}/{} · longest {} ms",
                        value.frames.slow, value.frames.samples, value.frames.worst
                    );
                }
            }
        }
        out.push_str("— means unavailable. Gallery timing ends at the first decoded photo on the interactive wall.");
    }

    pub fn text(&self, result: &str) -> String {
        let mut out = format!("iqwqi.win · Speed check v4 · {}\n{result}\n", self.label());
        let c = &self.connection;
        let _ = writeln!(
            out,
            "Check page · DNS {} · connect {} · TTFB {}",
            ms(c.dns),
            ms(c.connect),
            ms(c.first_byte)
        );
        if !self.cards.is_empty() {
            self.card_text(&mut out);
            return out;
        }
        if let Some(h) = &self.home {
            let _ = writeln!(
                out,
                "Home · TTFB {} · FCP {} · early LCP {}\nModule ready {} · portrait decoded {} · observed until {} ms",
                ms(h.ttfb),
                ms(h.fcp),
                ms(h.largest),
                ms(h.ready),
                ms(h.portrait),
                h.cutoff
            );
            if matches!((h.fcp, h.largest), (Some(first), Some(largest)) if largest < first) {
                out.push_str("Early LCP precedes FCP. Treat paint timings as inconsistent.\n");
            }
            let bytes = h.transfer.map_or_else(|| "—".into(), |n| format!("{n} B"));
            let _ = writeln!(
                out,
                "Home document · transferred {bytes} · response end to ready {}",
                ms(h.after_document)
            );
        }
        if let Some(reader) = &self.reader {
            let bytes = reader
                .transfer
                .map_or_else(|| "—".into(), |n| format!("{n} B"));
            let _ = writeln!(
                out,
                "First article ready {} ms · TTFB {} · FCP {} · document {bytes}",
                reader.ready,
                ms(reader.ttfb),
                ms(reader.fcp)
            );
        }
        out.push_str("Next article · simulated click to frame after content swap\n");
        for (index, sample) in self.switches.iter().enumerate() {
            let _ = writeln!(
                out,
                "{}. {} · wait {} · after wait {} · prefetch lead {}{}",
                index + 1,
                ms(Some(sample.elapsed)),
                ms(sample.wait),
                ms(sample
                    .wait
                    .and_then(|wait| sample.elapsed.checked_sub(wait))),
                ms(sample.lead),
                if sample.bundled {
                    " · included with article"
                } else {
                    ""
                }
            );
        }
        let _ = writeln!(
            out,
            "Median {} · slowest {}",
            ms(self.median()),
            ms(self.switches.iter().map(|s| s.elapsed).max())
        );
        let f = &self.frames;
        if f.samples > 0 {
            let _ = writeln!(
                out,
                "Home + reader frame gaps over 50 ms · {}/{} · longest {} ms",
                f.slow, f.samples, f.worst
            );
        }
        let _ = writeln!(out, "Comments page to list {}", ms(self.comments));
        out.push_str("Same-site preview · connection or cache may be warm. — means unavailable.");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_series_has_a_median_and_order_is_preserved() {
        let mut report = Report::default();
        for elapsed in [410, 90, 720, 75, 150] {
            assert_eq!(report.median(), None);
            report.switches.push(Switch {
                bundled: false,
                elapsed,
                wait: None,
                lead: None,
            });
        }
        assert_eq!(report.median(), Some(150));
        let text = report.text("Complete");
        assert!(text.contains("1. 410 ms · wait — · after wait — · prefetch lead —"));
        assert!(text.contains("slowest 720 ms"));
    }

    #[test]
    fn report_distinguishes_a_cached_document_and_a_warm_article_from_missing_data() {
        let report = Report {
            home: Some(Home {
                transfer: Some(0),
                after_document: Some(43),
                ..Home::default()
            }),
            switches: vec![Switch {
                bundled: false,
                elapsed: 127,
                wait: Some(0),
                lead: Some(180),
            }],
            ..Report::default()
        };
        let text = report.text("Complete");
        assert!(text.contains("Speed check v4"));
        assert!(text.contains("Home document · transferred 0 B · response end to ready 43 ms"));
        assert!(text.contains("1. 127 ms · wait 0 ms · after wait 127 ms · prefetch lead 180 ms"));
    }

    #[test]
    fn the_first_switch_can_use_a_bundled_article_without_a_request() {
        let report = Report {
            reader: Some(ArticleLoad {
                ready: 123,
                ttfb: Some(100),
                fcp: Some(115),
                transfer: Some(987),
            }),
            switches: vec![Switch {
                elapsed: 50,
                bundled: true,
                wait: Some(0),
                lead: None,
            }],
            ..Report::default()
        };
        let text = report.text("Complete");
        assert!(
            text.contains("First article ready 123 ms · TTFB 100 ms · FCP 115 ms · document 987 B")
        );
        assert!(
            text.contains("wait 0 ms · after wait 50 ms · prefetch lead — · included with article")
        );
    }

    #[test]
    fn a_card_error_does_not_hide_successes_or_invent_article_metrics() {
        let report = Report {
            network: "Wi-Fi",
            proxy: true,
            cards: vec![
                CardResult {
                    name: "Timer",
                    result: Err("Timed out"),
                },
                CardResult {
                    name: "Calendar",
                    result: Ok(CardTiming {
                        elapsed: 875,
                        frames: Frames::default(),
                        navigation: Some(Navigation {
                            before: Some(650),
                            ttfb: Some(105),
                            paint: None,
                        }),
                    }),
                },
            ],
            ..Report::default()
        };
        let text = report.text("Partial");
        for line in [
            "Wi-Fi · proxy",
            "Timer · Timed out",
            "Calendar · 875 ms",
            "TTFB 105 ms · FCP —",
        ] {
            assert!(text.contains(line));
        }
        assert!(!text.contains("First article"));
    }

    #[test]
    fn warn_on_inconsistent_paint_order_without_rewriting_the_sample() {
        let report = Report {
            home: Some(Home {
                fcp: Some(2149),
                largest: Some(1855),
                ..Home::default()
            }),
            ..Report::default()
        };
        let text = report.text("Complete");
        assert!(text.contains("early LCP 1855 ms"));
        assert!(text.contains("precedes FCP"));
    }

    #[test]
    fn frame_gaps_are_measured_after_the_first_frame() {
        let mut frames = Frames::default();
        for timestamp in [500., 550., 633., 649.] {
            frames.tick(timestamp);
        }
        assert_eq!((frames.slow, frames.samples, frames.worst), (1, 3, 83));
    }
}
