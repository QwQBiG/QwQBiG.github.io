//! Static recovery links and an allowlist for bookmarks with old tag casing.
use crate::{reader, timer};
use dioxus::prelude::*;
use std::collections::BTreeSet;

const HOME_PATH: &str = "M3 12l2-2m0 0l7-7 7 7M5 10v10a1 1 0 001 1h3m10-11l2 2m-2-2v10a1 1 0 01-1 1h-3m-6 0a1 1 0 001-1v-4a1 1 0 011-1h2a1 1 0 011 1v4a1 1 0 001 1m-6 0h6";

pub(super) fn page(pkg: &str, pages: &BTreeSet<String>) -> String {
    let tags = pages
        .iter()
        .filter_map(|route| route.strip_prefix("/tags/")?.strip_suffix('/'))
        .collect::<Vec<_>>()
        .join(" ");
    let document = dioxus_ssr::render_element(rsx! {
        head {
            meta { charset: "utf-8" }
            meta { name: "viewport", content: "width=device-width, initial-scale=1.0" }
            meta { name: "robots", content: "noindex" }
            title { "404 - Page not found" }
            meta { name: "description", content: "The requested page could not be found." }
            link { rel: "icon", href: "/generated/site/avatar-160.webp", "type": "image/webp" }
            style { dangerous_inner_html: crate::styles::NAVIGATION }
            link { rel: "stylesheet", href: "{pkg}/reading.css" }
            script { "type": "module", src: "{pkg}/reading.js" }
        }
        body { class: reader::SHELL, "data-tag-keys": "{tags}",
            {timer::floating_nav("")}
            main { class: "flex-1 flex items-center justify-center text-center px-4", style: "padding-block:6rem",
                div {
                    div { class: "font-bold mb-4 text-primary", style: "font-size:6rem;line-height:1;opacity:.25", "404" }
                    h1 { class: "font-sans font-bold text-3xl text-text-primary mb-4", "Page not found" }
                    p { class: "font-sans text-text-secondary mb-8 mx-auto", style: "font-size:1.125rem;line-height:1.75rem;max-width:28rem",
                        "This page may have moved, or the link may be incorrect."
                    }
                    div { class: "flex flex-wrap justify-center gap-4",
                        {link("/", "Go home", HOME_PATH, "bg-primary text-white hover:bg-primary-dark")}
                        {link("/archives/", "Browse the archives", crate::cards::CALENDAR_PATH, "bg-bg-secondary text-text-primary border border-border-color hover:text-primary-dark")}
                    }
                }
            }
            {reader::footer()}
        }
    });
    format!(
        r#"<!DOCTYPE html>
<html lang="en" class="reading-fonts" data-theme="light">{document}</html>
"#
    )
}

fn link(href: &str, label: &str, icon: &str, classes: &str) -> Element {
    rsx! {
        a { href: "{href}", class: "inline-flex items-center gap-2 rounded-full font-medium transition-colors {classes}", style: "padding:.75rem 1.5rem",
            svg { class: "w-5 h-5", "aria-hidden": "true", "fill": "none", "stroke": "currentColor", "viewBox": "0 0 24 24",
                path { "stroke-linecap": "round", "stroke-linejoin": "round", "stroke-width": "2", d: "{icon}" }
            }
            "{label}"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_pages_offer_root_relative_links_without_script() {
        let routes = BTreeSet::from([
            "/tags/".into(),
            "/tags/c%2B%2B/".into(),
            "/cs/posts/rust/".into(),
        ]);
        let html = page("/pkg/test", &routes);
        for expected in [
            r#"data-tag-keys="c%2B%2B""#,
            r#"name="robots" content="noindex""#,
            r#"href="/pkg/test/reading.css""#,
            r#"href="/""#,
            r#"href="/archives/""#,
            "Go home",
            "Browse the archives",
        ] {
            assert!(html.contains(expected), "{expected}");
        }
    }
}
