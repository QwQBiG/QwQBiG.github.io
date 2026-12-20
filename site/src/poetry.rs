//! Static collection, genre filters and poem pages share the article reader.
mod body;
mod listing;

use crate::{
    articles,
    content::{HomeData, Poem, SEGMENT},
    reader,
};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset, SecondsFormat};
use dioxus::prelude::*;
use percent_encoding::{percent_decode_str, utf8_percent_encode};
use std::collections::BTreeSet;

struct Genre {
    name: String,
    href: String,
    count: usize,
}

pub(crate) fn href(poem: &Poem) -> String {
    if poem.body.is_some() {
        poem.path.clone()
    } else {
        format!("https://iqwqi.win{}", poem.path)
    }
}

pub(crate) fn when(poem: &Poem) -> DateTime<FixedOffset> {
    poem.date
        .with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap())
}

fn genre_url(genre: &str) -> String {
    format!("/poetry/genres/{}/", utf8_percent_encode(genre, SEGMENT))
}

fn collection(poems: &[Poem]) -> (Vec<&Poem>, Vec<Genre>) {
    let mut ordered: Vec<_> = poems.iter().collect();
    ordered.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then_with(|| percent_decode_str(&a.path).cmp(percent_decode_str(&b.path)))
    });
    // Genre order follows the most recent publication, independent of pinning.
    let mut genres = Vec::<Genre>::new();
    for poem in &ordered {
        if let Some(genre) = genres.iter_mut().find(|genre| genre.name == poem.genre) {
            genre.count += 1;
        } else {
            genres.push(Genre {
                href: genre_url(&poem.genre),
                name: poem.genre.clone(),
                count: 1,
            });
        }
    }
    ordered.sort_by_key(|poem| !poem.pin);
    (ordered, genres)
}

pub fn publish(poems: &[Poem], home: &mut HomeData, pkg: &str) -> Result<()> {
    let (ordered, genres) = collection(poems);
    let css = format!("{pkg}/reading.css");
    let mut pages = BTreeSet::new();
    for poem in poems {
        ensure!(
            poem.path.starts_with("/poetry/posts/"),
            "unexpected poetry route {}",
            poem.path
        );
        if let Some(source) = &poem.body {
            ensure!(
                pages.insert(poem.path.clone()),
                "duplicate route {}",
                poem.path
            );
            let html = body::render(source).with_context(|| poem.path.clone())?;
            articles::render(&poem.path, page(poem, &html, pkg, &css))?;
        }
    }
    if let Some(post) = home.latest.as_mut()
        && let Some(local) = post.href.strip_prefix("https://iqwqi.win")
        && pages.contains(local)
    {
        post.href = local.to_owned();
    }
    println!(
        "{} of {} poems built locally in {} genres",
        pages.len(),
        poems.len(),
        genres.len()
    );
    for genre in &genres {
        let selected = ordered
            .iter()
            .copied()
            .filter(|p| p.genre == genre.name)
            .collect::<Vec<_>>();
        articles::render(
            &genre.href,
            listing::page(&selected, &genres, Some(&genre.name), pkg, &css),
        )?;
        pages.insert(genre.href.clone());
    }
    articles::render(
        "/poetry/",
        listing::page(&ordered, &genres, None, pkg, &css),
    )?;
    articles::finish_routes(
        "dist/pkg/poetry.routes",
        &pages,
        &["/poetry/posts/", "/poetry/genres/"],
    )
}

fn page(poem: &Poem, html: &str, pkg: &str, css: &str) -> Element {
    let title = format!("{} - Poetry", poem.title);
    let description = if poem.description.is_empty() {
        &poem.title
    } else {
        &poem.description
    };
    let date = when(poem);
    let datetime = date.to_utc().to_rfc3339_opts(SecondsFormat::Millis, true);
    let displayed = date.format("%b %-d, %Y").to_string();
    let lang = if poem.genre == "英文诗" {
        "en"
    } else {
        "zh-CN"
    };
    rsx! {
        {reader::head(&title, description, &poem.path, pkg, css, false)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("poetry")}
            main { class: "flex-1 py-12", "data-reader": "", tabindex: "-1",
                div { class: "poetry-reader mx-auto px-4 sm:px-6 lg:px-8",
                    div { class: reader::GLASS,
                        article { class: "poetry-article",
                            header {
                                h1 { class: "text-text-primary mb-6", "{poem.title}" }
                                div { class: "poem-details flex flex-wrap items-center justify-center gap-3 text-text-muted",
                                    time { datetime, "{displayed}" }
                                    span { "·" }
                                    a { href: genre_url(&poem.genre), lang: "zh-CN", class: "bg-primary/10 text-primary rounded-full", "{poem.genre}" }
                                }
                                if !poem.tags.is_empty() {
                                    div { class: "poem-tags flex flex-wrap justify-center gap-2",
                                        for tag in &poem.tags {
                                            a { href: format!("https://iqwqi.win/tags/{}/", utf8_percent_encode(&tag.to_lowercase(), SEGMENT)),
                                                class: "py-1 text-sm bg-bg-secondary text-text-secondary rounded-full",
                                                "#{tag}"
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "poetry-content", lang, dangerous_inner_html: html }
                        }
                    }
                    {reader::discussion(&poem.path)}
                }
            }
            {reader::footer()}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_is_local_to_the_collection_and_genre_order_uses_dates() -> Result<()> {
        let intro = Poem {
            path: "/poetry/posts/intro/".into(),
            title: "前言".into(),
            date: "2023-10-01T02:30:00Z".parse()?,
            pin: true,
            genre: "古诗".into(),
            body: Some("正文".into()),
            ..Poem::default()
        };
        let song = Poem {
            path: "/poetry/posts/song/".into(),
            date: "2026-06-30T19:00:00Z".parse()?,
            title: "江南".into(),
            genre: "词".into(),
            ..Poem::default()
        };
        let poems = [song, intro];
        let (ordered, genres) = collection(&poems);
        assert_eq!(ordered[0].title, "前言");
        assert_eq!(genres[0].href, "/poetry/genres/%E8%AF%8D/");
        assert_eq!(href(ordered[1]), "https://iqwqi.win/poetry/posts/song/");
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&crate::calendar_index::encode(&[], &poems)?)?;
        assert_eq!(rows[0]["date"], "2026-07-01");
        assert_eq!(rows[1]["date"], "2023-10-01");
        assert_eq!(rows[1]["url"], "/poetry/posts/intro/");
        Ok(())
    }

    #[test]
    fn public_collection_has_a_static_reader_and_original_comment_path() -> Result<()> {
        let poems = crate::content::poems()?;
        let intro = poems.iter().find(|p| p.pin && p.title == "前言").unwrap();
        let body = body::render(intro.body.as_deref().unwrap())?;
        let html = dioxus_ssr::render_element(page(intro, &body, "/pkg", "/reading.css"));
        assert!(html.contains("半瓶子醋"));
        assert!(html.contains("Oct 1, 2023"));
        assert!(html.contains("data-path=\"/poetry/posts/folder-01/st000_%E5%89%8D%E8%A8%80/\""));
        assert!(html.contains(&format!("href=\"https://iqwqi.win{}\"", intro.path)));
        assert!(!html.contains("comments_bg.wasm"));
        assert!(!html.contains("jetbrains-mono"));
        Ok(())
    }
}
