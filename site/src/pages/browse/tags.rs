//! A tag counts each work once, irrespective of spelling variants or pinning.
use super::count;
use crate::{
    articles::Post,
    content::{Poem, tag_url},
    listing::{Preview, search_header},
    publication, reader,
};
use anyhow::Result;
use dioxus::prelude::*;
use icu_collator::Collator;
use icu_locale::locale;
use percent_encoding::percent_decode_str;
use std::collections::{BTreeMap, BTreeSet};

const ART: &str = include_str!("../../../tags.svg");

struct Group<'a> {
    label: &'a str,
    href: String,
    works: Vec<&'a Preview<'a>>,
}

fn groups<'a>(works: &'a [Preview<'a>]) -> Result<Vec<Group<'a>>> {
    let mut tags = BTreeMap::new();
    for work in works {
        let mut seen = BTreeSet::new();
        for label in work.tags {
            let key = label.to_lowercase();
            if key.is_empty() {
                continue;
            }
            let group = tags.entry(key.clone()).or_insert_with(|| Group {
                label,
                href: tag_url(label),
                works: Vec::new(),
            });
            group.label = group.label.min(label);
            if seen.insert(key) {
                group.works.push(work);
            }
        }
    }
    let collation = Collator::try_new(locale!("zh-CN").into(), Default::default())
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let mut tags: Vec<_> = tags.into_values().collect();
    tags.sort_by(|a, b| {
        b.works
            .len()
            .cmp(&a.works.len())
            .then_with(|| collation.compare(a.label, b.label))
    });
    Ok(tags)
}

fn index(tags: &[Group], pkg: &crate::assets::ReaderAssets) -> Element {
    rsx! {
        {reader::head("Tags", "Find posts and poems by tag.", "/tags/", pkg, false)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("tags")}
            main { class: "flex-1 pt-24 pb-12", "data-reader": "", tabindex: "-1",
                div { class: "tag-index max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    {search_header("tag", "Tags", "Find a tag", tags.len(), ART)}
                    div { id: "tag-list",
                        for group in tags {
                            a { href: "{group.href}", class: if group.works.len() >= 10 { "frequent" },
                                span { "{group.label}" } small { "{group.works.len()}" }
                            }
                        }
                    }
                    p { id: "no-tags", hidden: true, "No matching tags. Try a different spelling." }
                }
            }
            {reader::footer()}
        }
    }
}

fn detail(group: &Group, pkg: &crate::assets::ReaderAssets) -> Element {
    let mut titles = BTreeSet::new();
    let mut repeated = BTreeSet::new();
    let mut poems = 0;
    for work in group.works.iter().filter(|w| w.poem) {
        poems += 1;
        if !titles.insert(work.title) {
            repeated.insert(work.title);
        }
    }
    let posts = group.works.len() - poems;
    let total = match (posts, poems) {
        (0, n) => count(n, "poem"),
        (n, 0) => count(n, "post"),
        (p, n) => format!("{} and {}", count(p, "post"), count(n, "poem")),
    };
    let label = group.label;
    // The original canonical URL uses literal pluses. Links percent-encode them.
    let canonical = group.href.replace("%2B", "+");
    rsx! {
        {reader::head(&format!("#{label}"), &format!("{total} tagged “{label}”."), &canonical, pkg, false)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("tags")}
            main { class: "flex-1 pt-24 pb-12", "data-reader": "", tabindex: "-1",
                div { class: "tag-detail max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    header {
                        a { href: "/tags/", "← All tags" }
                        div { h1 { span { "#" } "{label}" } p { "{total}" } }
                    }
                    div { class: "grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5",
                        for work in &group.works {
                            {work.card(None, work.poem && repeated.contains(work.title))}
                        }
                    }
                    if group.works.len() > 3 {
                        a { class: "mt-6", href: "/tags/", "← All tags" }
                    }
                }
            }
            {reader::footer()}
        }
    }
}

pub(super) fn publish(
    catalog: &[Post],
    poems: &[Poem],
    pkg: &crate::assets::ReaderAssets,
) -> Result<BTreeSet<String>> {
    let mut works: Vec<_> = catalog
        .iter()
        .filter(|p| !p.record.collection)
        .map(Preview::post)
        .chain(poems.iter().map(Preview::poem))
        .collect();
    works.sort_by(|a, b| {
        b.when
            .cmp(&a.when)
            .then_with(|| percent_decode_str(a.path).cmp(percent_decode_str(b.path)))
    });
    let tags = groups(&works)?;
    let mut pages = BTreeSet::from(["/tags/".to_owned()]);
    publication::render("/tags/", index(&tags, pkg))?;
    for group in tags {
        publication::render(&group.href, detail(&group, pkg))?;
        pages.insert(group.href);
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn case_variants_share_a_route_and_repeated_titles_get_verses() -> Result<()> {
        let poem = |path: &str, excerpt: &str, tags: &[&str]| Poem {
            path: path.into(),
            source: None,
            title: "无题".into(),
            date: "2026-02-02T05:00:00Z".parse().unwrap(),
            description: String::new(),
            genre: "诗".into(),
            tags: tags.iter().map(|s| s.to_string()).collect(),
            pin: false,
            mood: vec![],
            excerpt: Some(excerpt.into()),
            body: String::new(),
        };
        let a = poem(
            "/poetry/posts/a/",
            "A verse",
            &["c++", "C++", "GitHub Pages"],
        );
        let b = poem("/poetry/posts/b/", "Another verse", &["C++"]);
        let works = [Preview::poem(&a), Preview::poem(&b)];
        let tags = groups(&works)?;
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].label, "C++");
        assert_eq!(tags[0].href, "/tags/c%2B%2B/");
        assert_eq!(tags[1].href, "/tags/github%20pages/");
        let html =
            dioxus_ssr::render_element(detail(&tags[0], &crate::assets::ReaderAssets::fixture()));
        assert!(html.contains("2 poems"));
        assert_eq!(html.matches("<span>C++</span>").count(), 1);
        assert!(html.contains("<span>c++</span>"));
        assert!(html.contains("无题 — A verse"));
        assert!(html.contains("无题 — Another verse"));
        assert!(html.contains("https://iqwqi.win/tags/c++/"));
        Ok(())
    }
}
