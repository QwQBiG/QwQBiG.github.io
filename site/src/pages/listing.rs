use crate::{articles::Post, content::Poem, poetry, reader};
use chrono::{DateTime, FixedOffset};
use dioxus::prelude::*;

const ART: &str = include_str!("../../posts.svg");
pub(crate) fn listed(catalog: &[Post]) -> impl Iterator<Item = &Post> {
    catalog.iter().filter(|post| !post.record.collection)
}

pub fn page(
    catalog: &[Post],
    pkg: &crate::assets::ReaderAssets,
    first: Option<(&str, String)>,
) -> Element {
    let member = |p: &Post| {
        p.record.series.iter().any(|name| {
            catalog
                .iter()
                .any(|entry| entry.record.collection && entry.record.title == *name)
        })
    };
    let posts: Vec<_> = listed(catalog).collect();
    let series = posts.iter().filter(|p| member(p)).count();
    let filters = [
        ("all", "All posts", posts.len()),
        ("single", "Standalone", posts.len() - series),
        ("series", "In series", series),
    ];
    rsx! {
        {reader::head("Computer Science","Notes on algorithms, programming languages, and systems administration.","/cs/",pkg,false)}
        body{ class: reader::SHELL,
            {crate::timer::floating_nav("cs")}
            main{class:"flex-1 pt-24 pb-12","data-reader":"",tabindex:"-1",
                div{class:"post-index max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    header{class:"browse-header",
                        h1{"Computer Science"}
                        div{class:"controls",
                            fieldset{"aria-label":"Filter posts",
                                for (value,label,count) in filters{
                                    label{
                                        input{class:"sr-only",r#type:"radio",name:"post-filter",value,checked:value=="all"}
                                        span{"{label} " small{"{count}"}}
                                    }
                                }
                            }
                        }
                        svg{class:"illustration","viewBox":"0 0 244 144", "fill":"none", "aria-hidden":"true","focusable":"false",dangerous_inner_html:ART}
                    }
                    div{class:"grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5",
                        for post in posts { {Preview::post(post).card(Some(member(post)),false)} }
                    }
                }
                if let Some((path, json)) = first {
                    script { id: "reader-first", "type": "application/json",
                        "data-path": path, dangerous_inner_html: json
                    }
                }
            }
            {reader::footer()}
        }
    }
}

pub(crate) fn search_header(
    kind: &str,
    title: &str,
    label: &str,
    count: usize,
    art: &'static str,
) -> Element {
    rsx! {
        header { class: "browse-header",
            h1 {
                "{title}"
                span { id: "{kind}-count", class: "result-count", "aria-live": "polite", "aria-atomic": "true", "{count}" }
            }
            div { class: "controls",
                div { class: "{kind}-search", role: "search",
                    svg {
                        class: "w-5 h-5", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                        "stroke-width": "1.5", "stroke-linecap": "round", "stroke-linejoin": "round",
                        "aria-hidden": "true", "focusable": "false",
                        path { d: "M21 21l-5-5M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0" }
                    }
                    input {
                        id: "{kind}-query", r#type: "search", placeholder: "{label}",
                        "aria-label": "{label}", "aria-controls": "{kind}-list",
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
                "aria-hidden": "true", "focusable": "false", dangerous_inner_html: art }
        }
    }
}

/// Shared presentation of technical posts and poems on reading lists.
pub(crate) struct Preview<'a> {
    pub path: &'a str,
    pub title: &'a str,
    pub tags: &'a [String],
    pub when: DateTime<FixedOffset>,
    pub poem: bool,
    source: Option<&'a str>,
    summary: String,
    series: Option<&'a str>,
}

impl<'a> Preview<'a> {
    pub fn post(post: &'a Post) -> Self {
        let r = &post.record;
        Self {
            path: &r.path,
            title: &r.title,
            tags: &r.tags,
            when: post.when,
            poem: false,
            source: r.source.as_deref(),
            summary: r.description.trim().to_owned(),
            series: r.series.first().map(String::as_str),
        }
    }
    pub fn poem(poem: &'a Poem) -> Self {
        let intro = poem.description.trim();
        let summary = if intro.is_empty() || intro == poem.title.trim() {
            poem.verse().unwrap_or_else(|| intro.to_owned())
        } else {
            intro.to_owned()
        };
        Self {
            path: &poem.path,
            title: &poem.title,
            tags: &poem.tags,
            when: poetry::when(poem),
            poem: true,
            source: poem.source.as_deref(),
            summary,
            series: None,
        }
    }
    pub fn card(&self, in_series: Option<bool>, distinguish: bool) -> Element {
        let tags = crate::content::display_tags(self.tags);
        let more = tags.len().saturating_sub(3);
        let kind = in_series.map(|v| if v { "series" } else { "single" });
        let displayed = self.when.format("%b %-d, %Y").to_string();
        let datetime = self.when.format("%Y-%m-%d").to_string();
        let label = if distinguish {
            let detail = if self.summary.is_empty() {
                &displayed
            } else {
                &self.summary
            };
            format!("{} — {detail}", self.title)
        } else {
            self.title.to_owned()
        };
        rsx! {
            a { href: "{self.path}", "data-source": self.source, "aria-label": "{label}", draggable: "false",
                "data-kind": kind, class: "post-preview",
                article { class: "group",
                    div { class: "post-byline",
                        time { datetime: "{datetime}", "{displayed}" }
                        if let Some(name) = self.series { " " span { "{name}" } }
                    }
                    h2 { "{self.title}" }
                    if !self.summary.is_empty() && self.summary != self.title.trim() {
                        p { "{self.summary}" }
                    }
                    if !tags.is_empty() {
                        div { class: "post-topics",
                            for label in tags.iter().take(3) { span { "{label}" } }
                            if more > 0 { small { "+{more}" } }
                        }
                    }
                }
            }
        }
    }
}
