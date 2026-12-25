//! A series has two orders: chapters for reading and publication dates for discovery.
use super::count;
use crate::{
    articles::{Post, series_members},
    reader,
};
use dioxus::prelude::*;
use std::{cmp::Reverse, collections::BTreeSet};

const ART: &str = include_str!("../../../series.svg");

struct Series<'a> {
    entry: &'a Post,
    members: Vec<&'a Post>,
    latest: Option<&'a Post>,
}

fn directory(catalog: &[Post]) -> Vec<Series<'_>> {
    let mut groups: Vec<_> = catalog
        .iter()
        .filter(|p| p.record.collection)
        .map(|entry| {
            let members = series_members(catalog, std::slice::from_ref(&entry.record.title));
            let latest = members
                .iter()
                .copied()
                .min_by_key(|p| (Reverse(p.when), &p.record.path));
            Series {
                entry,
                members,
                latest,
            }
        })
        .collect();
    groups.sort_by_key(|group| {
        let newest = group.latest.unwrap_or(group.entry);
        (
            !group.entry.record.pin,
            Reverse(newest.when),
            &newest.record.path,
        )
    });
    groups
}

pub(super) fn page(posts: &[Post], pkg: &crate::assets::ReaderAssets) -> Element {
    let groups = directory(posts);
    let unique: BTreeSet<_> = groups
        .iter()
        .flat_map(|g| &g.members)
        .map(|p| &p.record.path)
        .collect();
    let total = count(unique.len(), "post");
    let n = groups.len();

    rsx! {
        {reader::head("Series", "Browse posts by series.", "/series/", pkg, false)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("series")}
            main { class: "flex-1 pt-24 pb-12", "data-reader": "", tabindex: "-1",
                div { class: "series-index max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    header { class: "browse-header compact",
                        h1 { "Series" }
                        div { class: "controls", p { class: "summary", "{total} across {n} series" } }
                        svg { class: "illustration", "viewBox": "0 0 244 144", "fill": "none",
                            "aria-hidden": "true", "focusable": "false", dangerous_inner_html: ART }
                    }
                    div { class: "grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5",
                        for group in &groups { {card(group)} }
                    }
                    if groups.is_empty() { p { "No series yet." } }
                }
            }
            {reader::footer()}
        }
    }
}

fn card(group: &Series<'_>) -> Element {
    let entry = group.entry;
    let label = count(group.members.len(), "post");
    rsx! {
        article { class: "series-card group",
            a { class: "series-overview", href: "{entry.record.path}", "aria-label": "Browse {entry.record.title}",
                "data-source": entry.record.source.as_deref(),
                div { class: "series-meta",
                    span {
                        svg { "viewBox": "0 0 20 20", width: "17", height: "17",
                            "fill": "none", "stroke": "currentColor", "stroke-width": "1.5",
                            "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true",
                            path { d: "m10 2 8 4-8 4-8-4zM2 10l8 4 8-4M2 14l8 4 8-4" }
                        }
                        "{label}"
                    }
                    if let Some(latest) = group.latest {
                        time { datetime: latest.datetime(), "Updated " {latest.displayed()} }
                    }
                }
                h2 { "{entry.record.title}" }
                if !entry.record.description.is_empty() { p { "{entry.record.description}" } }
            }
            if let Some(first) = group.members.first() {
                {shortcut("Start here", first)}
                if let Some(latest) = group.latest.filter(|p| p.record.path != first.record.path) {
                    {shortcut("Latest", latest)}
                }
            }
        }
    }
}

fn shortcut(label: &str, post: &Post) -> Element {
    rsx! {
        a { class: "series-shortcut", href: "{post.record.path}",
            "data-source": post.record.source.as_deref(),
            span { "{label}" }
            strong { "{post.record.title}" }
            svg { "viewBox": "0 0 16 16", width: "14", height: "14",
                "fill": "none", "stroke": "currentColor", "stroke-width": "1.5",
                "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true",
                path { d: "M3 8h9M8.5 4l4 4-4 4" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Record;

    fn item(title: &str, year: u16, series: &[&str]) -> Post {
        let date = format!("{year}-01-01T12:00:00+08:00");
        let href = format!("/cs/posts/{title}/");
        Post {
            when: date.parse().unwrap(),
            record: Record {
                path: href,
                source: None,
                title: title.to_owned(),
                description: String::new(),
                date: date.parse().unwrap(),
                tags: vec![],
                series: series.iter().map(|s| s.to_string()).collect(),
                weight: 0,
                collection: series.is_empty(),
                pin: false,
                body: String::new(),
            },
        }
    }

    #[test]
    fn pinned_entries_come_first_and_shared_chapters_only_count_once() {
        let mut pinned = item("Pinned", 2021, &[]);
        pinned.record.pin = true;
        let mut first = item("Introduction", 2024, &["A", "Pinned"]);
        first.record.weight = -1;
        let posts = [
            item("Update", 2025, &["A"]),
            first,
            item("Appendix", 2023, &["A"]),
            item("Empty", 2022, &[]),
            pinned,
            item("A", 2020, &[]),
        ];
        let groups = directory(&posts);
        assert_eq!(groups[0].entry.record.title, "Pinned");
        assert_eq!(groups[1].entry.record.title, "A");
        assert_eq!(groups[1].members[0].record.title, "Introduction");
        assert_eq!(groups[1].latest.unwrap().record.title, "Update");
        assert!(groups[2].members.is_empty());
        let html =
            dioxus_ssr::render_element(page(&posts, &crate::assets::ReaderAssets::fixture()));
        assert!(html.contains("3 posts across 3 series"));
        assert_eq!(html.matches("class=\"series-shortcut\"").count(), 3);
    }
}
