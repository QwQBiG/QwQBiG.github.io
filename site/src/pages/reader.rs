//! Static reading documents. Links and the full contents list work without WASM.
use crate::articles::{Article, Link};
use crate::cards::{
    BILIBILI_PATH, CALENDAR_PATH, GITHUB_PATH, LEETCODE_DASH_PATH, LEETCODE_PATH, SERIES_PATH,
};
use dioxus::prelude::*;

mod code;
pub(super) use code::controls as code_controls;
mod composer;
mod contents;

// Markdown and code rules precede preflight. Tailwind typography then sets
// the prose defaults before utilities and page-specific overrides.
pub const CSS: &str = concat!(
    include_str!("../../../static/styles/foundation/inner-page.css"),
    include_str!("../../../static/styles/foundation/document.css"),
    include_str!("../../../static/styles/foundation/motion.css"),
    include_str!("../../../static/styles/pages/reading/article.css"),
    include_str!("../../../static/styles/components/footer.css"),
    include_str!("../../../static/styles/pages/reading/code.css"),
    include_str!("../../../static/styles/foundation/preflight.css"),
    include_str!("../../../static/styles/foundation/document-preflight.css"),
    include_str!("../../../static/styles/pages/reading/typography.css"),
    include_str!("../../../static/styles/foundation/document-utilities.css"),
    include_str!("../../../static/styles/components/glass.css"),
    include_str!("../../../static/styles/components/floating-nav.css"),
    include_str!("../../../static/styles/pages/reading/heading.css"),
    include_str!("../../../static/styles/pages/reading/reader.css"),
);
pub const SHELL: &str = "site-page-shell min-h-[100dvh] min-h-screen flex flex-col transition-colors duration-300 gradient-bg";
pub(crate) const GLASS: &str = "glass-container relative overflow-hidden bg-white/40 backdrop-blur-xl border border-white/60 rounded-[2rem] px-4 py-8 sm:px-8 md:p-12";

pub(crate) fn head(
    title: &str,
    description: &str,
    path: &str,
    pkg: &crate::assets::ReaderAssets,
    has_code: bool,
) -> Element {
    head_with_visibility(title, description, path, pkg, has_code, false)
}

pub(crate) fn head_with_visibility(
    title: &str,
    description: &str,
    path: &str,
    pkg: &crate::assets::ReaderAssets,
    has_code: bool,
    hidden: bool,
) -> Element {
    rsx! {
        head {
            {metadata(title, description, path, hidden)}
            {base_links(has_code)}
            link { rel: "stylesheet", href: "{pkg.reading}/reading.css" }
            if path == "/search/" {
                link { rel: "preload", "as": "fetch", "type": "application/json", "crossorigin": "anonymous", href: "/posts.json" }
                link { rel: "preload", "as": "fetch", "type": "application/wasm", "crossorigin": "anonymous", href: "{pkg.search}/search_bg.wasm" }
                script { id: "search-module", "type": "module", src: "{pkg.search}/search.js" }
            }
            link { rel: "preload", "as": "fetch", "type": "application/wasm", "crossorigin": "anonymous", href: "{pkg.reading}/reading_bg.wasm" }
            script { id: "reader-module", "type": "module", src: "{pkg.reading}/reading.js",
                "data-search": "{pkg.search}", "data-comments": "{pkg.comments}", "data-revision": "{pkg.revision}"
            }
        }
    }
}

fn base_links(has_code: bool) -> Element {
    rsx! {
        link { rel: "icon", href: "/generated/site/avatar-160.webp", "type": "image/webp" }
        style { dangerous_inner_html: crate::styles::NAVIGATION }
        if has_code {
            // Let narrow screens receive the inline reader styles and text
            // before competing for both optional font weights. The same
            // @font-face rules still load the weights actually used.
            for weight in ["400", "700"] {
                link { rel: "preload", "as": "font", "type": "font/woff2", "crossorigin": "anonymous",
                    media: "(min-width: 924px)", href: "/fonts/jetbrains-mono-latin-{weight}-normal.woff2"
                }
            }
        }
    }
}

