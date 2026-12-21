mod about;
mod articles;
mod assets;
mod browse;
mod calendar;
mod calendar_index;
mod cards;
mod content;
#[cfg(feature = "diagnostics")]
mod diagnostics;
mod diagram;
mod figures;
mod friends;
mod gallery;
mod garden;
mod home;
mod listing;
mod markdown;
mod math;
mod poetry;
mod profile;
mod publication;
mod reader;
mod search;
mod styles;
mod timer;

use anyhow::{Context, Result, bail};
use dioxus::prelude::*;
use std::{env, fs, path::Path};

// The home page owns these rules. Deliver them with the first document
// so painting the portrait never has to wait for a second round trip.
const HOME_CSS: &str = concat!(
    include_str!("../../static/styles/foundation/preflight.css"),
    include_str!("../../static/styles/pages/home/utilities.css"),
    include_str!("../../static/styles/components/glass.css"),
    include_str!("../../static/styles/pages/home/home.css"),
    include_str!("../../static/styles/foundation/motion.css"),
    include_str!("../../static/styles/components/tilt.css"),
    include_str!("../../static/styles/foundation/sans.css"),
    include_str!("../../static/styles/foundation/serif.css"),
);

fn page(data: &content::HomeData, pkg: &str, startup: &str, css: &str, passive: &str) -> Element {
    rsx! {
            head {
                meta { charset: "utf-8" }
                meta { name: "viewport", content: "width=device-width, initial-scale=1.0" }
                meta { name: "color-scheme",content:"only light" }
                title { "QwQBiG's World" }
                meta { name:"description",content:"Notes on computer science, algorithms, programming, and embedded systems." }
                link { rel:"canonical", href:"https://iqwqi.win/" }
                link { rel:"icon", href:"/generated/site/avatar-160.webp", "type":"image/webp" }
                link { rel:"preload","as":"image","type":"image/avif",
                    "imagesrcset":"/generated/site/portrait-smile-192.avif 192w, /generated/site/portrait-smile-352.avif 352w, /generated/site/portrait-smile-528.avif 528w, /generated/site/portrait-smile.avif 640w",
                    "imagesizes":"(min-width: 1360px) 20rem, (min-width: 768px) 16rem, (min-width: 640px) 13rem, 11rem",
                    "fetchpriority":"high"
                }
                link { rel:"preload","as":"image", href:"/generated/site/avatar-160.webp",media:"(min-width: 924px)" }
                for font in ["home-sans", "home-serif", "home-serif-italic"] {
                    link { rel:"preload", "as":"font", "type":"font/woff2", href:"/fonts/{font}.woff2", "crossorigin":"anonymous" }
                }
                link { id: "home-module", rel:"preload", "as":"script", href:"{pkg}/home.js" }
                link { rel:"preload","as":"fetch","type":"application/wasm","crossorigin":"anonymous", href:"{pkg}/home_bg.wasm" }
                style { dangerous_inner_html: css }
                style { id: "passive-mode", media: "all",
                    dangerous_inner_html: passive
                }
            }
            body { class: "gradient-bg", "data-home": "",
                {home::home(data)}
                script { "type": "module", dangerous_inner_html: startup }
            }
    }
}

fn main() -> Result<()> {
    #[cfg(feature = "diagnostics")]
    {
        diagnostics::measure(build)
    }
    #[cfg(not(feature = "diagnostics"))]
    {
        build()
    }
}

