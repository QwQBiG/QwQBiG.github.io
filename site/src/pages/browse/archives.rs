//! Keep the catalog's chronological order, grouping only the public posts by local date.
use super::count;
use crate::{articles::Post, reader};
use chrono::Datelike;
use dioxus::prelude::*;
use std::collections::BTreeMap;

const ART: &str = include_str!("../../../archives.svg");
type SeriesUrls<'a> = BTreeMap<&'a str, &'a str>;

pub(super) fn page(catalog: &[Post], pkg: &crate::assets::ReaderAssets) -> Element {
    let series: SeriesUrls<'_> = catalog
        .iter()
        .filter(|p| p.record.collection)
        .map(|p| (p.record.title.as_str(), p.record.path.as_str()))
        .collect();
    let posts: Vec<_> = catalog.iter().filter(|p| !p.record.collection).collect();
    let years: Vec<_> = posts
        .chunk_by(|a, b| a.when.year() == b.when.year())
        .collect();

    rsx! {
        {reader::head("Archives", "Browse posts by year and month.", "/archives/", pkg, false)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("archives")}
            main { class: "flex-1 pt-24 pb-12", "data-reader": "", tabindex: "-1",
                div { class: "archive-index max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    header { class: "browse-header",
                        h1 { "Archives" }
                        div { class: "controls",
                            nav { class: "years", "aria-label": "Jump to a year",
                                for items in &years { {year_link(items)} }
                            }
                        }
                        svg { class: "illustration", "viewBox": "0 0 244 144", "fill": "none",
                            "aria-hidden": "true", "focusable": "false", dangerous_inner_html: ART }
                    }
                    for items in &years { {year(items, &series)} }
                }
            }
            {reader::footer()}
        }
    }
}

fn year_link(posts: &[&Post]) -> Element {
    let year = posts[0].when.year();
    let n = posts.len();
    let label = count(n, "post");
    rsx! {
        a { href: "#year-{year}", "aria-label": "{year}, {label}", "{year} " small { "{n}" } }
    }
}

fn year(posts: &[&Post], series: &SeriesUrls<'_>) -> Element {
    let year = posts[0].when.year();
    let total = count(posts.len(), "post");
    let months: Vec<_> = posts
        .chunk_by(|a, b| a.when.month() == b.when.month())
        .collect();
    rsx! {
        section { class: "archive-year", id: "year-{year}", "aria-labelledby": "title-{year}",
            div { class: "index",
                h2 { id: "title-{year}", "{year} " small { "{total}" } }
                nav { class: "months", "aria-label": "Months in {year}",
                    for items in &months { {month_link(items[0])} }
                }
            }
            div { class: "timeline",
                for items in &months { {month(items, series)} }
            }
        }
    }
}

fn month_link(first: &Post) -> Element {
    let key = first.when.format("%Y-%m");
    let label = first.when.format("%B %Y");
    let short = first.when.format("%b");
    rsx! { a { href: "#month-{key}", "aria-label": "{label}", "{short}" } }
}

fn month(posts: &[&Post], series: &SeriesUrls<'_>) -> Element {
    let first = posts[0];
    let key = first.when.format("%Y-%m");
    let name = first.when.format("%B");
    let year = first.when.year();
    let total = count(posts.len(), "post");
    rsx! {
        section { class: "month", id: "month-{key}", "aria-label": "{name} {year}",
            h3 {
                "{name}"
                a { class: "year-link", href: "#year-{year}", "aria-label": "Back to {year}", "{year} ↑" }
                small { "{total}" }
            }
            for items in posts.chunk_by(|a, b| a.when.day() == b.when.day()) { {day(items, series)} }
        }
    }
}

fn day(posts: &[&Post], series: &SeriesUrls<'_>) -> Element {
    let first = posts[0];
    let date = first.datetime();
    let number = first.when.format("%d");
    let label = first.when.format("Open %B %-d, %Y in the calendar");
    let shared = first
        .record
        .series
        .first()
        .filter(|name| {
            !name.is_empty()
                && posts.len() > 1
                && posts.iter().all(|p| p.record.series.first() == Some(*name))
        })
        .and_then(|name| series.get(name.as_str()).map(|href| (name, href)));
    rsx! {
        div { class: "day",
            a { class: "day-link", href: "/calendar/#{date}", "aria-label": "{label}", title: "Open in calendar",
                time { datetime: "{date}", "{number}" }
            }
            div {
                if let Some((name, href)) = shared {
                    a { class: "shared-series", href: "{href}", "{name} →" }
                }
                for post in posts {
                    a { class: "archive-item", href: "{post.record.path}",
                        "data-source": post.record.source.as_deref(),
                        span { "{post.record.title}" }
                        if let Some(name) = post.record.series.first().filter(|name| shared.is_none() && !name.is_empty()) {
                            small { "{name}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_posts_are_grouped_and_shared_links_require_a_public_series() -> anyhow::Result<()> {
        let mut rows = crate::content::scan(std::path::Path::new(crate::content::DEFAULT))?
            .public
            .articles;
        rows.truncate(4);
        for (i, row) in rows.iter_mut().enumerate() {
            row.date = match i {
                0 => "2023-12-31T16:00:00Z",
                1 => "2024-01-01T03:00:00+08:00",
                2 => "2023-12-31T15:59:59Z",
                _ => "2022-02-01T00:00:00Z",
            }
            .parse()?;
            row.series = vec!["Books".into()];
            row.collection = i == 3;
            if row.collection {
                row.title = "Books".into();
            }
        }
        let mut posts = crate::articles::catalog(rows)?;
        let render = |posts: &[Post]| {
            dioxus_ssr::render_element(page(posts, &crate::assets::ReaderAssets::fixture()))
        };
        let html = render(&posts);
        assert_eq!(html.matches("class=\"archive-item\"").count(), 3);
        assert_eq!(html.matches("class=\"shared-series\"").count(), 1);
        assert_eq!(html.matches("/calendar/#2024-01-01").count(), 1);
        assert!(html.contains("/calendar/#2023-12-31"));
        assert!(!html.contains("#year-2022"));
        posts.retain(|p| !p.record.collection);
        assert!(!render(&posts).contains("class=\"shared-series\""));
        Ok(())
    }
}