fn metadata(title: &str, description: &str, path: &str, hidden: bool) -> Element {
    let name = format!("{title} - QwQBiG's World");
    let description = if description.is_empty() {
        "Computer science notes by QwQBiG."
    } else {
        description
    };
    let canonical = format!("https://iqwqi.win{path}");
    rsx! {
        meta { charset: "utf-8" }
        meta { name: "viewport", content: "width=device-width, initial-scale=1.0" }
        meta { name: "color-scheme", content: "only light" }
        title { "{name}" }
        meta { name: "description", content: "{description}" }
        if hidden {
            meta { name: "robots", content: "noindex, nofollow" }
        }
        link { rel: "canonical", href: "{canonical}" }
        meta { "property": "og:title", content: "{name}" }
        meta { "property": "og:description", content: "{description}" }
        meta { "property": "og:type", content: if path.contains("/posts/") { "article" } else { "website" } }
        meta { "property": "og:url", content: "{canonical}" }
        meta { "property": "og:image", content: "https://iqwqi.win/ZhenXun.png" }
        meta { name: "twitter:card", content: "summary_large_image" }
        meta { name: "twitter:title", content: "{name}" }
        meta { name: "twitter:description", content: "{description}" }
        meta { name: "twitter:image", content: "https://iqwqi.win/ZhenXun.png" }
    }
}

pub(crate) fn discussion(path: &str) -> Element {
    rsx! {
        div { class: "{GLASS} mt-8",
            div { id: "waline", "data-path": "{path}",
                {composer::view()}
                div { "data-discussion": "" }
                noscript { "Enable JavaScript to load comments." }
                a { "data-discussion-fallback": "", href: "{path}", "Reload to view comments" }
            }
        }
    }
}

/// A direct visit needs a complete reader. Swaps reuse the one already running.
pub struct Runtime<'a> {
    pub css: &'a str,
    pub module: &'a str,
}

pub struct Successor<'a> {
    pub path: &'a str,
    pub json: String,
    pub following: Option<&'a str>,
}

pub fn page(
    post: &Article,
    pkg: &crate::assets::ReaderAssets,
    runtime: &Runtime<'_>,
    next: Option<Successor<'_>>,
) -> Element {
    rsx! {
        head {
            {metadata(&post.title, &post.description, &post.path, post.hidden)}
            {base_links(post.content.html.contains("<pre"))}
            style { dangerous_inner_html: runtime.css }
        }
        body { class: SHELL,
            {crate::timer::floating_nav("cs")}
            {article_main(post, next.as_ref().and_then(|item| item.following))}
            {footer()}
            if let Some(next) = next {
                script { id: "reader-next", "type": "application/json",
                    "data-path": next.path,
                    dangerous_inner_html: next.json
                }
            }
            script { id: "reader-module", "type": "module",
                "data-search": "{pkg.search}", "data-comments": "{pkg.comments}", "data-revision": "{pkg.revision}",
                dangerous_inner_html: runtime.module
            }
        }
    }
}

pub fn fragment(
    post: &Article,
    pkg: &crate::assets::ReaderAssets,
    following: Option<&str>,
) -> Element {
    rsx! {
        head {
            {metadata(&post.title, &post.description, &post.path, post.hidden)}
            meta { id: "reader-module", "data-revision": "{pkg.revision}" }
        }
        body { {article_main(post, following)} }
    }
}

