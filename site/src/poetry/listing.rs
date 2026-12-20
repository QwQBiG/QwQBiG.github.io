//! The public collection and each genre use the same searchable card grid.
use super::{Genre, href, when};
use crate::{content::Poem, reader};
use dioxus::prelude::*;
use std::collections::BTreeSet;

const ART: &str = include_str!("../../poetry.svg");

pub(super) fn page(
    poems: &[&Poem],
    genres: &[Genre],
    selected: Option<&str>,
    pkg: &str,
    css: &str,
) -> Element {
    let current = genres.iter().find(|g| selected == Some(g.name.as_str()));
    let (title, path) = match current {
        Some(g) => (format!("{} · Poetry", g.name), g.href.as_str()),
        None => ("Poetry".to_owned(), "/poetry/"),
    };
    let total: usize = genres.iter().map(|g| g.count).sum();
    // Deduplicate without losing the order in which themes appear in this genre.
    let mut seen = BTreeSet::new();
    let themes = poems
        .iter()
        .flat_map(|poem| &poem.mood)
        .map(String::as_str)
        .filter(|&mood| seen.insert(mood))
        .collect::<Vec<_>>()
        .join(" · ");

    rsx! {
        {reader::head(&title, "A collection of original poems.", path, pkg, css, false)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("poetry")}
            main { class: "flex-1 pt-24 pb-12", "data-reader": "", tabindex: "-1",
                div { class: "poetry-index max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    {header(poems.len())}
                    nav { class: "genres", "aria-label": "Poetry genres",
                        a { href: "/poetry/", "aria-current": if current.is_none() { "page" },
                            "All poems " small { "{total}" }
                        }
                        for genre in genres {
                            a { href: "{genre.href}", "aria-current": if path == genre.href { "page" },
                                span { lang: "zh-CN", "{genre.name}" }
                                small { "{genre.count}" }
                            }
                        }
                    }
                    if !themes.is_empty() {
                        p { class: "themes", "Themes · {themes}" }
                    }
                    div { id: "poem-list", class: "grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5",
                        for poem in poems { {card(poem)} }
                    }
                    p { id: "no-poems", hidden: !poems.is_empty(),
                        if poems.is_empty() { "No poems yet." } else { "No matches. Try a shorter phrase." }
                    }
                }
            }
            {reader::footer()}
        }
    }
}

fn header(count: usize) -> Element {
    rsx! {
        header { class: "browse-header",
            h1 {
                "Poetry"
                span { id: "poem-count", class: "result-count", "aria-live": "polite", "aria-atomic": "true", "{count}" }
            }
            div { class: "controls",
                div { class: "poem-search", role: "search",
                    svg {
                        class: "w-5 h-5", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                        "stroke-width": "1.5", "stroke-linecap": "round", "stroke-linejoin": "round",
                        "aria-hidden": "true", "focusable": "false",
                        path { d: "M21 21l-5-5M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0" }
                    }
                    input {
                        id: "poem-query", r#type: "search", placeholder: "Find a title or verse",
                        "aria-label": "Find a title or verse", "aria-controls": "poem-list",
                        autocomplete: "off", "autocapitalize": "off", "spellcheck": "false",
                    }
                    button { "type": "button", hidden: true, "aria-label": "Clear search",
                        svg { width: "18", height: "18", "viewBox": "0 0 20 20", "fill": "none", "aria-hidden": "true",
                            path { d: "M5 5l10 10M15 5 5 15", "stroke": "currentColor", "stroke-width": "1.8", "stroke-linecap": "round" }
                        }
                    }
                }
            }
            svg { class: "illustration", "viewBox": "0 0 244 144", "fill": "none",
                "aria-hidden": "true", "focusable": "false", dangerous_inner_html: ART }
        }
    }
}

fn card(poem: &Poem) -> Element {
    let date = when(poem);
    let published = date.format("%Y-%m-%d").to_string();
    let displayed = date.format("%b %-d, %Y").to_string();
    let lang = if poem.genre == "英文诗" {
        "en"
    } else {
        "zh-CN"
    };
    let description = poem.description.trim();
    let intro = if description.is_empty() || description == poem.title.trim() {
        poem.excerpt.as_deref().unwrap_or_default()
    } else {
        poem.description.as_str()
    };
    let themes = poem.mood[..poem.mood.len().min(2)].join(" · ");
    rsx! {
        a { href: href(poem), class: if poem.pin { "poem pinned" } else { "poem" },
            if poem.pin {
                svg { class: "landscape", "viewBox": "0 0 260 120", "preserveAspectRatio": "xMaxYMax meet",
                    "fill": "none", "aria-hidden": "true",
                    circle { "cx": "190", "cy": "31", "r": "19", "fill": "#f999a7", "opacity": ".55" }
                    path { d: "M0 120Q60 104 94 72T152 65Q180 93 206 65T260 18V120", "fill": "#bc9fde", "opacity": ".34" }
                    path { d: "M0 120Q37 117 71 104T134 82Q160 60 195 82T260 57V120", "fill": "#9fa5dc", "opacity": ".4" }
                    path { d: "M85 120Q140 107 175 91T214 92Q225 101 260 80V120", "fill": "#9882c3", "opacity": ".42" }
                    path { d: "M119 40q6-2 10 3 3-7 10-7m-9-7q4-2 8 1 2-5 7-5", "stroke": "#865889", "stroke-linecap": "round", "stroke-width": "1.4" }
                }
            }
            div { class: "poem-meta",
                if poem.pin {
                    span { class: "pin",
                        svg { "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor", "stroke-width": "1.5",
                            "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true", "focusable": "false",
                            path { d: "m15 3 6 6-2 1-3 3-1 4-1 1-8-8 1-1 4-1 3-3zM10 14l-6 6" }
                        }
                        "Pinned"
                    }
                }
                time { datetime: published, "{displayed}" }
                span { class: "genre", lang: "zh-CN", "{poem.genre}" }
            }
            h2 { lang, "{poem.title}" }
            if !intro.is_empty() {
                p { lang, "{intro}" }
            }
            if !themes.is_empty() {
                small { "{themes}" }
            }
        }
    }
}
