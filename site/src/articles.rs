//! Keep the complete public index even when a reader feature still needs the live site.
use crate::{
    content::{HomeData, Record},
    listing, markdown, reader,
};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset};
use dioxus::prelude::Element;
use percent_encoding::{percent_decode_str, utf8_percent_encode};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub struct Link {
    pub title: String,
    pub href: String,
    pub description: String,
}
pub struct Article {
    pub title: String,
    pub description: String,
    pub path: String,
    pub datetime: String,
    pub displayed: String,
    pub tags: Vec<Link>,
    pub series: Vec<Link>,
    pub entries: Vec<Link>,
    pub current: Option<usize>,
    pub collection: bool,
    pub content: markdown::Rendered,
}

pub struct Post {
    pub record: Record,
    pub when: DateTime<FixedOffset>,
    pub href: String,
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
            href: self.href.clone(),
            description: self.record.description.clone(),
        }
    }
    fn article(&self, catalog: &[Post], body: &str) -> Result<Article> {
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
                        href: "https://iqwqi.win/series/".into(),
                        description: String::new(),
                    })
            })
            .collect();
        let mut members: Vec<_> = catalog
            .iter()
            .filter(|p| !p.record.collection && p.record.series.iter().any(|n| names.contains(n)))
            .collect();
        members.sort_by_key(|p| (p.record.weight, p.when, &p.record.path));
        let current = members.iter().position(|p| p.record.path == r.path);
        let tags = r
            .tags
            .iter()
            .map(|label| {
                let key = label.to_lowercase();
                let escaped = utf8_percent_encode(&key, crate::content::SEGMENT).to_string();
                Link {
                    title: label.clone(),
                    href: format!("https://iqwqi.win/tags/{escaped}/"),
                    description: String::new(),
                }
            })
            .collect();
        let content =
            markdown::render_with_routes(body, |path| catalog.iter().any(|p| p.href == path))?;
        Ok(Article {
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

// Paths are URL-encoded. Decode only after checking the directory boundary.
pub(crate) fn directory(root: &Path, suffix: &str) -> Result<PathBuf> {
    ensure!(!root.is_symlink(), "unexpected symlink {}", root.display());
    let mut dir = root.to_path_buf();
    if suffix.is_empty() {
        return Ok(dir);
    }
    for part in suffix
        .strip_suffix('/')
        .context("expected directory URL")?
        .split('/')
    {
        let component = percent_decode_str(part).decode_utf8()?;
        ensure!(
            !component.is_empty()
                && component
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')),
            "invalid slug in {suffix}"
        );
        dir.push(component.as_ref());
        ensure!(!dir.is_symlink(), "unexpected symlink in {suffix}");
    }
    Ok(dir)
}

fn destination(path: &str) -> Result<PathBuf> {
    let (root, suffix) = path
        .strip_prefix("/cs/")
        .map(|s| ("dist/cs", s))
        .or_else(|| path.strip_prefix("/poetry/").map(|s| ("dist/poetry", s)))
        .context("unexpected reading path")?;
    let file = directory(Path::new(root), suffix)?.join("index.html");
    ensure!(!file.is_symlink(), "unexpected symlink in {path}");
    Ok(file)
}

pub(crate) fn render(path: &str, page: Element) -> Result<()> {
    let file = destination(path)?;
    fs::create_dir_all(file.parent().unwrap())?;
    let html = dioxus_ssr::render_element(page);
    fs::write(
        file,
        format!(
            r#"<!DOCTYPE html>
<html lang="en" class="reading-fonts" data-theme="light" style="color-scheme:only light">{html}</html>
"#
        ),
    )?;
    Ok(())
}
pub fn publish(records: Vec<Record>, home: &mut HomeData, pkg: &str) -> Result<Vec<Post>> {
    ensure!(
        !Path::new("dist/cs").is_symlink(),
        "refusing to write through a symlink"
    );
    let mut pages = BTreeSet::new();
    let mut catalog = Vec::new();
    for record in records {
        ensure!(record.path.starts_with("/cs/"), "invalid article path");
        let when = DateTime::parse_from_rfc3339(&record.date)?
            .with_timezone(&FixedOffset::east_opt(28800).unwrap());
        let href = if record.body.as_deref().is_some_and(markdown::supported) {
            destination(&record.path)?;
            ensure!(
                pages.insert(record.path.clone()),
                "duplicate route {}",
                record.path
            );
            record.path.clone()
        } else {
            format!("https://iqwqi.win{}", record.path)
        };
        catalog.push(Post { record, when, href });
    }
    catalog.sort_by(|a, b| {
        b.when
            .cmp(&a.when)
            .then_with(|| a.record.path.cmp(&b.record.path))
    });
    if let Some(post) = home.latest.as_mut()
        && let Some(local) = post.href.strip_prefix("https://iqwqi.win")
        && pages.contains(local)
    {
        post.href = local.to_owned();
    }
    let css = format!("{pkg}/reading.css");
    for item in &catalog {
        if let Some(body) = &item.record.body
            && pages.contains(&item.record.path)
        {
            let post = item
                .article(&catalog, body)
                .with_context(|| item.record.path.clone())?;
            render(&post.path, reader::page(&post, pkg, &css))?;
        }
    }
    render("/cs/", listing::page(&catalog, pkg, &css))?;
    finish_routes("dist/pkg/reading.routes", &pages, &["/cs/posts/"])?;
    println!(
        "{} of {} reading routes built locally",
        pages.len(),
        catalog.len()
    );
    Ok(catalog)
}

// Remove only pages emitted by this reader in a previous build.
pub(crate) fn finish_routes(
    manifest: &str,
    pages: &BTreeSet<String>,
    prefixes: &[&str],
) -> Result<()> {
    let previous = match fs::read_to_string(manifest) {
        Ok(previous) => previous,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    for path in previous.lines() {
        if !pages.contains(path) && prefixes.iter().any(|prefix| path.starts_with(prefix)) {
            let file = destination(path)?;
            if file.is_file() {
                fs::remove_file(file)?;
            }
        }
    }
    fs::write(
        manifest,
        pages.iter().cloned().collect::<Vec<_>>().join("\n"),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urls_stay_in_the_reading_tree() {
        for bad in [
            "/timer/",
            "/poetry/posts/%2e%2e/",
            "/poetry/genres/a%2Fb/",
            "/poetry//",
            "/cs/../",
            "/cs/posts/%2Ftmp/",
            "/cs/posts/%2E%2E/",
        ] {
            assert!(destination(bad).is_err());
        }
        assert_eq!(
            destination("/cs/posts/%E6%B5%8B/").unwrap(),
            Path::new("dist/cs/posts/测/index.html")
        );
    }
    #[test]
    fn examples_have_real_neighbors_without_exposing_private_urls() -> Result<()> {
        let rows = crate::content::examples()?;
        let catalog = rows
            .into_iter()
            .map(|record| Post {
                when: DateTime::parse_from_rfc3339(&record.date).unwrap(),
                href: record.path.clone(),
                record,
            })
            .collect::<Vec<_>>();
        let sample = catalog
            .iter()
            .find(|p| p.href == "/cs/posts/cppseries/cppbasics/")
            .unwrap();
        let page = sample.article(&catalog, "[More](/cs/posts/other/#code)")?;
        assert!(
            page.content
                .html
                .contains("https://iqwqi.win/cs/posts/other/#code")
        );
        assert!(
            page.entries[page.current.unwrap() - 1]
                .href
                .ends_with("stlvector/")
        );
        assert_eq!(page.series[0].href, "/cs/posts/cppseries/");
        Ok(())
    }
}
