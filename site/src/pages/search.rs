//! Static search document and the public fields used by its on-demand index.
use crate::{
    articles::Post,
    content::{Poem, display_tags},
    poetry,
    projects::Project,
    publication, reader,
};
use anyhow::{Context, Result, ensure};
use dioxus::prelude::*;
use percent_encoding::percent_decode_str;
use serde::Serialize;
use std::{borrow::Cow, collections::BTreeSet, fs, path::Path};

const ART: &str = include_str!("../../search.svg");

#[derive(Serialize)]
struct Entry<'a> {
    title: &'a str,
    #[serde(skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    excerpt: Option<String>,
    slug: Cow<'a, str>,
    collection: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    date: String,
    tags: Vec<&'a String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    series: Vec<&'a str>,
}

// The public endpoint uses Unicode slugs even though links are percent-encoded.
fn slug<'a>(path: &'a str, prefix: &str) -> Result<Cow<'a, str>> {
    let raw = path
        .strip_prefix(prefix)
        .and_then(|p| p.strip_suffix('/'))
        .context("invalid search path")?;
    let decoded = percent_decode_str(raw).decode_utf8()?;
    ensure!(
        decoded.split('/').all(|part| !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))),
        "invalid search slug in {path}"
    );
    Ok(decoded)
}

// A verse replaces a missing or repeated introduction. Retain both fields
// only when a match in the verse would otherwise be hidden from the reader.
fn preview(poem: &Poem) -> (String, Option<String>) {
    let intro = poem.description.trim();
    if let Some(verse) = poem.verse() {
        if intro.is_empty() || intro == poem.title.trim() {
            return (verse, None);
        }
        if intro != verse {
            return (poem.description.clone(), Some(verse));
        }
    }
    (poem.description.clone(), None)
}

fn encode(catalog: &[Post], poems: &[Poem]) -> Result<Vec<u8>> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("search index");
    // The catalog is already chronological. Only a published series page
    // can supply a name, even if a post also references a private series.
    let mut headers: Vec<_> = catalog.iter().filter(|p| p.record.collection).collect();
    headers.sort_by_key(|p| !p.record.pin);
    let mut seen = BTreeSet::new();
    headers.retain(|p| seen.insert(p.record.title.as_str()));

    let mut items = Vec::with_capacity(catalog.len() + poems.len());
    for post in catalog.iter().filter(|p| !p.record.collection) {
        let record = &post.record;
        let series = headers
            .iter()
            .filter(|p| record.series.contains(&p.record.title))
            .map(|p| p.record.title.as_str())
            .collect();
        items.push((
            post.when,
            Entry {
                title: &record.title,
                description: record.description.clone(),
                excerpt: None,
                slug: slug(&record.path, "/cs/")?,
                collection: "cs",
                date: post.datetime(),
                tags: display_tags(&record.tags),
                series,
            },
        ));
    }
    for poem in poems {
        let when = poetry::when(poem);
        let (description, excerpt) = preview(poem);
        items.push((
            when,
            Entry {
                title: &poem.title,
                description,
                excerpt,
                slug: slug(&poem.path, "/poetry/")?,
                collection: "poetry",
                date: when.format("%Y-%m-%d").to_string(),
                tags: display_tags(&poem.tags),
                series: Vec::new(),
            },
        ));
    }
    // Ranking keeps this order for ties. Pins only affect collection pages.
    items.sort_by(|(a, left), (b, right)| {
        b.cmp(a)
            .then_with(|| left.collection.cmp(right.collection))
            .then_with(|| left.slug.encode_utf16().cmp(right.slug.encode_utf16()))
    });
    let rows: Vec<_> = items.into_iter().map(|(_, item)| item).collect();
    Ok(serde_json::to_vec(&rows)?)
}

// Keep /posts.json limited to dated works. The small project index travels
// with the search field, even when the reader swaps in this page directly.
fn project_index(projects: &[Project]) -> Result<String> {
    let rows: Vec<_> = projects
        .iter()
        .map(|project| Entry {
            title: &project.title,
            description: project.summary.clone(),
            excerpt: None,
            slug: Cow::Borrowed(&project.slug),
            collection: "projects",
            date: String::new(),
            tags: std::iter::once(&project.category)
                .chain(&project.stack)
                .collect(),
            series: Vec::new(),
        })
        .collect();
    Ok(serde_json::to_string(&rows)?)
}

