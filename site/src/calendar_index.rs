//! Match the chronological public index, independent of the reader build mode.
use crate::{articles::Post, content::Poem};
use anyhow::{Result, ensure};
use percent_encoding::percent_decode_str;
use serde::Serialize;

#[derive(Serialize)]
struct Work<'a> {
    date: String,
    kind: &'static str,
    title: &'a str,
    url: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    verse: Option<String>,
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
                url: &post.record.path,
                verse: None,
            },
        ));
    }
    for poem in poems {
        ensure!(poem.path.starts_with("/poetry/"), "unexpected poetry path");
        let when = crate::poetry::when(poem);
        works.push((
            when,
            &poem.path,
            Work {
                date: when.format("%Y-%m-%d").to_string(),
                kind: "poem",
                title: &poem.title,
                url: &poem.path,
                verse: poem.verse(),
            },
        ));
    }
    // Break ties by the original slug. The order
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
            date: date.parse().unwrap(),
            excerpt: Some("</script> & <a>".into()),
            ..Poem::default()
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
    fn library_includes_every_visible_work_once() -> Result<()> {
        let content = crate::content::scan(std::path::Path::new(crate::content::DEFAULT))?;
        let home = content.home;
        let poems = content.public.poems;
        let articles = content.public.articles;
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
