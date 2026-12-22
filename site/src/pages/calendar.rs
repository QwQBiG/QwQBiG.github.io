//! The calendar keeps a stable six-row grid as the visitor moves through months.
//! The browser module fills dates in the visitor's time zone.
mod landscape;

use dioxus::prelude::*;

pub const CSS: &str = concat!(
    include_str!("../../../static/styles/foundation/sans.css"),
    include_str!("../../../static/styles/foundation/serif.css"),
    include_str!("../../../static/styles/foundation/inner-page.css"),
    include_str!("../../../static/styles/foundation/compact.css"),
    include_str!("../../../static/styles/foundation/motion.css"),
    include_str!("../../../static/styles/components/glass.css"),
    include_str!("../../../static/styles/components/floating-nav.css"),
    include_str!("../../../static/styles/pages/calendar.css"),
);

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// The caller escapes '<' in the JSON index for the HTML script data context.
pub fn page(pkg: &str, index: &str) -> Element {
    rsx! {
        head {
            meta { charset: "utf-8" }
            meta { name: "viewport", content: "width=device-width, initial-scale=1.0" }
            meta { name: "color-scheme", content: "only light" }
            title { "Calendar - QwQBiG's World" }
            meta { name: "description", content: "Explore posts and poems by date, or open the calendar for a daily verse." }
            link { rel: "canonical", href: "https://iqwqi.win/calendar/" }
            link { rel: "icon", href: "/generated/site/avatar-160.webp", "type": "image/webp" }
            style { dangerous_inner_html: crate::styles::NAVIGATION }
            link { rel: "stylesheet", href: "{pkg}/calendar.css" }
            link { rel: "preload", "as": "fetch", "type": "application/wasm", "crossorigin": "anonymous", href: "{pkg}/calendar_bg.wasm" }
            for font in ["home-sans", "home-serif-italic", "cormorant-garamond-italic-latin"] {
                link { rel: "preload", "as": "font", "type": "font/woff2", href: "/fonts/{font}.woff2", "crossorigin": "anonymous" }
            }
            script { "type": "module", src: "{pkg}/calendar.js" }
        }
        body { class: "site-page-shell gradient-bg",
            {crate::timer::floating_nav("")}
            main { class: "calendar-page",
                section { class: "calendar-card", "aria-label": "Calendar",
                    {leaf()}
                    {board()}
                    {reading()}
                    span { class: "sr-only", role: "status", "data-announce": "" }
                }
                p { class: "calendar-unavailable", role: "status",
                    noscript { "Enable JavaScript to use the calendar. " }
                    span {
                        "The calendar hasn’t loaded. "
                        a { href: "/calendar/", "Try again" }
                        ". "
                    }
                    "Browse "
                    a { href: "/cs/", "posts" }
                    " and "
                    a { href: "/poetry/", "poems" }
                    "."
                }
            }
            script { id: "calendar-index", "type": "application/json", dangerous_inner_html: index }
        }
    }
}

fn leaf() -> Element {
    rsx! {
        div { class: "leaf",
            div { class: "sheet",
                {landscape::scene()}
                time { class: "stamp", "data-stamp": "",
                    span { class: "weekday", "data-weekday": "" }
                    span { class: "number", "data-number": "" }
                    span { class: "ordinal", "data-ordinal": "" }
                }
            }
            div { class: "binding", "aria-hidden": "true", i {} i {} }
        }
    }
}

fn chevron(forward: bool) -> Element {
    rsx! {
        svg { "viewBox": "0 0 20 20", "aria-hidden": "true",
            path { d: if forward { "m7.5 4 6 6-6 6" } else { "m12.5 4-6 6 6 6" } }
        }
    }
}