fn article_main(post: &Article, following: Option<&str>) -> Element {
    let chapters = contents::group(&post.content.headings);
    let has_code = post.content.html.contains("<pre");
    rsx! {
        main { class: "flex-1 py-12", "data-reader": "", tabindex: "-1",
            div { class: "max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                div { class: "grid grid-cols-1 lg:grid-cols-12 gap-8",
                    article { class: "min-w-0 lg:col-span-9",
                        div { class: GLASS,
                            {header(post)}
                            if !chapters.is_empty() {
                                details { class: "toc article-mobile-toc lg:hidden", "data-mobile-toc": "",
                                    summary { class: "toc-title", {contents::title()} }
                                    a { href: "#article:contents", "data-toc-fallback": "", "View full table of contents" }
                                }
                            }
                            div { lang: "zh-CN", class: "prose prose-lg max-w-none", dangerous_inner_html: post.content.html.clone() }
                            if post.collection && !post.entries.is_empty() {
                                {collection(&post.entries)}
                            } else if let Some(index) = post.current {
                                {adjacent(index, &post.entries, following)}
                            }
                        }
                        {discussion(&post.path)}
                    }
                    aside { class: "lg:col-span-3",
                        div { class: "article-sidebar sticky top-24 space-y-6",
                            if !chapters.is_empty() {
                                {contents::sidebar(&chapters)}
                            }
                            if !post.collection && !post.entries.is_empty() {
                                {series_navigation(post)}
                            }
                        }
                    }
                }
            }
            if has_code {
                {code::controls()}
            }
        }
    }
}

fn icon(d: &str) -> Element {
    rsx! {
        svg { class: "w-4 h-4", "fill": "none", "stroke": "currentColor", "viewBox": "0 0 24 24", "aria-hidden": "true",
            path { "stroke-linecap": "round", "stroke-linejoin": "round", "stroke-width": "2", d: "{d}" }
        }
    }
}

// Give paired identifiers a natural break without inserting a character
// into the title readers copy, the page metadata or its fragment ID.
fn post_title(title: &str) -> Element {
    rsx! {
        for (i, part) in title.split_inclusive('/').enumerate() {
            if i > 0 {
                wbr {}
            }
            "{part}"
        }
    }
}

