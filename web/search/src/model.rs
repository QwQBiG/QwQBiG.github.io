//! Index the public fields once. Within each rank, keep publication order.
use serde::Deserialize;
use std::fmt::Write;

const EMPTY: &str = r#"<div class="text-center text-text-muted py-12">Type to search.</div>"#;
const NO_MATCH: &str = r#"<div class="text-center text-text-muted py-12">No results found.</div>"#;
const MARK: &str = r#"<mark class="bg-primary/20 text-primary px-1 rounded">"#;

fn fold_width(c: char) -> char {
    match c {
        '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap(),
        '　' => ' ',
        _ => c,
    }
}

pub(crate) fn normalize(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    let mut space = false;
    for ch in text.chars().map(fold_width) {
        if ch.is_whitespace() || ch == '\u{feff}' {
            space = !key.is_empty();
        } else {
            if space {
                key.push(' ');
                space = false;
            }
            key.extend(ch.to_lowercase());
        }
    }
    key
}

#[derive(Deserialize, Default)]
#[serde(from = "String")]
struct Field {
    text: String,
    key: String,
}

impl From<String> for Field {
    fn from(text: String) -> Self {
        Self {
            key: normalize(&text),
            text,
        }
    }
}

fn escape(out: &mut String, ch: char) {
    match ch {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\'' => out.push_str("&#39;"),
        _ => out.push(ch),
    }
}

// Folding a full-width character can change its byte length. Advance only
// by whole characters in the original text, never by normalized byte offsets.
fn prefix_bytes(text: &str, mut term: &str) -> Option<usize> {
    for (start, ch) in text.char_indices() {
        for c in fold_width(ch).to_lowercase() {
            term = term.strip_prefix(c)?;
        }
        if term.is_empty() {
            return Some(start + ch.len_utf8());
        }
    }
    None
}

impl Field {
    fn matches(&self, terms: &[&str]) -> bool {
        terms.iter().any(|term| self.key.contains(term))
    }

