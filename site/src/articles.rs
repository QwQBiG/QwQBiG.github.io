//! Render local article routes, resolving related works against the public catalog only.
use crate::publication::{article_payload, render};
use crate::{content::Record, listing, markdown, reader};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset};
use rayon::prelude::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::Path,
    thread,
};

pub struct Link {
    pub title: String,
    pub href: String,
    pub source: Option<String>,
    pub description: String,
}
pub struct Article {
    pub hidden: bool,
    pub title: String,
    pub description: String,
    pub path: String,
    pub datetime: String,
    pub displayed: String,
    pub tags: Vec<(String, Option<String>)>,
    pub series: Vec<Link>,
    pub entries: Vec<Link>,
    pub current: Option<usize>,
    pub collection: bool,
    pub content: markdown::Rendered,
}

pub struct Post {
    pub record: Record,
    pub when: DateTime<FixedOffset>,
}
impl Post {
    pub fn displayed(&self) -> String {
        self.when.format("%b %-d, %Y").to_string()
    }
    pub fn datetime(&self) -> String {
        self.when.format("%Y-%m-%d").to_string()
    }
    fn link(&self) -> Link {
        Link {
            title: self.record.title.clone(),
            href: self.record.path.clone(),
            source: self.record.source.clone(),
            description: self.record.description.clone(),
        }
    }
    fn article(
        &self,
        catalog: &[Post],
        hidden: bool,
        tag_pages: &BTreeSet<String>,
    ) -> Result<Article> {
        let r = &self.record;
        let names = if r.collection {
            std::slice::from_ref(&r.title)
        } else {
            &r.series
        };
        let series = names
            .iter()
            .map(|name| {
                catalog
                    .iter()
                    .find(|entry| entry.record.collection && &entry.record.title == name)
                    .map(Post::link)
                    .unwrap_or_else(|| Link {
                        title: name.clone(),
                        href: "/series/".into(),
                        source: None,
                        description: String::new(),
                    })
            })
            .collect();
        let members = series_members(catalog, names);
        let current = members.iter().position(|p| p.record.path == r.path);
        let tags = crate::content::display_tags(&r.tags)
            .into_iter()
            .map(|label| {
                let href = crate::content::tag_url(label);
                (label.clone(), tag_pages.contains(&href).then_some(href))
            })
            .collect();
        let title = (!r.collection).then_some(r.title.as_str());
        let content = markdown::render_with_title(&r.body, title)?;
        Ok(Article {
            hidden,
            title: r.title.clone(),
            path: r.path.clone(),
            description: r.description.clone(),
            datetime: self
                .when
                .to_utc()
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            displayed: self.displayed(),
            collection: r.collection,
            series,
            tags,
            current,
            entries: members.into_iter().map(Post::link).collect(),
            content,
        })
    }
}

pub(crate) fn series_members<'a>(catalog: &'a [Post], names: &[String]) -> Vec<&'a Post> {
    let mut members: Vec<_> = catalog
        .iter()
        .filter(|p| !p.record.collection && p.record.series.iter().any(|n| names.contains(n)))
        .collect();
    members.sort_by_key(|p| series_order(p));
    members
}

fn series_order(post: &Post) -> (i32, DateTime<FixedOffset>, &str) {
    (post.record.weight, post.when, &post.record.path)
}

pub fn catalog(records: Vec<Record>) -> Result<Vec<Post>> {
    ensure!(
        !Path::new("dist/cs").is_symlink(),
        "refusing to write through a symlink"
    );
    let mut catalog = Vec::new();
    for record in records {
        ensure!(
            record.path.starts_with("/cs/posts/"),
            "invalid article path"
        );
        let when = record
            .date
            .with_timezone(&FixedOffset::east_opt(28800).unwrap());
        catalog.push(Post { record, when });
    }
    catalog.sort_by(|a, b| {
        b.when
            .cmp(&a.when)
            .then_with(|| a.record.path.cmp(&b.record.path))
    });
    Ok(catalog)
}