fn header(post: &Article) -> Element {
    let total = post.entries.len();
    rsx! {
        header { class: "article-heading",
            if !post.collection && !post.series.is_empty() {
                span { class: "article-flight", "aria-hidden": "true" }
                div { class: "article-series flex flex-wrap gap-2",
                    for series in &post.series {
                        a { href: "{series.href}", class: "inline-flex items-center gap-1 px-3 py-1 text-sm font-medium rounded-full transition-colors",
                            "data-source": series.source.as_deref(),
                            {icon(SERIES_PATH)}
                            "{series.title}"
                            if let Some(i) = post.current.filter(|_| post.series.len() == 1 && total > 1) {
                                span { class: "series-position",
                                    span { class: "sr-only", "Post {i+1} of {total}" }
                                    span { "aria-hidden": "true", "{i+1} / {total}" }
                                }
                            }
                        }
                    }
                }
            }
            h1 { id: post.content.title_id.as_deref(), lang: "zh-CN",
                class: "font-sans font-bold text-3xl md:text-4xl leading-tight",
                {post_title(&post.title)}
            }
            div { class: "article-meta flex flex-wrap items-center text-sm text-text-secondary",
                span { class: "flex items-center gap-1.5",
                    {icon(CALENDAR_PATH)}
                    time { datetime: "{post.datetime}", "{post.displayed}" }
                }
                if !post.tags.is_empty() {
                    div { class: "flex flex-wrap gap-2",
                        for (label, href) in &post.tags {
                            if let Some(url) = href {
                                a { href: "{url}", "#{label}" }
                            } else {
                                span { "#{label}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn collection(entries: &[Link]) -> Element {
    rsx! {
        div { class: "mt-12 pt-8 border-t border-border-color",
            h2 { class: "text-2xl font-bold text-text-primary mb-6", "Posts in this series" }
            div { class: "space-y-4",
                for (i, entry) in entries.iter().enumerate() {
                    a { href: "{entry.href}", class: "group flex items-center gap-2 sm:gap-4 p-4 bg-bg-secondary rounded-xl border border-border-color hover:border-primary/30 transition-all",
                        "data-source": entry.source.as_deref(),
                        span { class: "flex-shrink-0 w-8 h-8 rounded-lg bg-primary/10 flex items-center justify-center text-primary font-bold text-sm", "{i+1}" }
                        div { class: "flex-1 min-w-0",
                            h3 { class: "font-medium text-text-primary group-hover:text-primary transition-colors max-sm:text-balance max-sm:[overflow-wrap:anywhere] sm:line-clamp-1",
                                {post_title(&entry.title)}
                            }
                            if !entry.description.is_empty() {
                                p { class: "text-sm text-text-secondary line-clamp-1 mt-1", "{entry.description}" }
                            }
                        }
                        svg { class: "w-5 h-5 text-text-muted group-hover:text-primary transition-colors", "fill": "none", "stroke": "currentColor", "viewBox": "0 0 24 24", "aria-hidden": "true",
                            path { "stroke-linecap": "round", "stroke-linejoin": "round", "stroke-width": "2", d: "M9 5l7 7-7 7" }
                        }
                    }
                }
            }
        }
    }
}

fn adjacent(index: usize, entries: &[Link], following: Option<&str>) -> Element {
    let previous = index.checked_sub(1).and_then(|i| entries.get(i));
    let next = entries.get(index + 1);
    if previous.is_none() && next.is_none() {
        return rsx! {};
    }
    rsx! {
        nav { "data-post-navigation": "", "aria-label": "Adjacent posts in this series", class: "mt-12 pt-8 border-t border-border-color",
            div { class: "grid grid-cols-1 md:grid-cols-2 gap-4",
                for (rel, entry) in [("prev",previous), ("next",next)] {
                    if let Some(link) = entry {
                        a { href: "{link.href}", rel: "{rel}", class: "group bg-bg-secondary rounded-xl border border-border-color hover:border-primary/30 transition-all",
                            "data-following": following.filter(|_| rel == "next"),
                            "data-source": link.source.as_deref(),
                            span { class: "post-direction",
                                if rel == "prev" {
                                    span { "aria-hidden": "true", "←" }
                                    "Previous post"
                                } else {
                                    "Next post"
                                    span { "aria-hidden": "true", "→" }
                                }
                            }
                            div { class: "font-medium text-text-primary group-hover:text-primary transition-colors line-clamp-2",
                                {post_title(&link.title)}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn series_navigation(post: &Article) -> Element {
    rsx! {
        nav { class: "toc series-navigation", "data-series-navigation": "", "aria-labelledby": "series-navigation-title",
            div { class: "toc-title", id: "series-navigation-title",
                {icon(SERIES_PATH)}
                "In this series"
            }
            ol {
                for (i, entry) in post.entries.iter().enumerate() {
                    li {
                        a { href: "{entry.href}", "aria-current": if post.current == Some(i) {"page"},
                            "data-source": entry.source.as_deref(),
                            span { class: "series-number", "aria-hidden": "true", "{i+1}" }
                            span { {post_title(&entry.title)} }
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn footer() -> Element {
    let socials: [(&str, &str, &[&str]); 3] = [
        ("GitHub", "https://github.com/QwQBiG", &[GITHUB_PATH]),
        (
            "Bilibili",
            "https://space.bilibili.com/3546921071282890",
            &[BILIBILI_PATH],
        ),
        (
            "LeetCode",
            "https://leetcode.cn/u/iqwqi/",
            &[LEETCODE_DASH_PATH, LEETCODE_PATH],
        ),
    ];
    let year = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
        .format("%Y")
        .to_string();
    rsx! {
        aside { id: "reader-recovery", hidden: true, "aria-label": "Page unavailable",
            p { role: "alert", "Couldn’t load this page." }
            a { id: "reader-retry", "Try again" }
            a { id: "reader-direct", target: "_self", "Open page" }
            a { id: "reader-source", target: "_blank", rel: "noopener noreferrer", "Read on GitHub" }
            button { id: "reader-dismiss", "type": "button", "aria-label": "Dismiss", "×" }
        }
        footer { class: "site-footer mt-auto bg-bg-secondary border-t border-border-color transition-colors duration-300",
            div { class: "max-w-6xl mx-auto px-4 sm:px-6 lg:px-8 py-8",
                div { class: "flex flex-col md:flex-row items-center justify-between gap-4",
                    div { class: "site-footer-copy text-center md:text-left",
                        p { class: "font-sans text-sm text-text-secondary",
                            "© {year} " span { class: "text-primary font-medium", "QwQBiG" }
                            " · Code under "
                            a { href: "/licenses/Apache-2.0.txt", class: "text-primary", "Apache 2.0" }
                        }
                        p { class: "font-sans text-xs text-text-muted mt-1", "Built with " span { class: "text-primary", "Rust" } " & " span { class: "text-primary", "Dioxus" } }
                    }
                    div { class: "site-footer-social flex items-center gap-3",
                        for (label, href, paths) in socials {
                            a { href: "{href}", target: "_blank", rel: "noopener noreferrer", class: "p-2 rounded-lg text-text-secondary hover:text-primary hover:bg-primary/10 transition-all duration-200", "aria-label": "{label}",
                                svg { class: "w-5 h-5", "fill": "currentColor", "viewBox": "0 0 24 24", "aria-hidden": "true",
                                    for d in paths {
                                        path { d: "{d}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            button { "type": "button", id: "back-to-top", class: "fixed bottom-8 right-8 p-3 rounded-full bg-primary text-white shadow-lg opacity-0 invisible transition-all duration-300 hover:bg-primary-dark hover:shadow-xl hover:-translate-y-1 z-50", "aria-label": "Back to top",
                svg { class: "w-6 h-6", "fill": "none", "stroke": "currentColor", "viewBox": "0 0 24 24", "aria-hidden": "true",
                    path { "stroke-linecap": "round", "stroke-linejoin": "round", "stroke-width": "2", d: "M5 10l7-7m0 0l7 7m-7-7v18" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_can_opt_in_before_the_reader_stylesheet_loads() {
        let html = dioxus_ssr::render_element(head(
            "Posts",
            "",
            "/cs/",
            &crate::assets::ReaderAssets::fixture(),
            false,
        ));
        let (early, _) = html.split_once("rel=\"stylesheet\"").unwrap();
        assert!(early.contains("@view-transition"));
    }

    #[test]
    fn only_wide_screens_preload_both_optional_monospace_weights() {
        let html = dioxus_ssr::render_element(head(
            "Rust",
            "",
            "/cs/posts/rust/",
            &crate::assets::ReaderAssets::fixture(),
            true,
        ));
        assert_eq!(html.matches(r#"media="(min-width: 924px)""#).count(), 2);
        for weight in ["400", "700"] {
            assert!(html.contains(&format!(
                "/fonts/jetbrains-mono-latin-{weight}-normal.woff2"
            )));
        }
    }

    #[test]
    fn unlisted_works_keep_their_canonical_url_but_opt_out_of_indexing() {
        for hidden in [false, true] {
            let html = dioxus_ssr::render_element(head_with_visibility(
                "Title",
                "",
                "/cs/posts/note/",
                &crate::assets::ReaderAssets::fixture(),
                false,
                hidden,
            ));
            assert!(html.contains("href=\"https://iqwqi.win/cs/posts/note/\""));
            assert_eq!(html.contains("name=\"robots\""), hidden);
            assert_eq!(html.contains("content=\"noindex, nofollow\""), hidden);
        }
    }

    #[test]
    fn only_the_next_link_can_carry_a_checked_following_path() {
        let entries = ["first", "second", "third"].map(|slug| Link {
            title: slug.into(),
            href: format!("/cs/posts/{slug}/"),
            source: None,
            description: String::new(),
        });
        let following = Some("/cs/posts/fourth/");
        let html = dioxus_ssr::render_element(adjacent(1, &entries, following));
        assert_eq!(html.matches("data-following=").count(), 1);
        assert!(html.split('>').any(|tag| tag.contains(r#"rel="next""#)
            && tag.contains(r#"data-following="/cs/posts/fourth/""#)));
        for (index, hint) in [(1, None), (2, following)] {
            let html = dioxus_ssr::render_element(adjacent(index, &entries, hint));
            assert!(!html.contains("data-following"));
        }
    }

    #[test]
    fn a_direct_visit_has_the_article_navigation_and_comment_path_before_wasm() {
        let entries: Vec<_> = ["one", "two", "three"]
            .map(|slug| Link {
                title: slug.into(),
                href: format!("/cs/posts/example/{slug}/"),
                source: Some(format!("cs/posts/Example/{slug}.md")),
                description: String::new(),
            })
            .into();
        let post = Article {
            title: "one < two".into(),
            description: "A small example.".into(),
            path: entries[1].href.clone(),
            datetime: "2026-04-01".into(),
            displayed: "Apr 1, 2026".into(),
            series: vec![],
            tags: vec![],
            collection: false,
            hidden: false,
            entries,
            current: Some(1),
            content: crate::markdown::render_with_title(
                "# one < two\n\n## Chapter\n\nBody text.",
                Some("one < two"),
            )
            .unwrap(),
        };
        let pkg = crate::assets::ReaderAssets::fixture();
        let runtime = Runtime {
            css: ".example{display:grid}",
            module: "runtime-test",
        };
        let html = dioxus_ssr::render_element(page(&post, &pkg, &runtime, None));
        let swap = dioxus_ssr::render_element(fragment(&post, &pkg, None));
        for doc in [&html, &swap] {
            assert!(doc.contains("data-revision="));
            assert!(doc.contains("Body text."));
            assert_eq!(doc.matches("<h1 ").count(), 1);
            assert!(doc.contains(r#"id="one--two""#));
            assert!(doc.contains("href=\"#one--two\""));
            assert!(doc.contains("rel=\"next\""));
            // Previous and next each occur in both the sidebar and the footer links.
            for slug in ["one", "three"] {
                let source = format!(r#"data-source="cs/posts/Example/{slug}.md""#);
                assert_eq!(doc.matches(&source).count(), 2);
            }
        }
        assert!(!swap.contains("<script") && !swap.contains("<style"));
        assert!(html.contains(runtime.module) && html.contains(runtime.css));
        assert!(html.contains("Body text."));
        assert!(!html.contains("one < two"));
        assert_eq!(html.matches("data-article-toc").count(), 1);
        assert!(html.contains("href=\"#article:contents\""));
        assert!(html.contains("href=\"#chapter\""));
        assert!(html.contains("rel=\"prev\""));
        assert!(html.contains("rel=\"next\""));
        assert!(html.contains("data-path=\"/cs/posts/example/two/\""));
        assert!(html.contains("href=\"/cs/posts/example/two/\""));
        assert!(!html.contains("https://iqwqi.win/cs/posts/example/two/#waline"));
        assert!(html.contains("Enable JavaScript to load comments."));
        assert!(!html.contains("/pkg/test/reading.js"));
        assert!(html.contains("data-composer"));
        assert!(html.contains("data-discussion-fallback"));
        assert!(!html.contains("comments.js") && !html.contains("comments_bg.wasm"));
        for unrelated in [
            "code-search-overlay",
            "timer.js",
            "home.js",
            "jetbrains-mono",
        ] {
            assert!(!html.contains(unrelated));
        }
    }
}