fn build() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let root = match args.as_slice() {
        [] => Path::new(content::DEFAULT),
        [dir] => Path::new(dir),
        _ => bail!("usage: homepage [CONTENT_DIR]"),
    };
    let content::Content {
        home: data,
        public,
        hidden,
    } = content::scan(root)?;
    let hidden_paths = hidden.paths();
    let posts = articles::catalog(public.articles)?;
    let poems = public.poems;
    let unlisted = articles::catalog(hidden.articles)?;
    let input = std::path::PathBuf::from(env::var_os("SITE_PKG").context("Build with ./build.sh")?);
    let output = Path::new("dist/pkg");
    let startup = assets::startup(&input, "startup")?;
    let wall_layout = assets::startup(&input, "wall_layout")?;
    let previous = env::var_os("SITE_PREVIOUS_PKG").map(std::path::PathBuf::from);
    let publish = |name| assets::publish(&input, output, previous.as_deref(), name);
    let home_pkg = publish("home")?;
    let gallery_pkg = publish("gallery")?;
    let timer_pkg = publish("timer")?;
    let reading_pkg = assets::ReaderAssets::new(
        publish("reading")?,
        publish("comments")?,
        publish("search")?,
    );
    let calendar_pkg = publish("calendar")?;
    let profile_pkg = publish("profile")?;
    let garden_pkg = publish("garden")?;
    let garden = dioxus_ssr::render_element(garden::page(&garden_pkg));
    fs::create_dir_all("dist/garden")?;
    fs::write(
        "dist/garden/index.html",
        format!(
            r#"<!doctype html>
<html lang="en">{garden}</html>
"#
        ),
    )?;
    articles::render("/about/", about::page(&profile_pkg, &posts, &poems))?;
    articles::render("/friends/", friends::page(&profile_pkg))?;
    search::publish(&posts, &poems, &reading_pkg)?;
    let tag_pages = browse::publish(&posts, &poems, &reading_pkg)?;
    articles::publish(&posts, &unlisted, &reading_pkg, &tag_pages)?;
    poetry::publish(&poems, &hidden.poems, &reading_pkg)?;
    let index = calendar_index::encode(&posts, &poems)?;
    let calendar = dioxus_ssr::render_element(calendar::page(&calendar_pkg, &index));
    fs::create_dir_all("dist/calendar")?;
    fs::write(
        "dist/calendar/index.html",
        format!(
            r#"<!DOCTYPE html>
<html lang="en" data-theme="light" style="color-scheme:only light">{calendar}</html>
"#
        ),
    )?;
    let css = styles::compact("home.css", HOME_CSS)?;
    let passive = styles::compact(
        "passive.css",
        include_str!("../../static/styles/pages/home/passive.css"),
    )?;
    let markup = dioxus_ssr::render_element(page(&data, &home_pkg, &startup, &css, &passive));
    let wall = dioxus_ssr::render_element(gallery::page(&gallery_pkg, &wall_layout));
    fs::create_dir_all("dist/gallery")?;
    fs::write(
        "dist/gallery/index.html",
        format!(
            r#"<!DOCTYPE html>
<html lang="en" data-theme="light" data-gallery-pending style="color-scheme:only light">{wall}</html>
"#
        ),
    )?;
    let dial = dioxus_ssr::render_element(timer::page(
        &timer_pkg,
        &styles::compact("timer.css", timer::TIMER_CSS)?,
    ));
    fs::create_dir_all("dist/timer")?;
    fs::write(
        "dist/timer/index.html",
        format!(
            r#"<!DOCTYPE html>
<html lang="en" data-theme="light" style="color-scheme:only light">{dial}</html>
"#
        ),
    )?;
    fs::write(
        "dist/index.html",
        format!(
            "<!DOCTYPE html>\n<html lang=\"en\" data-theme=\"light\" data-home style=\"color-scheme:only light\">{markup}</html>\n"
        ),
    )?;
    publication::publish(&posts, &poems, &hidden_paths, &reading_pkg.reading)?;
    println!(
        "{} posts, {} series, {} tags, {} poems",
        data.posts, data.series, data.tags, data.poems
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_library_renders_the_published_homepage() -> Result<()> {
        let data = content::scan(Path::new(content::DEFAULT))?.home;
        let post = data.latest.as_ref().expect("missing latest post");
        assert!(data.posts + data.poems > 0);
        assert!(post.href.starts_with('/'));
        assert!(data.popular.len() <= 8);
        let html = dioxus_ssr::render_element(page(&data, "/pkg", "", HOME_CSS, ""));
        assert!(html.contains(&post.href));
        for tag in &data.popular {
            assert!(tag.href.starts_with("/tags/"));
            assert!(html.contains(&tag.href));
        }
        Ok(())
    }

    #[test]
    fn html_has_links_and_media_before_wasm_and_escapes_metadata() {
        let html = dioxus_ssr::render_element(page(
            &content::HomeData {
                posts: 1,
                series: 0,
                poems: 0,
                tags: 1,
                latest: None,
                popular: vec![content::Tag {
                    label: "<test-tag>".into(),
                    count: 1,
                    href: "/tags/example/".into(),
                }],
            },
            "/pkg",
            "",
            HOME_CSS,
            "",
        ));
        assert!(html.contains("href=\"/timer/\""));
        assert!(html.contains("href=\"/gallery/\""));
        assert!(!html.contains("gallery_bg.wasm"));
        assert!(html.contains("href=\"/calendar/\""));
        assert!(!html.contains("calendar_bg.wasm"));
        assert!(html.contains("id=\"home-module\""));
        assert!(!html.contains("timer_bg.wasm"));
        assert_eq!(html.matches("data-stat=").count(), 4);
        for path in [
            "/cs/",
            "/series/",
            "/tags/",
            "/archives/",
            "/search/",
            "/friends/",
            "/about/",
        ] {
            assert!(html.contains(&format!("href=\"{path}\"")));
        }
        assert!(html.matches("href=\"/poetry/\"").count() >= 2);
        assert!(html.contains("portrait-smile.webp"));
        assert!(html.contains("<audio"));
        assert!(html.contains("&#60;test-tag&#62;"));
        assert!(!html.contains("<test-tag>"));
    }
}
