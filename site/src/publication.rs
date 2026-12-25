//! Public discovery files for a complete static build.
mod document;
mod missing;
pub(crate) use document::{article_payload, render, standalone};

use crate::{
    articles::Post,
    content::{Poem, SEGMENT},
};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset};
use percent_encoding::{percent_decode_str, utf8_percent_encode};
use pulldown_cmark_escape::escape_html_body_text;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::Path,
};
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

const ORIGIN: &str = "https://iqwqi.win";
const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
const SITEMAP: &str = "http://www.sitemaps.org/schemas/sitemap/0.9";

/// Call only after rendering all documents into a fresh output directory.
/// Hidden posts remain available by direct link and stay out of the indexes.
pub(crate) fn publish(
    posts: &[Post],
    poems: &[Poem],
    hidden: &BTreeSet<String>,
    reading_pkg: &str,
) -> Result<()> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("publish");
    let routes = posts
        .iter()
        .map(|p| p.record.path.as_str())
        .chain(poems.iter().map(|p| p.path.as_str()));
    let pages = public_pages(Path::new("dist"), hidden, routes)?;
    fs::write("dist/rss.xml", feed(posts, poems)?)?;
    fs::write("dist/sitemap-0.xml", sitemap(&pages)?)?;
    fs::write(
        "dist/sitemap-index.xml",
        format!(
            r#"{XML}<sitemapindex xmlns="{SITEMAP}"><sitemap><loc>{ORIGIN}/sitemap-0.xml</loc></sitemap></sitemapindex>"#
        ),
    )?;
    fs::write(
        "dist/robots.txt",
        format!("User-agent: *\nAllow: /\n\nSitemap: {ORIGIN}/sitemap-index.xml\n"),
    )?;
    fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../static/ZhenXun.png"),
        "dist/ZhenXun.png",
    )?;
    fs::write("dist/404.html", missing::page(reading_pkg, &pages))?;
    // Bookmarks are redirects, never reader pages or sitemap entries.
    document::sales_bookmarks(reading_pkg)
}

// macOS can return a decomposed spelling for a directory created in NFC.
// Normalize only the lookup key. Feed and sitemap must use the original URL.
fn page_key(path: &str) -> Result<String> {
    Ok(percent_decode_str(path).decode_utf8()?.nfc().collect())
}

fn public_pages<'a>(
    root: &Path,
    hidden: &BTreeSet<String>,
    published: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeSet<String>> {
    let mut documents = BTreeMap::new();
    for entry in WalkDir::new(root) {
        let entry = entry?;
        if !entry.file_type().is_file() || entry.file_name() != "index.html" {
            continue;
        }
        let directory = entry
            .path()
            .strip_prefix(root)?
            .parent()
            .context("missing page directory")?;
        let mut route = String::from("/");
        for segment in directory {
            let label = segment.to_str().context("invalid UTF-8 page path")?;
            write!(route, "{}/", utf8_percent_encode(label, SEGMENT))?;
        }
        ensure!(entry.metadata()?.len() > 0, "empty document at {route}");
        let previous = documents.insert(page_key(&route)?, route);
        ensure!(
            previous.is_none(),
            "duplicate Unicode page at {}",
            entry.path().display()
        );
    }
    // Consume each declared route exactly once. A missing page, or a hidden
    // URL accidentally passed to the public feed, must fail the build.
    for path in hidden {
        ensure!(
            documents.remove(&page_key(path)?).is_some(),
            "missing hidden page at {path}"
        );
    }
    let mut pages = BTreeSet::new();
    for path in published {
        ensure!(
            documents.remove(&page_key(path)?).is_some(),
            "missing or duplicate public page at {path}"
        );
        pages.insert(path.to_owned());
    }
    // The remaining documents include standalone pages and archive indexes.
    pages.extend(documents.into_values());
    Ok(pages)
}

fn sitemap(pages: &BTreeSet<String>) -> Result<String> {
    let mut xml = format!(r#"{XML}<urlset xmlns="{SITEMAP}">"#);
    for path in pages {
        // Tag canonical URLs use literal plus signs just like the reader.
        let tag;
        let route = if path.starts_with("/tags/") {
            tag = path.replace("%2B", "+");
            &tag
        } else {
            path
        };
        write!(xml, "<url><loc>{ORIGIN}{route}</loc></url>")?;
    }
    xml.push_str("</urlset>");
    Ok(xml)
}

struct Entry<'a> {
    date: DateTime<FixedOffset>,
    path: &'a str,
    title: &'a str,
    description: &'a str,
}

