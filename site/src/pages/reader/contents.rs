use crate::markdown::Heading;
use dioxus::prelude::*;

pub(super) struct Chapter<'a> {
    heading: &'a Heading,
    sections: Vec<&'a Heading>,
}

// Long exercise lists can have a single H1 above the actual chapters.
// Only fold when at least two branches share the same depth.
pub(super) fn group(headings: &[Heading]) -> Vec<Chapter<'_>> {
    let depth = [2, 1].into_iter().find(|&d| {
        headings.len() >= 16
            && headings
                .windows(2)
                .filter(|pair| pair[0].depth == d && pair[1].depth > d)
                .nth(1)
                .is_some()
    });
    let mut chapters: Vec<Chapter<'_>> = Vec::new();
    for heading in headings {
        if let Some(chapter) = chapters.last_mut()
            && Some(chapter.heading.depth) == depth
            && heading.depth > chapter.heading.depth
        {
            chapter.sections.push(heading);
        } else {
            chapters.push(Chapter {
                heading,
                sections: Vec::new(),
            });
        }
    }
    chapters
}

fn exercise(raw: &str) -> Option<(&str, String)> {
    let (number, suffix) = raw.split_once('_')?;
    if number.len() != 2
        || !number.bytes().all(|b| b.is_ascii_digit())
        || !suffix
            .split('_')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase()))
    {
        return None;
    }
    let mut name = suffix.replace('_', " ");
    name[..1].make_ascii_uppercase();
    Some((number, name))
}

fn chapter_item(chapter: &Chapter<'_>) -> Element {
    let heading = chapter.heading;
    let grouped = !chapter.sections.is_empty();
    let exercise = grouped.then(|| exercise(&heading.text)).flatten();
    let label = exercise
        .as_ref()
        .map_or(heading.text.as_str(), |(_, name)| name);
    let prefix = exercise
        .as_ref()
        .map_or(String::new(), |(number, _)| format!("{number} "));
    let class = if exercise.is_some() {
        " toc-exercise"
    } else {
        ""
    };
    rsx! {
        li { class: if grouped { "toc-chapter" },
            a { href: "#{heading.slug}", class: "h{heading.depth}{class}",
                if let Some((number, _)) = &exercise {
                    span { class: "toc-exercise-number", "{number}" }
                }
                "{label}"
            }
            if grouped {
                details {
                    summary { "aria-label": "Subsections of {prefix}{label}" }
                    ul {
                        for section in &chapter.sections {
                            li {
                                a { href: "#{section.slug}", class: "h{section.depth}", "{section.text}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn title() -> Element {
    rsx! {
        {super::icon("M4 5h1m5 0h10M4 12h1m5 0h10M4 19h1m5 0h10")}
        "Contents"
    }
}

pub(super) fn sidebar(chapters: &[Chapter<'_>]) -> Element {
    rsx! {
        div { class: "toc", id: "article:contents", "data-toc-sidebar": "",
            div { class: "toc-title", {title()} }
            nav { "aria-label": "Table of contents", "data-article-toc": "",
                ul {
                    for chapter in chapters {
                        {chapter_item(chapter)}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_lists_stay_flat_and_long_sections_keep_the_original_links() {
        let headings: Vec<_> = (0..16)
            .map(|n| Heading {
                depth: if n == 0 {
                    1
                } else if n % 4 == 1 {
                    2
                } else {
                    3
                },
                text: format!("{n:02}_hello_world"),
                slug: format!("id-{n}"),
            })
            .collect();
        assert_eq!(group(&headings[..15]).len(), 15);
        let groups = group(&headings);
        assert_eq!(groups.len(), 5);
        assert_eq!(groups[1].sections.len(), 3);
        let html = dioxus_ssr::render_element(sidebar(&groups));
        assert!(html.contains("Subsections of 01 Hello world"));
        assert!(html.contains("href=\"#id-15\""));
        assert_eq!(html.matches("<a ").count(), 16);
        assert!(exercise("01_中文").is_none());
        assert!(exercise("01__invalid").is_none());
    }
}
