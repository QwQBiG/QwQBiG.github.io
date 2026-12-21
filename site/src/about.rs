//! The cover, record and yearly lists are fully readable before WebAssembly starts.
mod catalogue;
mod disc;

use crate::{articles::Post, content::Poem, poetry, profile, reader};
use chrono::{DateTime, Datelike, FixedOffset};
use dioxus::prelude::*;
use percent_encoding::percent_decode_str;
use std::fmt::Write;

const YEARS_PER_DISC: usize = 6;
const PREFACE: &str = "/poetry/posts/folder-01/st000_前言/";

struct Work<'a> {
    when: DateTime<FixedOffset>,
    title: &'a str,
    href: String,
    poem: bool,
    excerpt: Option<&'a str>,
}

struct Year<'a> {
    number: i32,
    works: &'a [Work<'a>],
    notes: usize,
}

fn works<'a>(posts: &'a [Post], poems: &'a [Poem]) -> Vec<Work<'a>> {
    let notes = posts
        .iter()
        .filter(|post| !post.record.collection)
        .map(|post| Work {
            when: post.when,
            title: &post.record.title,
            href: post.href.clone(),
            poem: false,
            excerpt: None,
        });
    let poems = poems.iter().map(|poem| Work {
        when: poetry::when(poem),
        title: &poem.title,
        href: poetry::href(poem),
        poem: true,
        excerpt: poem
            .excerpt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    });
    let mut entries: Vec<_> = notes.chain(poems).collect();
    // A snapshot may point some works at the live site. The destination
    // must not affect how the original slugs break publication-time ties.
    entries.sort_by(|a, b| {
        b.when
            .cmp(&a.when)
            .then_with(|| a.path().encode_utf16().cmp(b.path().encode_utf16()))
    });
    entries
}

impl Work<'_> {
    fn path(&self) -> std::borrow::Cow<'_, str> {
        let path = self
            .href
            .strip_prefix("https://iqwqi.win")
            .unwrap_or(&self.href);
        percent_decode_str(path).decode_utf8_lossy()
    }
}