fn page(pkg: &crate::assets::ReaderAssets, projects: &str) -> Element {
    let description = "Search posts, poems, and projects by title, series, tag, or excerpt.";
    rsx! {
        {reader::head("Search", description, "/search/", pkg, false)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("search")}
            main { class: "flex-1 pt-24 pb-12", "data-reader": "", tabindex: "-1",
                div { class: "max-w-4xl mx-auto px-4 sm:px-6 lg:px-8",
                    header { class: "browse-header",
                        h1 { "Search" }
                        div { class: "controls",
                            div { class: "search-input-wrapper",
                                svg { class: "search-input-icon w-5 h-5", "fill": "none",
                                    "stroke": "currentColor", "viewBox": "0 0 24 24", "aria-hidden": "true",
                                    path { "stroke-linecap": "round", "stroke-linejoin": "round", "stroke-width": "2",
                                        d: "M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" }
                                }
                                input { r#type: "search", "spellcheck": "false", "autocapitalize": "off",
                                    id: "search-input", class: "search-input", placeholder: "Search the site",
                                    "data-projects": projects,
                                    "aria-label": "Search posts, poems, and projects", "aria-controls": "search-results",
                                    autocomplete: "off" }
                            }
                        }
                        svg { class: "illustration", "viewBox": "0 0 244 144", "fill": "none",
                            "aria-hidden": "true", "focusable": "false", dangerous_inner_html: ART }
                    }
                    div { id: "search-results", class: "search-results",
                        div { class: "search-initial text-center text-text-muted py-12", "Type to search." }
                        p { class: "search-fallback text-center text-text-muted",
                            a { class: "underline", href: "/search/", "Reload search" }
                            " or browse " a { class: "underline", href: "/cs/", "posts" }
                            ", " a { class: "underline", href: "/poetry/", "poems" }
                            ", or " a { class: "underline", href: "/projects/", "projects" }
                            "."
                        }
                    }
                }
            }
            {reader::footer()}
        }
    }
}

pub(crate) fn publish(
    catalog: &[Post],
    poems: &[Poem],
    projects: &[Project],
    pkg: &crate::assets::ReaderAssets,
) -> Result<()> {
    let index = Path::new("dist/posts.json");
    ensure!(!index.is_symlink(), "unexpected search index symlink");
    fs::write(index, encode(catalog, poems)?)?;
    publication::render("/search/", page(pkg, &project_index(projects)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Record;

    #[test]
    fn equal_slugs_share_neither_private_series_nor_bodies() -> Result<()> {
        let article = |name: &str, collection: bool, pin: bool| Record {
            path: format!("/cs/posts/{name}/"),
            source: None,
            title: name.into(),
            description: String::new(),
            date: "2026-01-01T19:00:00Z".parse().unwrap(),
            tags: vec!["Rust".into(), "rust".into()],
            series: vec!["Notes".into(), "Hidden".into(), "Course".into()],
            weight: 0,
            collection,
            pin,
            body: "Private body".into(),
        };
        let posts = crate::articles::catalog(vec![
            article("shared", false, false),
            article("Notes", true, false),
            article("Course", true, true),
        ])?;
        let poem = Poem {
            path: "/poetry/posts/shared/".into(),
            title: "Verse".into(),
            date: posts[0].when,
            description: "Verse".into(),
            excerpt: Some("Two\n  lines".into()),
            ..Poem::default()
        };
        let bytes = encode(&posts, &[poem])?;
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&bytes)?;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["series"], serde_json::json!(["Course", "Notes"]));
        assert_eq!(rows[0]["tags"], serde_json::json!(["Rust"]));
        assert_eq!(rows[0]["date"], "2026-01-02");
        assert!(rows[0].get("live").is_none());
        assert!(rows[1].get("series").is_none());
        assert_eq!(rows[1]["description"], "Two lines");
        assert!(rows[1].get("live").is_none());
        assert!(!std::str::from_utf8(&bytes)?.contains("Private body"));
        Ok(())
    }

    #[test]
    fn public_slugs_and_distinct_excerpts_stay_searchable() -> Result<()> {
        assert_eq!(slug("/poetry/posts/%E8%AF%8D/", "/poetry/")?, "posts/词");
        assert!(slug("/cs/posts/%2E%2E/", "/cs/").is_err());
        let mut poem = Poem {
            description: "Intro".into(),
            excerpt: Some("  Verse  ".into()),
            ..Poem::default()
        };
        assert_eq!(preview(&poem), ("Intro".into(), Some("Verse".into())));
        poem.description = "Verse".into();
        assert_eq!(preview(&poem), ("Verse".into(), None));
        Ok(())
    }

    #[test]
    fn opening_search_needs_no_article_content() {
        let html = dioxus_ssr::render_element(page(&crate::assets::ReaderAssets::fixture(), "[]"));
        for required in [
            "Search posts, poems, and projects",
            "data-projects=\"[]\"",
            "id=\"search-input\"",
            "id=\"search-results\"",
            "href=\"/cs/\"",
            "href=\"/poetry/\"",
            "href=\"/projects/\"",
            "https://iqwqi.win/search/",
        ] {
            assert!(html.contains(required));
        }
    }
}