fn board() -> Element {
    rsx! {
        div { class: "board",
            header {
                h1 {
                    button { "type": "button", "data-jump": "", "aria-expanded": "false", "aria-controls": "month-picker",
                        span { "data-month": "" }
                        span { "data-year": "" }
                        svg { "viewBox": "0 0 20 20", "aria-hidden": "true", path { d: "m5 8 5 5 5-5" } }
                    }
                }
                div { class: "navigation",
                    button { class: "plain-action", "type": "button", "data-prev": "", "aria-label": "Previous month", {chevron(false)} }
                    button { class: "today", "type": "button", "data-today": "", "Today" }
                    button { class: "plain-action", "type": "button", "data-next": "", "aria-label": "Next month", {chevron(true)} }
                }
            }
            div { class: "months",
                div { class: "month-view", "data-month-view": "",
                    div { class: "weekdays", "aria-hidden": "true",
                        for day in WEEKDAYS { span { "{day}" } }
                    }
                    div { class: "days", role: "group", "aria-label": "Choose a date", "data-days": "",
                        for _ in 0..42 {
                            button { "type": "button", tabindex: "-1",
                                span {}
                                i { class: "markers", "aria-hidden": "true" }
                            }
                        }
                    }
                }
                {picker()}
            }
            div { class: "legend",
                span { class: "post", "Post" }
                span { class: "poem", "Poem" }
                span { class: "history", "Past years" }
                button { "type": "button", class: "plain-action", "data-latest": "", title: "Jump to the latest publication",
                    span { "Latest" }
                    svg { "viewBox": "0 0 20 20", "aria-hidden": "true", path { d: "M4 10h12m-5-5 5 5-5 5" } }
                }
            }
        }
    }
}

fn picker() -> Element {
    rsx! {
        div { id: "month-picker", hidden: true,
            div { class: "year-controls",
                button { "type": "button", class: "plain-action", "data-prev-year": "", "aria-label": "Previous year", {chevron(false)} }
                input { "inputmode": "numeric", "maxlength": "4", autocomplete: "off", "aria-label": "Year", "data-year-input": "" }
                button { "type": "button", class: "plain-action", "data-next-year": "", "aria-label": "Next year", {chevron(true)} }
            }
            div { class: "choices",
                for (value, month) in (1..).zip(MONTHS) {
                    button { "type": "button", "data-choice": "{value}", "{month}" }
                }
            }
        }
    }
}

fn reading() -> Element {
    rsx! {
        section { class: "reading", "aria-label": "Reading for this date",
            svg { class: "book", "viewBox": "0 0 24 24", "aria-hidden": "true",
                path { d: "M12 6C9 4 5.5 4 2 5v14c3.5-1 7-1 10 1 3-2 6.5-2 10-1V5c-3.5-1-7-1-10 1v14M17 4.3V12l-1.5-1-1.5 1V5" }
            }
            div { class: "works", "data-works": "" }
            div { class: "pager", "data-pager": "", hidden: true,
                button { "type": "button", class: "plain-action", "data-older": "", "aria-label": "Previous work", {chevron(false)} }
                span { "data-position": "" }
                button { "type": "button", class: "plain-action", "data-newer": "", "aria-label": "Next work", {chevron(true)} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_includes_the_full_grid_and_one_inline_landscape() {
        let html = dioxus_ssr::render_element(page("/pkg", "[]"));
        assert_eq!(html.matches("class=\"markers\"").count(), 42);
        assert_eq!(html.matches("data-choice=").count(), 12);
        assert!(html.contains("data-choice=\"12\""));
        assert_eq!(html.matches("id=\"cal-tree\"").count(), 1);
        assert_eq!(html.matches("href=\"#cal-tree\"").count(), 17);
        assert!(html.contains("aria-controls=\"month-picker\""));
        assert!(html.contains("data-announce"));
        assert!(!html.contains("data-ready"));
    }

    #[test]
    fn static_shell_keeps_links_and_preserves_the_escaped_reading_index() {
        let json = r#"[{"title":"A & B \u003c/script>"}]"#;
        let html = dioxus_ssr::render_element(page("/pkg", json));
        assert!(html.contains(&format!(">{json}</script>")));
        for file in ["calendar.css", "calendar.js", "calendar_bg.wasm"] {
            assert!(html.contains(&format!("/pkg/{file}\"")));
        }
        let fallback = html.split_once("class=\"calendar-unavailable\"").unwrap().1;
        assert!(!fallback.contains("https://iqwqi.win/"));
        assert!(fallback.contains("Enable JavaScript to use the calendar."));
        for url in ["/cs/", "/calendar/", "/poetry/"] {
            assert!(fallback.contains(&format!("href=\"{url}\"")));
        }
    }
}