fn by_year<'a>(works: &'a [Work<'a>]) -> Vec<Year<'a>> {
    works
        .chunk_by(|a, b| a.when.year() == b.when.year())
        .map(|works| Year {
            number: works[0].when.year(),
            notes: works.iter().filter(|w| !w.poem).count(),
            works,
        })
        .collect()
}

// Fill from the oldest end. Adding a new year never shifts a completed disc.
fn volumes<'a>(years: &'a [Year<'a>]) -> Vec<&'a [Year<'a>]> {
    years.rchunks(YEARS_PER_DISC).rev().collect()
}

fn range(years: &[Year], separator: &str) -> String {
    let oldest = years[years.len() - 1].number;
    let newest = years[0].number;
    if oldest == newest {
        oldest.to_string()
    } else {
        format!("{oldest}{separator}{newest}")
    }
}

fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

pub fn page(pkg: &str, posts: &[Post], poems: &[Poem]) -> Element {
    let entries = works(posts, poems);
    let years = by_year(&entries);
    let discs = volumes(&years);
    let imprint = (!years.is_empty()).then(|| range(&years, " — "));
    let inscription = entries
        .iter()
        .find(|w| w.poem && w.path() == PREFACE)
        .and_then(|w| w.excerpt.map(|text| (&w.href, text)));
    rsx! {
        {profile::head(pkg, true)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("")}
            main { class: "folio",
                div { class: "jewel",
                    header { class: "booklet",
                        div { class: "cover",
                            div { class: "cover-art", {profile::portrait()} }
                            div { class: "imprint",
                                span { "About the author" }
                                if let Some(span_text) = &imprint {
                                    span { "{span_text}" }
                                }
                            }
                            if let Some((href, verse)) = inscription {
                                a { class: "inscription", lang: "zh-CN", href: "{href}", "{verse}" }
                            }
                            h1 { "iqwqi" }
                        }
                        div { class: "liner",
                            p { lang: "zh-CN",
                                "这个博客收着我的" a { href: "/cs/", "计算机学习笔记" }
                                "和自己做的小项目。写代码之外，我也写诗，陆陆续续攒成了一本"
                                a { href: "/poetry/", "《随吐集》" } "。"
                            }
                            nav { "aria-label": "More from iqwqi",
                                a { class: "plain-action", href: "https://github.com/QwQBiG", span { "GitHub ↗" } }
                                a { class: "plain-action", href: "/gallery/", span { "Gallery →" } }
                            }
                        }
                    }
                    for index in 0..discs.len() {
                        {volume(&discs, index)}
                    }
                }
                if !years.is_empty() {
                    section { class: "catalogue", "aria-label": "Works by year",
                        for year in &years { {catalogue::panel(year)} }
                        span { class: "sr-only", "data-year-status": "", "aria-live": "polite" }
                    }
                    style { dangerous_inner_html: fallback(&discs) }
                }
            }
            {reader::footer()}
        }
    }
}

fn volume(discs: &[&[Year]], index: usize) -> Element {
    let years = discs[index];
    let oldest = years[years.len() - 1].number;
    let total = count(years.iter().map(|y| y.works.len()).sum(), "work");
    let latest = index == 0;
    let link = |disc: &&[Year]| (disc[0].number, range(disc, "–"));
    let older = discs.get(index + 1).map(link);
    let newer = index.checked_sub(1).and_then(|i| discs.get(i)).map(link);
    rsx! {
        section { class: "tray disc-volume", "data-disc-volume": "{oldest}",
            "data-latest-disc": latest.then_some("true"), "aria-labelledby": "disc-title-{oldest}",
            div { class: "disc-title",
                h2 { id: "disc-title-{oldest}", "Collected works" }
                span { "{total}" if discs.len() > 1 { " on this disc" } }
            }
            div { class: "platter", {disc::platter(years)} }
            p { class: "guide", "Choose a ring to explore a year. Each mark is a work." }
            nav { class: "year-picker", "aria-label": "Choose a publication year",
                for (slot, year) in years.iter().enumerate() {
                    a { href: "#year-{year.number}", "data-slot": "{slot}",
                        class: if latest && slot == 0 { "year-link initial-year" } else { "year-link" },
                        "aria-controls": "year-{year.number}", "{year.number}"
                    }
                }
            }
            for (slot, year) in years.iter().enumerate() {
                {caption(year, latest && slot == 0)}
            }
            if discs.len() > 1 {
                nav { class: "volume-picker", "aria-label": "Browse discs",
                    if let Some((year, label)) = &older {
                        a { class: "volume-link older plain-action", href: "#year-{year}", "aria-label": "Older disc, {label}",
                            span { i { "aria-hidden": "true", "←" } " {label}" }
                        }
                    }
                    span { class: "volume-number", "Disc {discs.len() - index} of {discs.len()}" }
                    if let Some((year, label)) = &newer {
                        a { class: "volume-link newer plain-action", href: "#year-{year}", "aria-label": "Newer disc, {label}",
                            span { "{label} " i { "aria-hidden": "true", "→" } }
                        }
                    }
                }
            }
        }
    }
}

fn caption(year: &Year, selected: bool) -> Element {
    let notes = count(year.notes, "note");
    let poems = count(year.works.len() - year.notes, "poem");
    rsx! {
        div { class: "year-caption", "data-caption-year": "{year.number}", "data-current": selected.then_some("true"),
            div { class: "track-key",
                span { class: "notes", "{notes}" }
                span { class: "poems", "{poems}" }
            }
            a { class: "view-works plain-action", "data-view-works": "", href: "#year-{year.number}", "aria-label": "View works from {year.number}",
                span { "View works " i { "aria-hidden": "true", "↓" } }
            }
        }
    }
}

// Resolve native year fragments both on a slow start and if WASM never runs.
// Only numeric publication years are interpolated into the CSS.
fn fallback(discs: &[&[Year]]) -> String {
    let root = ".folio:not([data-ready])";
    let mut css = format!(
        "{root}:has(.year-panel:target) [data-disc-year]{{ --disc-active:0 }}
         {root}:has(.year-panel:target) .year-caption{{display:none}}
         {root}:not(:has(.year-panel:target)) .initial-year{{background:#fffc;color:#553260}}"
    );
    if discs.len() > 1 {
        write!(css, "@supports selector(:has(*)){{{root} .disc-volume:not([data-latest-disc]),{root}:has(.year-panel:target) .disc-volume{{display:none}}}}").unwrap();
    }
    for years in discs {
        let oldest = years[years.len() - 1].number;
        for year in *years {
            let n = year.number;
            let selected = format!("{root}:has(#year-{n}:target)");
            write!(
                css,
                "{selected} [data-disc-year='{n}']{{--disc-active:1}}
                 {selected} .year-link[href='#year-{n}']{{background:#fffc;color:#553260}}
                 {selected} [data-caption-year='{n}']{{display:flex}}"
            )
            .unwrap();
            if discs.len() > 1 {
                write!(
                    css,
                    "{selected} [data-disc-volume='{oldest}']{{display:var(--tray-display,flex)}}"
                )
                .unwrap();
            }
        }
    }
    css
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{articles, content::Record};
    use anyhow::Result;

    fn poem(title: &str, date: &str) -> Poem {
        Poem {
            path: format!("/poetry/posts/{title}/"),
            title: title.into(),
            date: date.parse().unwrap(),
            ..Poem::default()
        }
    }

    #[test]
    fn new_publication_years_never_reshuffle_older_records() {
        let dates = [
            2044, 2040, 2037, 2035, 2034, 2032, 2028, 2026, 2024, 2022, 2021, 2018, 2010,
        ];
        let poems: Vec<_> = dates
            .iter()
            .map(|y| poem(&y.to_string(), &format!("{y}-01-01T00:00:00Z")))
            .collect();
        let entries = works(&[], &poems);
        let years = by_year(&entries);
        for (n, sizes) in [
            (0, vec![]),
            (1, vec![1]),
            (6, vec![6]),
            (7, vec![1, 6]),
            (12, vec![6, 6]),
            (13, vec![1, 6, 6]),
        ] {
            let discs = volumes(&years[years.len() - n..]);
            assert_eq!(discs.iter().map(|d| d.len()).collect::<Vec<_>>(), sizes);
            if n >= 6 {
                assert_eq!(range(discs.last().unwrap(), "–"), "2010–2026");
            }
        }
        let html = dioxus_ssr::render_element(page("/pkg", &[], &poems));
        assert_eq!(html.matches("class=\"tray disc-volume\"").count(), 3);
        assert_eq!(html.matches("data-latest-disc=\"true\"").count(), 1);
        assert!(html.contains("Older disc, 2028–2040"));
        assert!(html.contains("Newer disc, 2044"));
        assert!(html.contains("Disc 3 of 3"));
    }

    #[test]
    fn the_disc_uses_shanghai_midnight_and_leap_days() {
        let poems = [
            poem("old", "2024-12-31T15:59:00Z"),
            poem("new", "2024-12-31T16:00:00Z"),
            poem("leap", "2024-02-28T16:05:00Z"),
        ];
        let entries = works(&[], &poems);
        let years = by_year(&entries);
        assert_eq!(years.len(), 2);
        assert_eq!(years[0].number, 2025);
        assert_eq!(years[0].works[0].when.ordinal0(), 0);
        assert_eq!(years[1].works[0].when.ordinal0(), 365);
        assert_eq!(years[1].works[1].when.ordinal0(), 59);
        let html = dioxus_ssr::render_element(disc::platter(&years));
        let january = dioxus_ssr::render_element(disc::platter(&years[..1]));
        assert!(january.contains("M250.0 94.2L250.0 90.8"));
        assert_eq!(html.matches("class=\"track-hit\"").count(), 2);
    }

    #[test]
    fn same_day_notes_and_poems_have_distinct_marks_and_real_quotes() -> Result<()> {
        let date = "2026-04-05T08:00:00+08:00";
        let post = |name: &str, collection| Record {
            path: format!("/cs/posts/{name}/"),
            date: date.into(),
            title: name.into(),
            description: String::new(),
            tags: vec![],
            series: vec![],
            weight: 0,
            collection,
            pin: false,
            body: None,
        };
        let posts = articles::catalog(vec![post("series", true), post("note", false)])?;
        let mut song = poem("song", date);
        song.excerpt = Some("first\r\nsecond\nthird".into());
        song.body = Some("body".into());
        let poems = [song];
        let entries = works(&posts, &poems);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].title, "note");
        let years = by_year(&entries);
        let html = dioxus_ssr::render_element(disc::platter(&years));
        assert_eq!(html.matches("data-marks=\"1\"").count(), 2);
        let html = dioxus_ssr::render_element(catalogue::panel(&years[0]));
        assert!(html.contains("href=\"https://iqwqi.win/cs/posts/note/\""));
        assert!(html.contains("href=\"/poetry/posts/song/\""));
        assert!(html.contains("first\nsecond</blockquote>"));
        assert!(!html.contains("<figure"));
        Ok(())
    }

    #[test]
    fn poem_only_years_feature_verse_and_keep_all_links_in_static_html() {
        let mut poems: Vec<_> = (1..=4)
            .map(|i| poem(&i.to_string(), "2023-07-01T02:00:00Z"))
            .collect();
        poems[0].description = "Not a verse".into();
        let html = dioxus_ssr::render_element(page("/pkg", &[], &poems));
        assert!(!html.contains("<blockquote"));
        assert!(html.contains("Show 1 more poem"));
        assert!(html.contains("href=\"https://iqwqi.win/poetry/posts/4/\""));
        poems[0].excerpt = Some("A verse".into());
        let html = dioxus_ssr::render_element(page("/pkg", &[], &poems));
        assert!(html.contains("poem-list has-verse"));
        assert!(html.contains("A verse</blockquote>"));
    }
}
