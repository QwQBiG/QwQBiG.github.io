use super::{Work, Year};
use chrono::SecondsFormat;
use dioxus::prelude::*;

const PREVIEW: usize = 3;

pub(super) fn panel(year: &Year) -> Element {
    let (poems, notes): (Vec<_>, Vec<_>) = year.works.iter().partition(|w| w.poem);
    let n = year.number;
    rsx! {
        section { class: "year-panel", "data-year-panel": "{n}", id: "year-{n}", tabindex: "-1", "aria-label": "Works from {n}",
            h2 { "Works from {n}" }
            if !notes.is_empty() { {list(&notes, false)} }
            if !poems.is_empty() { {list(&poems, notes.is_empty())} }
        }
    }
}

fn list(works: &[&Work], feature: bool) -> Element {
    let first = works[0];
    let (label, noun) = if first.poem {
        ("Poems", "poem")
    } else {
        ("Notes", "note")
    };
    // Only quote actual verse. A description is not part of the poem.
    let verse = first
        .excerpt
        .filter(|s| *s != first.title.trim())
        .map(|s| s.lines().take(2).collect::<Vec<_>>().join("\n"));
    let featured = feature && verse.is_some();
    let class = if featured {
        "about-year-list poem-list has-verse"
    } else if first.poem {
        "about-year-list poem-list"
    } else {
        "about-year-list"
    };
    let (shown, more) = works.split_at(works.len().min(PREVIEW));
    rsx! {
        section { class, "aria-label": label,
            h3 { "{label}" small { "{works.len()}" } }
            if featured {
                figure { class: "verse", lang: "zh-CN",
                    blockquote { cite: "{first.href}", "{verse.as_deref().unwrap_or_default()}" }
                    figcaption { a { href: "{first.href}", "{first.title}" } }
                }
            }
            ul {
                for (i, entry) in shown.iter().enumerate() {
                    li {
                        {link(entry)}
                        if let Some(text) = verse.as_deref().filter(|_| !featured && i == 0) {
                            blockquote { lang: "zh-CN", cite: "{entry.href}", "{text}" }
                        }
                    }
                }
            }
            if !more.is_empty() {
                details {
                    summary { class: "plain-action",
                        span { class: "more", "Show {more.len()} more {noun}" if more.len() != 1 { "s" } }
                        span { class: "less", "Show fewer {noun}s" }
                    }
                    ul {
                        for entry in more {
                            li { {link(entry)} }
                        }
                    }
                }
            }
        }
    }
}

fn link(entry: &Work) -> Element {
    let datetime = entry
        .when
        .to_utc()
        .to_rfc3339_opts(SecondsFormat::Millis, true);
    let date = entry.when.format("%b %-d");
    rsx! {
        a { href: "{entry.href}",
            time { datetime, "{date}" }
            span { lang: "zh-CN", "{entry.title}" }
        }
    }
}
