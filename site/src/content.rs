//! Public metadata is shared between the homepage and reader. The snapshot excludes article bodies.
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
    excerpt: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    genre: String,
    #[serde(default)]
    mood: Vec<String>,
    #[serde(default)]
    pin: bool,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    series: Vec<String>,
    #[serde(default)]
    weight: i32,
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
    let (published, catalog, poems) = scan(dir, false)?;
    let metadata = serde_saphyr::to_string(&catalog)?;
    let verses = serde_saphyr::to_string(&poems)?;
    let homepage = serde_saphyr::to_string(&published)?;
    fs::write(POEMS, verses).context("cannot update site/poems.yaml")?;
    fs::write(CATALOG, metadata).context("cannot update site/reading.yaml")?;
    fs::write(SNAPSHOT, homepage).context("cannot update site/home.yaml")
}

pub(crate) const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

// The directory chooses the smallest label across all spellings. Cards keep
// the first spelling the author used for each logical tag.
pub fn display_tags(tags: &[String]) -> Vec<&String> {
    let mut seen = BTreeSet::new();
    tags.iter()
        .filter(|tag| seen.insert(tag.to_lowercase()))
        .collect()
}

pub fn tag_url(label: &str) -> String {
    format!(
        "/tags/{}/",
        utf8_percent_encode(&label.to_lowercase(), SEGMENT)
    )
}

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

fn read(source: &str) -> Result<(Metadata, &str)> {
    let (yaml, body) = source
        .trim_start_matches('\u{feff}')
        .strip_prefix("---\n")
        .and_then(|v| v.split_once("\n---"))
        .context("missing front matter")?;
    Ok((serde_saphyr::from_str(yaml)?, body.trim_start_matches('\n')))
}

const CATALOG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/reading.yaml");

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub path: String,
    pub title: String,
    pub description: String,
    pub date: String,
    pub tags: Vec<String>,
    pub series: Vec<String>,
    pub weight: i32,
    pub collection: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pin: bool,
    #[serde(skip)]
    pub body: Option<String>,
}

const POEMS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/poems.yaml");

/// Only reviewed metadata belongs in the public snapshot.
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Poem {
    pub path: String,
    pub title: String,
    pub date: DateTime<FixedOffset>,
    pub genre: String,
    pub tags: Vec<String>,
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mood: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
    #[serde(skip)]
    pub body: Option<String>,
}

impl Poem {
    pub fn verse(&self) -> Option<String> {
        self.excerpt
            .as_deref()
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|s| !s.is_empty())
    }
}

pub fn poems() -> Result<Vec<Poem>> {
    let mut poems: Vec<Poem> =
        serde_saphyr::from_str(&fs::read_to_string(POEMS)?).context("invalid site/poems.yaml")?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("poems");
    for poem in &mut poems {
        let key = poem
            .path
            .strip_prefix("/poetry/posts/")
            .context("unexpected poem URL")?;
        let sample = crate::articles::directory(&root, key)?.with_extension("md");
        ensure!(!sample.is_symlink(), "unexpected poem symlink");
        if sample.is_file() {
            poem.body = Some(fs::read_to_string(sample)?);
        }
    }
    Ok(poems)
}

pub fn examples() -> Result<Vec<Record>> {
    let mut records: Vec<Record> = serde_saphyr::from_str(&fs::read_to_string(CATALOG)?)?;
    for record in &mut records {
        if let Some(key) = record
            .path
            .strip_prefix("/cs/posts/")
            .and_then(|p| p.strip_suffix('/'))
            && key.split('/').all(|s| {
                !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            })
        {
            let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("samples")
                .join(format!("{key}.md"));
            if sample.is_file() {
                record.body = Some(fs::read_to_string(sample)?);
            }
        }
    }
    Ok(records)
}

pub fn scan(dir: &Path, include_bodies: bool) -> Result<(HomeData, Vec<Record>, Vec<Poem>)> {
    let mut poetry = Vec::new();
    let mut catalog = Vec::new();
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
            let source = fs::read_to_string(path)?.replace("\r\n", "\n");
            let (meta, body) = read(&source).with_context(|| path.display().to_string())?;
            if meta.draft || meta.hidden {
                continue;
            }
            let index = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let when = DateTime::parse_from_rfc3339(&meta.date)
                .with_context(|| path.display().to_string())?;
            let mut labels = BTreeSet::new();
            let tags = meta
                .tags
                .iter()
                .map(|s| s.trim().nfc().collect::<String>())
                .filter(|s| !s.is_empty() && labels.insert(s.clone()))
                .collect();
            let mut link = slug(path.strip_prefix(dir)?);
            if section == "cs" {
                if matches!(index.as_str(), "index" | "_index") {
                    link.truncate(link.len() - index.len() - 1);
                }
                let collection = matches!(index.as_str(), "index" | "_index")
                    || meta.categories.iter().any(|s| s == "合集");
                catalog.push(Record {
                    path: format!("/{link}/"),
                    title: meta.title.clone(),
                    description: meta.description.clone().unwrap_or_default(),
                    date: meta.date.clone(),
                    tags,
                    series: meta.series.clone(),
                    collection,
                    pin: collection && meta.pin,
                    weight: meta.weight,
                    body: include_bodies.then(|| body.to_owned()),
                });
                if collection {
                    series += 1;
                    continue;
                }
                posts += 1;
            } else {
                poetry.push(Poem {
                    path: format!("/{link}/"),
                    title: meta.title.clone(),
                    date: when,
                    genre: if meta.genre.trim().is_empty() {
                        "其他".into()
                    } else {
                        meta.genre.trim().to_owned()
                    },
                    tags,
                    description: meta.description.clone().unwrap_or_default(),
                    mood: meta.mood.clone(),
                    pin: meta.pin,
                    excerpt: meta.excerpt.clone(),
                    body: include_bodies.then(|| body.to_owned()),
                });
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
            href: tag_url(&key),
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
    Ok((
        HomeData {
            posts,
            poems,
            series,
            tags: all.len(),
            popular,
            latest,
        },
        catalog,
        poetry,
    ))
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
            (
                "poetry/song.md",
                1,
                "tags: [诗歌]\nexcerpt: '  a    verse '",
            ),
            ("poetry/hidden.md", 5, "hidden: true\nexcerpt: Unlisted"),
            ("poetry/draft.md", 5, "draft: true\nexcerpt: Unpublished"),
        ] {
            fs::write(
                root.join(file),
                format!(
                    "---\ntitle: Test\ndate: 2026-04-0{day}T05:00:00+08:00\n{extra}\n---\nBodyOnly"
                ),
            )?;
        }
        let result = scan(&root, false);
        fs::remove_dir_all(&root)?;
        let (home, catalog, poems) = result?;
        assert_eq!(poems.len(), 1);
        assert_eq!(poems[0].verse().as_deref(), Some("a verse"));
        assert!(!serde_saphyr::to_string(&poems)?.contains("BodyOnly"));
        assert_eq!(catalog.len(), 2);
        assert!(catalog.iter().all(|item| item.body.is_none()));
        let yaml = serde_saphyr::to_string(&home)?;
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
