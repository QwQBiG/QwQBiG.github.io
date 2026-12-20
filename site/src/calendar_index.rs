//! Match the chronological public index, independent of the reader build mode.
use crate::{articles::Post, content::Poem};
use anyhow::{Result, ensure};
use chrono::{DateTime, FixedOffset};
use percent_encoding::percent_decode_str;
use serde::Serialize;
use std::borrow::Cow;

#[derive(Serialize)]
struct Work<'a> {
    date: String,
    kind: &'static str,
    title: &'a str,
    url: Cow<'a, str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verse: Option<&'a str>,
}

pub fn encode(posts: &[Post], poems: &[Poem]) -> Result<String> {
    let mut works = Vec::with_capacity(posts.len() + poems.len());
    for post in posts.iter().filter(|p| !p.record.collection) {
        works.push((
            post.when,
            &post.record.path,
            Work {
                date: post.datetime(),
                kind: "post",
                title: &post.record.title,
                url: Cow::Borrowed(&post.href),
                verse: None,
            },
        ));
    }
    let shanghai = FixedOffset::east_opt(8 * 3600).unwrap();
    for poem in poems {
        ensure!(poem.path.starts_with("/poetry/"), "unexpected poetry path");
        let when = DateTime::parse_from_rfc3339(&poem.date)?.with_timezone(&shanghai);
        works.push((
            when,
            &poem.path,
            Work {
                date: when.format("%Y-%m-%d").to_string(),
                kind: "poem",
                title: &poem.title,
                url: Cow::Owned(format!("https://iqwqi.win{}", poem.path)),
                verse: poem.verse.as_deref(),
            },
        ));
    }
    // Ties use the original slug, never the local/remote destination. The order
    // also determines which verse a quiet day receives.
    works.sort_by(|(a, path_a, _), (b, path_b, _)| {
        b.cmp(a)
            .then_with(|| percent_decode_str(path_a).cmp(percent_decode_str(path_b)))
    });
    let rows: Vec<_> = works.into_iter().map(|(_, _, work)| work).collect();
    Ok(serde_json::to_string(&rows)?.replace('<', "\\u003c"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserve_publication_order_and_escape_inline_data() -> Result<()> {
        let poem = |name: &str, date: &str| Poem {
            path: format!("/poetry/{name}/"),
            title: name.to_owned(),
            date: date.to_owned(),
            verse: Some("</script> & <a>".into()),
        };
        let encoded = encode(
            &[],
            &[
                poem("b", "2024-02-28T17:00:00Z"),
                poem("a", "2024-02-29T01:00:00+08:00"),
                poem("z", "2024-02-29T03:00:00+08:00"),
            ],
        )?;
        assert!(!encoded.contains('<'));
        let rows: Vec<serde_json::Value> = serde_json::from_str(&encoded)?;
        assert_eq!(
            rows.iter()
                .map(|w| w["title"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["z", "a", "b"]
        );
        assert!(rows.iter().all(|w| w["date"] == "2024-02-29"));
        assert_eq!(rows[0]["verse"], "</script> & <a>");
        Ok(())
    }

    #[test]
    fn snapshots_include_every_visible_work_once() -> Result<()> {
        let home = crate::content::snapshot()?;
        let poems = crate::content::poems()?;
        let articles = crate::content::examples()?;
        assert_eq!(
            home.posts,
            articles.iter().filter(|p| !p.collection).count()
        );
        assert_eq!(home.poems, poems.len());
        assert_eq!(
            home.poems,
            poems
                .iter()
                .map(|p| &p.path)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        );
        Ok(())
    }
}