/// Publish the catalog and return a home hint only if the first article
/// fits the speculative budget but not the smaller Posts document budget.
pub fn publish(
    catalog: &[Post],
    unlisted: &[Post],
    pkg: &crate::assets::ReaderAssets,
    tag_pages: &BTreeSet<String>,
    runtime: &reader::Runtime<'_>,
) -> Result<Option<String>> {
    // Syntax parsing dominates native rendering. Bound worker count even on
    // many-core builders. Keep document writes and error order deterministic.
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    #[cfg(feature = "diagnostics")]
    let parent = fastrace::Span::enter_with_local_parent("article preparation");
    for (rows, hidden) in [(catalog, false), (unlisted, true)] {
        // Every Next link points forward in series_order, even for multi-series
        // posts. Reverse it so that the successor is available on disk first.
        let mut ordered = rows.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|p| std::cmp::Reverse(series_order(p)));
        // Record only links that passed both public visibility and size checks.
        // A multi-series post can have a different Next than its predecessor expects.
        let mut small_next = BTreeMap::<String, String>::new();
        // Limit retained HTML for large libraries. Indexed parallel iteration
        // collects in publication order, irrespective of completion order.
        for batch in ordered.chunks(32) {
            let prepared: Vec<_> = pool.install(|| {
                batch
                    .par_iter()
                    .map(|item| {
                        #[cfg(feature = "diagnostics")]
                        let _guard = parent.set_local_parent();
                        item.article(catalog, hidden, tag_pages)
                            .with_context(|| item.record.path.clone())
                    })
                    .collect()
            });
            for post in prepared {
                let post = post?;
                let next = post
                    .current
                    .and_then(|i| post.entries.get(i + 1))
                    .filter(|_| !post.collection && !post.hidden);
                let payload = if let Some(entry) = next
                    && let Some(fragment) = read_successor(&entry.href)?
                {
                    small_next.insert(post.path.clone(), entry.href.clone());
                    Some(reader::Successor {
                        path: &entry.href,
                        json: fragment.json,
                        following: small_next.get(&entry.href).map(String::as_str),
                    })
                } else {
                    None
                };
                // Both documents share the verified link. Only direct visits
                // carry the runtime and a bundled successor body.
                let following = payload.as_ref().and_then(|next| next.following);
                render(&post.path, reader::page(&post, pkg, runtime, payload))?;
                write_fragment(&post, pkg, following)?;
            }
        }
    }
    // A navigation can cancel an unfinished home hint. Carry a small first
    // card in the index itself, even if the newest work on Home is a poem.
    let mut included = None;
    let mut hint = None;
    if let Some(first) = listing::listed(catalog).next()
        && let Some(fragment) = read_successor(&first.record.path)?
    {
        if fragment.fits_index() {
            included = Some((first.record.path.as_str(), fragment.json));
        } else {
            hint = Some(first.record.path.clone());
        }
    }
    render("/cs/", listing::page(catalog, pkg, included))?;
    Ok(hint)
}

fn write_fragment(
    post: &Article,
    pkg: &crate::assets::ReaderAssets,
    following: Option<&str>,
) -> Result<()> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("reader fragment");
    let fragment = dioxus_ssr::render_element(reader::fragment(post, pkg, following));
    fs::write(article_payload(&post.path)?, serde_json::to_vec(&fragment)?)?;
    Ok(())
}

// Bound both the parsed size and estimated transfer cost. Larger articles
// still use the reader's ordinary, connection-aware speculative request.
const MAX_JSON: u64 = 224 * 1024;
const MAX_GZIP: u64 = 18 * 1024;

struct Fragment {
    json: String,
    gzip_bytes: usize,
}

impl Fragment {
    fn fits_index(&self) -> bool {
        self.json.len() <= 64 * 1024 && self.gzip_bytes <= 10 * 1024
    }
}

fn read_successor(path: &str) -> Result<Option<Fragment>> {
    let file = article_payload(path)?;
    if file.metadata()?.len() > MAX_JSON {
        return Ok(None);
    }
    inline_json(&fs::read_to_string(file)?)
}

fn inline_json(json: &str) -> Result<Option<Fragment>> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("successor encoding");
    // A JSON string can contain a literal HTML script terminator.
    let safe = json.replace('<', r"\u003c");
    if safe.len() as u64 > MAX_JSON {
        return Ok(None);
    }
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(safe.as_bytes())?;
    let gzip_bytes = gzip.finish()?.len();
    Ok((gzip_bytes as u64 <= MAX_GZIP).then_some(Fragment {
        json: safe,
        gzip_bytes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_payload_is_inert_bounded_and_lossless() -> Result<()> {
        let source = "</sCRipt><img src=x> & 诗歌";
        let packed = inline_json(&serde_json::to_string(source)?)?.unwrap();
        assert!(packed.fits_index());
        assert!(!packed.json.contains('<'));
        assert_eq!(serde_json::from_str::<String>(&packed.json)?, source);
        assert!(inline_json(&"x".repeat(MAX_JSON as usize + 1))?.is_none());
        let varied = (0..20000).map(|n| format!("{n:05},")).collect::<String>();
        assert!(inline_json(&varied)?.is_none());
        Ok(())
    }

    #[test]
    fn the_index_has_separate_parse_and_transfer_limits() {
        let mut fragment = Fragment {
            json: "x".repeat(64 * 1024),
            gzip_bytes: 10 * 1024,
        };
        assert!(fragment.fits_index());
        fragment.gzip_bytes += 1;
        assert!(!fragment.fits_index());
        fragment.gzip_bytes = 1;
        fragment.json.push('x');
        assert!(!fragment.fits_index());
    }

    #[test]
    fn articles_have_real_neighbors_in_the_local_catalog() -> Result<()> {
        let rows = crate::content::scan(Path::new(crate::content::DEFAULT))?;
        let catalog = catalog(rows.public.articles)?;
        let sample = catalog
            .iter()
            .find(|p| p.record.path == "/cs/posts/cppseries/cppbasics/")
            .unwrap();
        let page = sample.article(&catalog, false, &BTreeSet::new())?;
        assert_eq!(page.entries[page.current.unwrap()].href, sample.record.path);
        assert!(page.entries.len() > 1);
        for entry in &page.entries {
            assert!(
                catalog
                    .iter()
                    .any(|p| p.record.path == entry.href && p.record.title == entry.title)
            );
        }
        assert_eq!(page.series[0].href, "/cs/posts/cppseries/");
        Ok(())
    }
}