    fn highlight(&self, out: &mut String, phrases: &[&str]) {
        let mut rest = self.text.as_str();
        if !self.matches(phrases) {
            rest.chars().for_each(|c| escape(out, c));
            return;
        }
        while let Some(ch) = rest.chars().next() {
            if let Some(n) = phrases.iter().find_map(|phrase| prefix_bytes(rest, phrase)) {
                out.push_str(MARK);
                rest[..n].chars().for_each(|c| escape(out, c));
                out.push_str("</mark>");
                rest = &rest[n..];
            } else {
                escape(out, ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
    }
}

#[derive(Deserialize)]
struct Entry {
    title: Field,
    #[serde(default)]
    description: Field,
    #[serde(default)]
    excerpt: Field,
    #[serde(default)]
    tags: Vec<Field>,
    #[serde(default)]
    series: Vec<Field>,
    collection: String,
    slug: String,
    #[serde(default)]
    date: String,
    #[serde(skip)]
    displayed: String,
}

// The index already contains publication days in the site's time zone.
fn display_date(date: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (year, rest) = date.split_once('-')?;
    let (month, day) = rest.split_once('-')?;
    if year.len() != 4
        || month.len() != 2
        || day.len() != 2
        || ![year, month, day]
            .iter()
            .all(|s| s.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let month = MONTHS.get(month.parse::<usize>().ok()?.checked_sub(1)?)?;
    let day = day.parse::<u8>().ok()?;
    (1..=31)
        .contains(&day)
        .then(|| format!("{month} {day}, {year}"))
}

fn labels<'a>(
    out: &mut String,
    start: &str,
    mut fields: impl Iterator<Item = &'a Field>,
    phrases: &[&str],
) {
    let Some(first) = fields.next() else {
        return;
    };
    out.push_str(start);
    first.highlight(out, phrases);
    for field in fields {
        out.push_str(", ");
        field.highlight(out, phrases);
    }
    out.push_str("</span>");
}

impl Entry {
    fn contains(&self, term: &str) -> bool {
        (self.collection == "projects" && self.slug.contains(term))
            || [&self.title, &self.description, &self.excerpt]
                .into_iter()
                .chain(&self.tags)
                .chain(&self.series)
                .any(|field| field.key.contains(term))
    }

    fn visible_tags(&self, terms: &[&str]) -> Vec<&Field> {
        let mut visible: Vec<&Field> = Vec::with_capacity(3);
        let matched = self.tags.iter().filter(|tag| tag.matches(terms));
        for tag in matched.chain(&self.tags) {
            if !visible.iter().any(|shown| shown.text == tag.text) {
                visible.push(tag);
                if visible.len() == 3 {
                    break;
                }
            }
        }
        visible
    }

    fn card(&self, out: &mut String, terms: &[&str], phrases: &[&str]) {
        let kind = match self.collection.as_str() {
            "poetry" => "Poem",
            "projects" => "Project",
            _ => "Post",
        };
        // The only dynamic attribute values are validated at parse time.
        write!(
            out,
            r#"<a href="/{}/{}/" class="search-result-item block">
    <div class="search-result-byline">
      <span class="search-result-kind">{kind}</span>
      "#,
            self.collection, self.slug
        )
        .unwrap();
        let series = self.series.iter().filter(|field| field.matches(terms));
        labels(
            out,
            r#"<span class="search-result-series">"#,
            series,
            phrases,
        );
        out.push_str(
            r#"
    </div>
    <h3 class="search-result-title">"#,
        );
        self.title.highlight(out, phrases);
        out.push_str("</h3>\n    ");
        let show_excerpt = phrases
            .iter()
            .any(|p| self.excerpt.key.contains(p) && !self.description.key.contains(p));
        let preview = if show_excerpt {
            &self.excerpt
        } else {
            &self.description
        };
        if !preview.text.is_empty() {
            out.push_str(r#"<p class="search-result-excerpt">"#);
            preview.highlight(out, phrases);
            out.push_str("</p>");
        }
        out.push_str(r#"<div class="search-result-meta">"#);
        if !self.date.is_empty() {
            write!(
                out,
                r#"<time datetime="{}">{}</time>"#,
                self.date, self.displayed
            )
            .unwrap();
        }
        labels(out, "<span>", self.visible_tags(terms).into_iter(), phrases);
        out.push_str("\n    </div>\n  </a>");
    }
}

pub(crate) struct Index(Vec<Entry>);

impl Index {
    pub(crate) fn parse(json: &str) -> Result<Self, ()> {
        let mut entries: Vec<Entry> = serde_json::from_str(json).map_err(|_| ())?;
        for entry in &mut entries {
            if !entry.slug.split('/').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
            }) {
                return Err(());
            }
            match entry.collection.as_str() {
                "cs" | "poetry" => entry.displayed = display_date(&entry.date).ok_or(())?,
                "projects" if entry.date.is_empty() && !entry.slug.contains('/') => {}
                _ => return Err(()),
            }
        }
        Ok(Self(entries))
    }

    pub(crate) fn with_projects(mut self, json: Option<&str>) -> Self {
        // Older cached pages have no project data. Keep their article and
        // poetry results usable even if the optional index is missing or stale.
        if let Some(json) = json
            && let Ok(projects) = Self::parse(json)
        {
            self.0.extend(
                projects
                    .0
                    .into_iter()
                    .filter(|e| e.collection == "projects"),
            );
        }
        self
    }

    fn suggestions(&self) -> String {
        let mut names = Vec::new();
        let mut html = String::new();
        for series in self.0.iter().flat_map(|entry| &entry.series) {
            if names.contains(&series.text.as_str()) {
                continue;
            }
            if names.is_empty() {
                html.push_str(r#"<section class="search-suggestions"><h2>Search by series</h2>"#);
            }
            names.push(series.text.as_str());
            html.push_str(r#"<button type="button" data-series-query>"#);
            series.text.chars().for_each(|ch| escape(&mut html, ch));
            html.push_str("</button>");
        }
        if names.is_empty() {
            return EMPTY.into();
        }
        html.push_str("</section>");
        html
    }

    pub(crate) fn render(&self, query: &str) -> String {
        let query = normalize(query);
        if query.is_empty() {
            return self.suggestions();
        }
        // Try the complete phrase first, then longer literal terms before
        // their prefixes. Repeated words should not add a new condition.
        let mut terms: Vec<_> = query.split(' ').collect();
        terms.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        terms.dedup();
        let mut phrases = terms.clone();
        if terms.len() > 1 {
            phrases.insert(0, &query);
        }
        let mut ranked = [Vec::new(), Vec::new(), Vec::new()];
        for entry in &self.0 {
            if !terms.iter().all(|term| entry.contains(term)) {
                continue;
            }
            let rank = if entry.title.key == query
                || (entry.collection == "projects" && entry.slug == query)
            {
                0
            } else if terms.len() == 1 || entry.contains(&query) {
                1
            } else {
                2
            };
            ranked[rank].push(entry);
        }
        let mut html = String::new();
        for entry in ranked.into_iter().flatten() {
            entry.card(&mut html, &terms, &phrases);
        }
        if html.is_empty() {
            NO_MATCH.into()
        } else {
            html
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_titles_then_phrases_then_split_fields_keep_index_order() {
        let index=Index::parse(r#"[
            {"title":"Book","slug":"tag","collection":"cs","date":"2026-01-01","tags":["C++ Primer"]},
            {"title":"Primer notes","slug":"split","collection":"cs","date":"2026-01-01","tags":["A","B","C","C++"]},
            {"title":"C++ Primer notes","slug":"phrase","collection":"cs","date":"2026-01-01"},
            {"title":"Ｃ＋＋　Primer","slug":"exact","collection":"cs","date":"2026-01-01"},
            {"title":"C++ only","slug":"missing","collection":"cs","date":"2026-01-01"}
        ]"#).unwrap();
        let html = index.render("  c++ \n PRIMER ");
        assert_eq!(html, index.render("Ｃ＋＋ primer"));
        let order: Vec<_> = html
            .split("href=\"/cs/")
            .skip(1)
            .map(|s| s.split('/').next().unwrap())
            .collect();
        assert_eq!(order, ["exact", "tag", "phrase", "split"]);
        assert!(html.contains(">Ｃ＋＋　Primer</mark>"));
        assert!(html.contains(">C++</mark>, A, B"));
        assert!(html.contains("Jan 1, 2026"));
        assert_eq!(index.render("Primer missing"), NO_MATCH);
    }

    #[test]
    fn projects_match_by_slug_category_and_stack_without_a_publication_date() {
        let index = Index::parse(
            r#"[{"title":"弦歌册 XianGeCe 指南","collection":"cs","slug":"posts/xiangece","date":"2026-12-01"}]"#,
        )
        .unwrap()
        .with_projects(Some(
            r#"[{"title":"弦歌册","collection":"projects","slug":"xiangece","tags":["Application","Android","Kotlin"]}]"#,
        ));
        let html = index.render("XianGeCe Application Kotlin");
        assert!(html.contains(r#"href="/projects/xiangece/""#));
        assert!(html.contains(">Project</span>"));
        assert!(html.contains(">Kotlin</mark>"));
        assert!(!html.contains("<time"));
        assert!(
            index
                .render("XianGeCe")
                .starts_with(r#"<a href="/projects/xiangece/""#)
        );
        assert_eq!(
            index.render("弦歌册").matches("search-result-item").count(),
            2
        );
        assert_eq!(index.render(""), EMPTY);
        assert!(Index::parse(r#"[{"title":"A","slug":"a/b","collection":"projects"}]"#).is_err());
        assert!(Index::parse(r#"[{"title":"A","slug":"a","collection":"cs"}]"#).is_err());
    }

    #[test]
    fn matching_series_and_tags_are_promoted_and_escaped() {
        let index=Index::parse(r#"[
            {"title":"范围循环 <&>","slug":"posts/cpp","collection":"cs","date":"2026-01-02","series":["C++ <A&B>","Practice"],"tags":["one","two","three","C++","C++","<C++>"]},
            {"title":"Other","slug":"posts/other","collection":"cs","date":"2025-12-12","series":["Practice"]}
        ]"#).unwrap();
        let suggestions = index.render("　");
        assert_eq!(suggestions.matches("data-series-query").count(), 2);
        assert!(suggestions.contains(">C++ &lt;A&amp;B&gt;</button>"));
        let html = index.render("Ｃ＋＋ 循环");
        assert!(html.contains(">C++</mark> &lt;A&amp;B&gt;</span>"));
        assert!(html.contains(">循环</mark> &lt;&amp;&gt;"));
        assert!(html.contains(">C++</mark>&gt;, one"));
        assert!(!html.contains("Practice"));
        assert!(!html.contains("<A&B>"));
    }

    #[test]
    fn distinct_verse_only_replaces_the_intro_when_it_adds_a_match() {
        let index=Index::parse(r#"[
            {"title":"无题","slug":"posts/诗集/st001_无题","collection":"poetry","date":"2023-10-01","description":"Written in spring.","excerpt":"The river runs, the moon is still."}
        ]"#).unwrap();
        let html = index.render(" THE RIVER RUNS,\nTHE MOON IS STILL. ");
        assert!(html.contains(">Poem</span>"));
        assert!(html.contains(">The river runs, the moon is still.</mark>"));
        assert!(html.contains("href=\"/poetry/posts/诗集/st001_无题/\""));
        assert!(!html.contains("spring"));
        assert!(index.render("无题").contains("Written in spring."));
        assert_eq!(index.render(""), EMPTY);
    }

    #[test]
    fn punctuation_is_literal_and_the_longest_term_wins() {
        let index=Index::parse(r#"[
            {"title":"𠮷 Ｃ＋＋11 [.*] C++","slug":"posts/example","collection":"cs","date":"2026-04-08","live":true}
        ]"#).unwrap();
        let html = index.render("c++ [.*] c++11");
        assert!(html.contains("href=\"/cs/posts/example/\""));
        assert!(html.contains(">Ｃ＋＋11</mark>"));
        assert!(html.contains(">[.*]</mark>"));
        assert_eq!(html.matches(MARK).count(), 3);
    }

    #[test]
    fn invalid_indexes_and_unsafe_attributes_are_rejected() {
        assert!(Index::parse("{}").is_err());
        for slug in [
            "posts/..",
            "posts/./a",
            "posts/%2e%2e",
            "//host",
            "posts/",
            "<a>",
            "a?b",
            "a#b",
            "a\\b",
            "a\"b",
        ] {
            let json = serde_json::json!([{"title":"A","slug":slug,"collection":"cs","date":"2025-01-08"}]);
            assert!(Index::parse(&json.to_string()).is_err(), "{slug}");
        }
        assert!(
            Index::parse(r#"[{"title":"A","slug":"a","collection":"../","date":"2025-01-08"}]"#)
                .is_err()
        );
        assert!(
            Index::parse(r#"[{"title":"A","slug":"a","collection":"cs","date":"2025-01-\"x"}]"#)
                .is_err()
        );
    }
}
