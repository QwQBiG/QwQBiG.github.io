//! Only front matter crosses the content boundary. Article bodies never enter the WASM.
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset, SecondsFormat};
use icu_collator::Collator;
use icu_locale::locale;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

#[derive(Deserialize)]
struct Metadata {
    title: String,
    date: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    hidden: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Post {
    pub title: String,
    pub summary: String,
    pub href: String,
    pub datetime: String,
    pub displayed: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tag {
    pub label: String,
    pub count: usize,
    pub href: String,
}

// This is the public snapshot boundary. Never serialize raw article metadata.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HomeData {
    pub posts: usize,
    pub series: usize,
    pub poems: usize,
    pub tags: usize,
    pub popular: Vec<Tag>,
    pub latest: Option<Post>,
}

const SNAPSHOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/home.yaml");

pub fn snapshot() -> Result<HomeData> {
    let yaml = fs::read_to_string(SNAPSHOT).context("cannot read site/home.yaml")?;
    serde_saphyr::from_str(&yaml).context("invalid site/home.yaml")
}

pub fn update_snapshot(dir: &Path) -> Result<()> {
    let published = load(dir)?;
    fs::write(SNAPSHOT, serde_saphyr::to_string(&published)?)
        .context("cannot update site/home.yaml")
}

const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

fn slug(path: &Path) -> String {
    path.with_extension("")
        .iter()
        .map(|part| {
            let part = part.to_string_lossy().to_lowercase().replace(' ', "-");
            let cleaned: String = part
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
                .collect();
            utf8_percent_encode(&cleaned, SEGMENT).to_string()
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn read(path: &Path) -> Result<Metadata> {
    let source = fs::read_to_string(path)?.replace("\r\n", "\n");
    let yaml = source
        .trim_start_matches('\u{feff}')
        .strip_prefix("---\n")
        .and_then(|v| v.split_once("\n---").map(|(front, _)| front))
        .context("missing front matter")?;
    Ok(serde_saphyr::from_str(yaml)?)
}

pub fn load(dir: &Path) -> Result<HomeData> {
    let mut all = BTreeSet::new();
    let mut technical = BTreeMap::<String, (String, usize)>::new();
    let mut recent: Option<(DateTime<FixedOffset>, String, Metadata)> = None;
    let (mut posts, mut series, mut poems) = (0, 0, 0);
    for section in ["cs", "poetry"] {
        for entry in WalkDir::new(dir.join(section)).sort_by_file_name() {
            let entry = entry?;
            let path = entry.path();
            if !entry.file_type().is_file() || path.extension().is_none_or(|v| v != "md") {
                continue;
            }
            let meta = read(path).with_context(|| path.display().to_string())?;
            if meta.draft || meta.hidden {
                continue;
            }
            let index = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if section == "cs"
                && (matches!(index.as_str(), "index" | "_index")
                    || meta.categories.iter().any(|s| s == "合集"))
            {
                series += 1;
                continue;
            }
            if section == "cs" {
                posts += 1;
            } else {
                poems += 1;
            }
            let mut seen = BTreeSet::new();
            for raw in &meta.tags {
                let label = raw.trim().nfc().collect::<String>();
                let key = label.to_lowercase();
                if key.is_empty() {
                    continue;
                }
                all.insert(key.clone());
                if section == "cs" {
                    let inc = seen.insert(key.clone());
                    let pair = technical.entry(key).or_insert_with(|| (label.clone(), 0));
                    if label < pair.0 {
                        pair.0 = label;
                    }
                    if inc {
                        pair.1 += 1;
                    }
                }
            }
            let when = DateTime::parse_from_rfc3339(&meta.date)
                .with_context(|| path.display().to_string())?;
            let link = slug(path.strip_prefix(dir)?);
            if recent
                .as_ref()
                .is_none_or(|(d, url, _)| when > *d || (when == *d && link < *url))
            {
                recent = Some((when, link, meta));
            }
        }
    }
    let mut popular: Vec<_> = technical
        .into_iter()
        .map(|(key, (label, count))| Tag {
            href: format!(
                "https://iqwqi.win/tags/{}/",
                utf8_percent_encode(&key, SEGMENT)
            ),
            label,
            count,
        })
        .collect();
    let collation = Collator::try_new(locale!("zh-CN").into(), Default::default())
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    popular.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| collation.compare(&a.label, &b.label))
    });
    popular.truncate(8);
    ensure!(
        posts + poems > 0,
        "no public content found in {}",
        dir.display()
    );
    let latest = recent.map(|(date, url, m)| Post {
        title: m.title,
        summary: m
            .description
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "No summary available.".into()),
        href: format!("https://iqwqi.win/{url}/"),
        datetime: date.to_utc().to_rfc3339_opts(SecondsFormat::Millis, true),
        displayed: date
            .with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap())
            .format("%b %-d, %Y")
            .to_string(),
    });
    Ok(HomeData {
        posts,
        poems,
        series,
        tags: all.len(),
        popular,
        latest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_published_works_contribute_to_the_homepage() -> Result<()> {
        let root = std::env::temp_dir().join(format!("myweb-home-test-{}", std::process::id()));
        fs::create_dir(&root)?;
        fs::create_dir_all(root.join("cs/posts"))?;
        fs::create_dir(root.join("poetry"))?;
        for (file, day, extra) in [
            ("cs/posts/Rust Basics.md", 2, "tags: [Rust, rust, 'C++']"),
            ("cs/posts/index.md", 3, "categories: [合集]"),
            ("cs/hidden.md", 4, "hidden: true\ntags: [Unlisted]"),
            ("cs/private.md", 5, "draft: true\ntags: [Unpublished]"),
            ("poetry/song.md", 1, "tags: [诗歌]"),
        ] {
            fs::write(
                root.join(file),
                format!(
                    "---\ntitle: Test\ndate: 2026-04-0{day}T05:00:00+08:00\n{extra}\n---\nBodyOnly"
                ),
            )?;
        }
        let result = load(&root);
        fs::remove_dir_all(&root)?;
        let yaml = serde_saphyr::to_string(&result?)?;
        for private in ["Unlisted", "Unpublished", "BodyOnly", "myweb-home-test-"] {
            assert!(!yaml.contains(private));
        }
        let data: HomeData = serde_saphyr::from_str(&yaml)?;
        assert_eq!(
            (data.posts, data.poems, data.series, data.tags),
            (1, 1, 1, 3)
        );
        assert_eq!(data.popular.len(), 2);
        assert!(
            data.popular
                .iter()
                .all(|t| t.count == 1 && t.label != "诗歌")
        );
        assert!(data.popular.iter().any(|t| t.href.ends_with("/c%2B%2B/")));
        assert_eq!(
            data.latest.unwrap().href,
            "https://iqwqi.win/cs/posts/rust-basics/"
        );
        Ok(())
    }
}