fn feed(posts: &[Post], poems: &[Poem]) -> Result<String> {
    let articles = posts
        .iter()
        .filter(|p| !p.record.collection)
        .map(|p| Entry {
            date: p.when,
            path: &p.record.path,
            title: &p.record.title,
            description: &p.record.description,
        });
    let verses = poems.iter().map(|p| Entry {
        date: p.date,
        path: &p.path,
        title: &p.title,
        description: &p.description,
    });
    let mut entries: Vec<_> = articles.chain(verses).collect();
    entries.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then_with(|| percent_decode_str(a.path).cmp(percent_decode_str(b.path)))
    });
    let mut xml = format!(
        "{XML}<rss version=\"2.0\"><channel><title>QwQBiG&apos;s World</title>\
         <description>Computer science notes, poems, and essays.</description>\
         <link>{ORIGIN}/</link><language>zh-cn</language>"
    );
    for entry in entries.iter().take(20) {
        xml.push_str("<item><title>");
        xml_text(&mut xml, entry.title)?;
        let url = format!("{ORIGIN}{}", entry.path);
        write!(
            xml,
            r#"</title><link>{url}</link><guid isPermaLink="true">{url}</guid>"#
        )?;
        if !entry.description.is_empty() {
            xml.push_str("<description>");
            xml_text(&mut xml, entry.description)?;
            xml.push_str("</description>");
        }
        let date = entry.date.to_utc().format("%a, %d %b %Y %T GMT");
        write!(xml, "<pubDate>{date}</pubDate></item>")?;
    }
    xml.push_str("</channel></rss>");
    Ok(xml)
}

fn xml_text(xml: &mut String, text: &str) -> Result<()> {
    ensure!(
        text.chars()
            .all(|c| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)),
        "invalid XML character in RSS metadata"
    );
    Ok(escape_html_body_text(xml, text)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_preserves_guids_and_sorts_across_time_zones_before_limiting() -> Result<()> {
        let mut poems = Vec::new();
        for day in 1..=21 {
            poems.push(Poem {
                title: format!("Poem <{day}>"),
                description: "A & B".into(),
                date: format!("2026-12-{day:02}T01:02:03+08:00").parse()?,
                path: format!("/poetry/posts/{day}/"),
                pin: day == 1,
                ..Poem::default()
            });
        }
        let xml = feed(&[], &poems)?;
        assert_eq!(xml.matches("<item>").count(), 20);
        assert!(xml.contains("<item><title>Poem &lt;21&gt;</title>"));
        assert!(xml.contains("<description>A &amp; B</description>"));
        assert!(
            xml.contains(r#"<guid isPermaLink="true">https://iqwqi.win/poetry/posts/21/</guid>"#)
        );
        assert!(xml.contains("<pubDate>Sun, 20 Dec 2026 17:02:03 GMT</pubDate>"));
        assert!(!xml.contains("/poetry/posts/1/"));
        poems[20].description.push('\0');
        assert!(feed(&[], &poems).is_err());
        Ok(())
    }

    #[test]
    fn sitemap_only_lists_visible_directory_indexes() -> Result<()> {
        let root = std::env::current_exe()?.with_extension("sitemap-test");
        for folder in [
            "",
            "tags/c++",
            "tags/github pages",
            "poetry/词",
            "cs/cafe\u{301}",
            "cs/hidden",
        ] {
            let dir = root.join(folder);
            fs::create_dir_all(&dir)?;
            fs::write(dir.join("index.html"), "<html></html>")?;
        }
        fs::write(root.join("404.html"), "")?;
        let hidden = BTreeSet::from(["/cs/hidden/".into()]);
        assert!(public_pages(&root, &hidden, ["/cs/hidden/"]).is_err());
        assert!(public_pages(&root, &hidden, ["/cs/missing/"]).is_err());
        let pages = public_pages(&root, &hidden, ["/cs/caf%C3%A9/"])?;
        fs::remove_dir_all(root)?;
        let xml = sitemap(&pages)?;
        assert_eq!(pages.len(), 5);
        assert!(xml.contains("/cs/caf%C3%A9/"));
        assert!(xml.contains("<loc>https://iqwqi.win/</loc>"));
        assert!(xml.contains("/tags/c++/"));
        assert!(xml.contains("/tags/github%20pages/"));
        assert!(xml.contains("/poetry/%E8%AF%8D/"));
        assert!(!xml.contains("hidden"));
        Ok(())
    }
}
