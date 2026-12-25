//! Read Markdown once. Only the public library is passed to discovery pages.
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset, NaiveDate, SecondsFormat};
use icu_collator::Collator;
use icu_locale::locale;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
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

pub struct Post {
    pub title: String,
    pub summary: String,
    pub href: String,
    pub datetime: String,
    pub displayed: String,
}

pub struct Tag {
    pub label: String,
    pub count: usize,
    pub href: String,
}

// Derive every card from the same public catalog as the reading pages.
pub struct HomeData {
    pub posts: usize,
    pub series: usize,
    pub poems: usize,
    pub tags: usize,
    pub popular: Vec<Tag>,
    pub latest: Option<Post>,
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

// Keep the repository spelling and extension. A public slug loses both.
fn source_path(relative: &Path) -> String {
    relative
        .iter()
        .map(|part| {
            let name = part.to_string_lossy().nfc().collect::<String>();
            utf8_percent_encode(&name, SEGMENT).to_string()
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn slug(path: &Path) -> String {
    path.with_extension("")
        .iter()
        .map(|part| {
            let part = part
                .to_string_lossy()
                .nfc()
                .collect::<String>()
                .to_lowercase()
                .replace(' ', "-");
            let cleaned: String = part
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
                .collect();
            utf8_percent_encode(&cleaned, SEGMENT).to_string()
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub(crate) fn read<T: serde::de::DeserializeOwned>(source: &str) -> Result<(T, &str)> {
    let (yaml, body) = source
        .trim_start_matches('\u{feff}')
        .strip_prefix("---\n")
        .and_then(|v| v.split_once("\n---"))
        .context("missing front matter")?;
    Ok((serde_saphyr::from_str(yaml)?, body.trim_start_matches('\n')))
}

pub struct Record {
    pub path: String,
    pub source: Option<String>,
    pub title: String,
    pub description: String,
    pub date: DateTime<FixedOffset>,
    pub tags: Vec<String>,
    pub series: Vec<String>,
    pub weight: i32,
    pub collection: bool,
    pub pin: bool,
    pub body: String,
}

#[derive(Default)]
pub struct Poem {
    pub path: String,
    pub source: Option<String>,
    pub title: String,
    pub date: DateTime<FixedOffset>,
    pub genre: String,
    pub tags: Vec<String>,
    pub description: String,
    pub mood: Vec<String>,
    pub pin: bool,
    pub excerpt: Option<String>,
    pub body: String,
}

impl Poem {
    pub fn verse(&self) -> Option<String> {
        self.excerpt
            .as_deref()
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|s| !s.is_empty())
    }
}

#[derive(Default)]
pub struct Library {
    pub articles: Vec<Record>,
    pub poems: Vec<Poem>,
}

impl Library {
    pub fn paths(&self) -> BTreeSet<String> {
        self.articles
            .iter()
            .map(|row| row.path.clone())
            .chain(self.poems.iter().map(|poem| poem.path.clone()))
            .collect()
    }
}

pub struct Content {
    pub home: HomeData,
    pub public: Library,
    pub hidden: Library,
}

pub const DEFAULT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/content");

fn publication_date(value: &str) -> Result<DateTime<FixedOffset>> {
    if let Ok(day) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        // A bare Markdown date has always been interpreted at midnight UTC.
        return Ok(day.and_hms_opt(0, 0, 0).unwrap().and_utc().fixed_offset());
    }
    DateTime::parse_from_rfc3339(value)
        .with_context(|| format!("expected YYYY-MM-DD or an RFC 3339 timestamp, got {value:?}"))
}

pub fn scan(dir: &Path) -> Result<Content> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("content");
    let mut public = Library::default();
    let mut hidden = Library::default();
    let mut routes = BTreeMap::new();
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
            let (meta, body) =
                read::<Metadata>(&source).with_context(|| path.display().to_string())?;
            if meta.draft {
                continue;
            }
            let index = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let when = publication_date(&meta.date).with_context(|| path.display().to_string())?;
            let mut labels = BTreeSet::new();
            let tags = meta
                .tags
                .iter()
                .map(|s| s.trim().nfc().collect::<String>())
                .filter(|s| !s.is_empty() && labels.insert(s.clone()))
                .collect();
            let relative = path.strip_prefix(dir)?;
            let mut link = slug(relative);
            let is_index = section == "cs" && matches!(index.as_str(), "index" | "_index");
            if is_index {
                link.truncate(link.len() - index.len() - 1);
            }
            ensure!(
                link.starts_with(&format!("{section}/posts/"))
                    && !link.split('/').any(str::is_empty),
                "expected a valid slug under {section}/posts/ in {}",
                path.display()
            );
            if let Some(other) = routes.insert(link.clone(), path.to_owned()) {
                anyhow::bail!(
                    "duplicate route /{link}/ from {} and {}",
                    other.display(),
                    path.display()
                );
            }
            let collection =
                section == "cs" && (is_index || meta.categories.iter().any(|s| s == "合集"));
            ensure!(
                !meta.title.trim().is_empty() && (collection || !body.trim().is_empty()),
                "missing title or body in {}",
                path.display()
            );
            let library = if meta.hidden {
                &mut hidden
            } else {
                &mut public
            };
            let source = (!meta.hidden && !body.trim().is_empty()).then(|| source_path(relative));
            if section == "cs" {
                library.articles.push(Record {
                    path: format!("/{link}/"),
                    source,
                    title: meta.title.clone(),
                    description: meta.description.clone().unwrap_or_default(),
                    date: when,
                    tags,
                    series: meta.series.clone(),
                    collection,
                    pin: collection && meta.pin,
                    weight: meta.weight,
                    body: body.to_owned(),
                });
            } else {
                library.poems.push(Poem {
                    path: format!("/{link}/"),
                    source,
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
                    body: body.to_owned(),
                });
            }
            if meta.hidden {
                continue;
            }
            if collection {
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
        href: format!("/{url}/"),
        datetime: date.to_utc().to_rfc3339_opts(SecondsFormat::Millis, true),
        displayed: date
            .with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap())
            .format("%b %-d, %Y")
            .to_string(),
    });
    Ok(Content {
        home: HomeData {
            posts,
            poems,
            series,
            tags: all.len(),
            popular,
            latest,
        },
        public,
        hidden,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filenames_map_to_the_same_route_on_macos_and_linux() {
        assert_eq!(
            slug(Path::new("Café.md")),
            slug(Path::new("Cafe\u{301}.md"))
        );
        assert_eq!(
            source_path(Path::new("poetry/posts/folder-01/ST000_前言.md")),
            "poetry/posts/folder-01/ST000_%E5%89%8D%E8%A8%80.md"
        );
        assert_eq!(
            source_path(Path::new("cs/posts/C++/Cafe\u{301} #1.md")),
            "cs/posts/C%2B%2B/Caf%C3%A9%20%231.md"
        );
    }

    #[test]
    fn only_published_works_contribute_to_the_homepage() -> Result<()> {
        let root = std::env::current_exe()?.with_extension("home-test");
        fs::create_dir(&root)?;
        fs::create_dir_all(root.join("cs/posts/series"))?;
        fs::create_dir_all(root.join("poetry/posts"))?;
        for (file, day, extra) in [
            ("cs/posts/Rust Basics.md", 2, "tags: [Rust, rust, 'C++']"),
            ("cs/posts/series/index.md", 3, "categories: [合集]"),
            ("cs/posts/hidden.md", 4, "hidden: true\ntags: [Unlisted]"),
            ("cs/private.md", 5, "draft: true\ntags: [Unpublished]"),
            (
                "poetry/posts/song.md",
                1,
                "tags: [诗歌]\nexcerpt: '  a    verse '",
            ),
            (
                "poetry/posts/hidden.md",
                5,
                "hidden: true\nexcerpt: Unlisted",
            ),
            ("poetry/draft.md", 5, "draft: true\nexcerpt: Unpublished"),
        ] {
            fs::write(
                root.join(file),
                format!(
                    "---\ntitle: Test\ndate: 2026-04-0{day}T05:00:00+08:00\n{extra}\n---\nBodyOnly"
                ),
            )?;
        }
        let result = scan(&root);
        fs::write(
            root.join("cs/posts/rust-basics.md"),
            "---\ntitle: Test\ndate: 2026-01-01\nhidden: true\n---\nDuplicate",
        )?;
        let conflict = scan(&root);
        fs::remove_dir_all(&root)?;
        assert!(
            conflict
                .err()
                .unwrap()
                .to_string()
                .contains("duplicate route")
        );
        let Content {
            home: data,
            public,
            hidden,
        } = result?;
        assert_eq!(public.poems.len(), 1);
        assert_eq!(
            public.poems[0].source.as_deref(),
            Some("poetry/posts/song.md")
        );
        assert!(hidden.articles[0].source.is_none());
        assert!(hidden.poems[0].source.is_none());
        assert_eq!(
            public
                .articles
                .iter()
                .find(|r| !r.collection)
                .unwrap()
                .source
                .as_deref(),
            Some("cs/posts/Rust%20Basics.md")
        );
        assert_eq!(public.poems[0].verse().as_deref(), Some("a verse"));
        assert_eq!(public.articles.len(), 2);
        assert_eq!(
            hidden.paths(),
            BTreeSet::from(["/cs/posts/hidden/".into(), "/poetry/posts/hidden/".into()])
        );
        assert_eq!(hidden.articles[0].body, "BodyOnly");
        assert_eq!(
            publication_date("2024-02-29")?,
            publication_date("2024-02-29T00:00:00Z")?
        );
        assert!(publication_date("2026-02-29").is_err());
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
        assert_eq!(data.latest.unwrap().href, "/cs/posts/rust-basics/");
        Ok(())
    }
}
