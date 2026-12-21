//! Tiny Greenhouse is a standalone page. Keep its artwork, type, and motion
//! independent of the site's reading shell and floating navigation.
use dioxus::prelude::*;

pub const CSS: &str = include_str!("../../../static/styles/pages/garden.css");
const STAGE: &str = include_str!("garden/stage.svg");

// Inline styles drive SVG lighting and the rain stagger. Only the same-origin
// module and its WebAssembly fetch are needed to run the calendar.
const POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; \
    font-src 'none'; base-uri 'none'; form-action 'none'";

pub fn page(pkg: &str) -> Element {
    rsx! {
        head {
            meta { charset: "utf-8" }
            meta { name: "viewport", content: "width=device-width, initial-scale=1" }
            meta { "http-equiv": "Content-Security-Policy", content: POLICY }
            meta { name: "color-scheme", content: "light" }
            title { "Daily Plant · Tiny Greenhouse" }
            link { rel: "canonical", href: "https://iqwqi.win/garden/" }
            link { rel: "stylesheet", href: "{pkg}/garden.css" }
            link { rel: "preload", "as": "fetch", "type": "application/wasm",
                "crossorigin": "anonymous", href: "{pkg}/garden_bg.wasm" }
            script { "type": "module", src: "{pkg}/garden.js" }
        }
        body {
            noscript {
                p { class: "noscript", "Enable JavaScript to open the greenhouse. The calendar works entirely on your device." }
            }
            div { class: "shell", id: "greenhouse-app",
                {intro()}
                {calendar()}
                main { class: "main-grid", "aria-label": "Daily plant",
                    {scene()}
                    {specimen()}
                }
                {discovery()}
                div { class: "little-corners",
                    {guestbook()}
                    {treasure()}
                }
                {windowsill()}
                footer { class: "footer",
                    p { id: "storage-note", "Your plants and visitor stamps are saved in this browser." }
                    a { class: "signature", href: "/", "← Back to the blog" }
                }
            }
        }
    }
}

fn intro() -> Element {
    rsx! {
        header { class: "topbar",
            a { class: "brand", href: "#", "aria-label": "Daily Plant, back to today",
                span { class: "brand-mark", "aria-hidden": "true",
                    svg { "width": "24", "height": "24", "viewBox": "0 0 24 24", "fill": "none",
                        path { d: "M12 20V10M12 14C5 15 3 10 4 6c5 0 8 2 8 6M12 10c0-5 4-7 8-7 1 5-2 9-8 9",
                            "stroke": "currentColor", "stroke-width": "1.4", "stroke-linecap": "round", "stroke-linejoin": "round" }
                    }
                }
                span {
                    span { class: "brand-title", "Daily Plant" }
                    span { class: "brand-sub", style: "display:block", "TINY GREENHOUSE" }
                }
            }
            nav { class: "top-links", "aria-label": "Greenhouse navigation",
                a { class: "nav-scene", href: "#scene", "aria-label": "Back to the selected plant", "Plant" }
                a { class: "nav-guest", href: "#guest-title", "Visitors" }
                a { class: "nav-play", href: "#treasure-title", "Treasure hunt" }
                a { class: "sill-link", href: "#window-sill", "My windowsill " b { id: "saved-count", "0" } }
            }
        }
        div { class: "intro",
            div {
                div { class: "eyebrow", "THE WINDOWSILL COLLECTION" }
                h1 { lang: "zh-CN", "把普通日子，" br {} em { "养得有声有色。" } }
                p { lang: "zh-CN", "一扇窗，六种植物，几位偶尔路过的朋友。" br {} "挑个日子，看看它为你长出了什么。" }
            }
            div { class: "intro-doodle", "aria-hidden": "true",
                svg { "viewBox": "0 0 120 120", "fill": "none",
                    circle { "cx": "60", "cy": "60", "r": "46", "stroke": "#a69a78", "stroke-width": ".8" }
                    circle { "cx": "60", "cy": "60", "r": "40", "stroke": "#c5b996", "stroke-width": ".6", "stroke-dasharray": "2 4" }
                    path { d: "M52 93Q74 62 62 29", "stroke": "#75845d", "stroke-width": "2", "stroke-linecap": "round" }
                    path { d: "M63 77Q41 77 36 59Q57 56 63 77Z", "fill": "#99ab79" }
                    path { d: "M66 61Q86 61 88 43Q68 42 66 61Z", "fill": "#647f58" }
                    path { d: "M65 47Q46 46 45 30Q61 29 65 47Z", "fill": "#b4bf8c" }
                    path { d: "m41 63 20 12m9-17 13-10M49 34l14 11", "stroke": "#e5e6c4", "stroke-width": "1" }
                    circle { "cx": "47", "cy": "89", "r": "2", "fill": "#b78e65" }
                    circle { "cx": "78", "cy": "80", "r": "1.5", "fill": "#b78e65" }
                }
                span { class: "local-note", lang: "zh-CN", "一点日光，" br {} "一点慢慢生长的时间。" }
            }
        }
    }
}

fn calendar() -> Element {
    rsx! {
        div { class: "date-bar",
            div { class: "date-group",
                span { class: "date-label", "Choose a date" }
                button { class: "date-nav", id: "previous-day", "type": "button", "aria-label": "Previous day", "←" }
                label {
                    span { class: "date-label", style: "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)", "Plant date" }
                    input { class: "date-input", id: "plant-date", "type": "date", "min": "0001-01-01", "max": "9999-12-31", "aria-label": "Plant date" }
                }
                button { class: "date-nav", id: "next-day", "type": "button", "aria-label": "Next day", "→" }
                button { class: "text-button", id: "today-button", "type": "button", "Today" }
            }
            span { class: "day-label", id: "day-label" }
        }
    }
}

fn scene() -> Element {
    rsx! {
        section { class: "scene", id: "scene", tabindex: "-1", "aria-label": "Plant in the greenhouse",
            svg { "xmlns": "http://www.w3.org/2000/svg", "viewBox": "0 0 720 520", "preserveAspectRatio": "none",
                "width": "720", "height": "520", class: "glass-lines greenhouse-stage", "aria-hidden": "true",
                "fill": "none", dangerous_inner_html: STAGE }
            div { class: "weather-layer", "aria-hidden": "true",
                for index in 0..6 {
                    i { style: "--n:{index}" }
                }
            }
            div { class: "room-stars", "aria-hidden": "true", i {} i {} i {} i {} }
            span { class: "scene-label", "One plant a day" }
            span { class: "scene-sticker", "aria-hidden": "true", "hello," br {} "little leaf." }
            span { class: "room-badge",
                i { class: "room-light", "aria-hidden": "true" }
                span { id: "room-label", "Morning light" }
            }
            span { class: "weather-badge", "Weather " b { id: "weather-label", "—" } }
            div { class: "floor-glow", "aria-hidden": "true" }
            div { class: "bench", "aria-hidden": "true" }
            button { class: "neighbor left", id: "neighbor-left", "type": "button", "aria-label": "See the previous day’s plant",
                span { id: "neighbor-left-art" }
                span { class: "neighbor-caption", "Previous day" }
            }
            div { class: "plant-display", id: "plant-display",
                p { class: "loading-note", "Opening the greenhouse…" }
            }
            button { class: "neighbor right", id: "neighbor-right", "type": "button", "aria-label": "See the next day’s plant",
                span { id: "neighbor-right-art" }
                span { class: "neighbor-caption", "Next day" }
            }
            div { class: "water-drops", "aria-hidden": "true", i {} i {} i {} }
            button { class: "visitor-button", id: "visitor-button", "type": "button", "aria-label": "Greet the greenhouse visitor",
                span { id: "visitor-art" }
            }
            div { class: "scene-bottom",
                span { id: "scene-date", "ONE DATE. ONE LITTLE PLANT." }
                span { id: "scene-note", "TAKE YOUR TIME." }
            }
        }
    }
}

fn specimen() -> Element {
    rsx! {
        section { class: "specimen", id: "specimen", "aria-label": "Plant card",
            div { class: "specimen-kicker",
                span { "Field notes" }
                time { class: "specimen-date", id: "specimen-date", "—" }
                span { id: "specimen-no", "NO. 01" }
            }
            div { class: "variant", id: "variant",
                i { class: "variant-dot", "aria-hidden": "true" }
                span { id: "variant-text", "Morning green · Common" }
            }
            h2 { class: "plant-name", id: "plant-name", "—" }
            p { class: "latin-name", id: "botanical-name" }
            p { class: "plant-line", id: "plant-line", lang: "zh-CN" }
            div { class: "leaf-label", span { "Leaf count" } b { id: "leaf-value", "— / 6" } }
            div { class: "leaf-meter", id: "leaf-meter", role: "meter", "aria-label": "Leaf count",
                "aria-valuemin": "0", "aria-valuemax": "6", "aria-valuenow": "0" }
            div { class: "seed-row",
                span { "Calendar seed" }
                code { class: "seed-id", id: "seed-id", "—" }
            }
            div { class: "card-actions",
                button { "type": "button", class: "card-action", id: "water-button",
                    svg { "aria-hidden": "true", "viewBox": "0 0 18 22", "fill": "none",
                        path { d: "M9 2C7 6 3 10 3 14a6 6 0 0 0 12 0c0-4-4-8-6-12Z", "fill": "#a9cbd1", "stroke": "#789ba4", "stroke-width": "1.3" }
                        path { d: "M6 14c0 2 1 3 3 3", "stroke": "#f5ffff", "stroke-width": "1.5", "stroke-linecap": "round" }
                    }
                    " Water plant"
                }
                button { "type": "button", class: "card-action primary", id: "save-button", "aria-pressed": "false", "Save plant +" }
            }
            p { class: "care-note", "Water the plant to see its leaves move." }
        }
    }
}

fn discovery() -> Element {
    rsx! {
        div { class: "discovery-row",
            button { class: "discovery-btn", id: "wander-button", "type": "button",
                span { "aria-hidden": "true", "↝" }
                " Random day"
            }
            span { class: "discovery-divider", "aria-hidden": "true" }
            button { class: "discovery-btn", id: "moon-button", "type": "button",
                span { "aria-hidden": "true", "☾" }
                " Find a rare plant"
            }
            span { class: "discovery-divider", "aria-hidden": "true" }
            button { class: "discovery-btn", id: "night-button", "type": "button", "aria-pressed": "false",
                span { "aria-hidden": "true", "✧" }
                span { id: "night-text", "Nightfall" }
            }
        }
        p { class: "notice", id: "notice", role: "status", "aria-live": "polite", "Try watering today’s plant." }
    }
}

fn guestbook() -> Element {
    rsx! {
        section { class: "guestbook", "aria-labelledby": "guest-title",
            div {
                p { class: "guest-kicker", "POSTCARDS FROM LITTLE FRIENDS." }
                h2 { id: "guest-title", "Who’s visiting?" }
                p { class: "visitor-note", id: "visitor-note", tabindex: "-1", "Tap the visitor in the greenhouse to read its note." }
                p { class: "guest-hint", "One visitor hides in the greenhouse each day." }
            }
            div {
                div { class: "guest-stamps", id: "guest-stamps", "aria-label": "Stamps from the four greenhouse visitors" }
                p { class: "guest-progress", id: "guest-progress", "0 of 4 visitors met. Select a stamp to revisit that day." }
            }
        }
    }
}

fn treasure() -> Element {
    rsx! {
        section { class: "treasure", "aria-labelledby": "treasure-title",
            div { class: "treasure-heading",
                div { class: "eyebrow", "THREE LITTLE THINGS TO FIND" }
                h2 { id: "treasure-title", "Today’s treasure hunt" }
                p { "Explore different days to find all three." }
                span { class: "treasure-progress", id: "treasure-progress", "0 of 3 found" }
                p { "The hunt starts over when you reload this page." }
            }
            div {
                div { class: "treasure-list", id: "treasure-list" }
                p { class: "treasure-result", id: "treasure-result", role: "status", "aria-live": "polite",
                    "Pick a clue to find out where to look." }
            }
        }
    }
}

fn windowsill() -> Element {
    rsx! {
        section { class: "sill", id: "window-sill", "aria-labelledby": "sill-title",
            div { class: "sill-heading",
                div {
                    p { class: "section-kicker", "MY LITTLE WINDOWSILL" }
                    h2 { id: "sill-title", "Your plant collection" }
                    p { id: "sill-description", "Save a plant to keep it on your windowsill." }
                }
                div { class: "sill-meta",
                    span { class: "sill-progress", id: "album-progress", "0 of 6 species collected" }
                    a { class: "return-link", href: "#scene", "aria-label": "Back to the selected plant",
                        "Back to the greenhouse"
                        svg { "viewBox": "0 0 16 16", "fill": "none", "aria-hidden": "true",
                            path { d: "M8 13V3m-4 4 4-4 4 4", "stroke": "currentColor", "stroke-width": "1.3", "stroke-linecap": "round", "stroke-linejoin": "round" }
                        }
                    }
                }
            }
            div { class: "album", id: "album" }
            div { class: "saved-dates", id: "saved-dates", "aria-label": "Saved dates" }
            p { class: "empty-note", id: "empty-note", "Your windowsill is empty. Look for mint or try finding a moonlit plant." }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_versioned_greenhouse_module_runs() {
        let html = dioxus_ssr::render_element(page("/pkg/test"));
        assert_eq!(html.matches("<script ").count(), 1);
        for asset in ["garden.css", "garden_bg.wasm", "garden.js"] {
            assert_eq!(html.matches(&format!("/pkg/test/{asset}")).count(), 1);
        }
        assert!(html.contains("wasm-unsafe-eval"));
        assert!(!html.contains("floatingNavCard"));
    }

    #[test]
    fn navigation_and_scene_are_available_before_startup() {
        let html = dioxus_ssr::render_element(page("/pkg/test"));
        for id in ["scene", "guest-title", "treasure-title", "window-sill"] {
            assert!(html.contains(&format!("href=\"#{id}\"")));
            assert_eq!(html.matches(&format!("id=\"{id}\"")).count(), 1);
        }
        assert!(html.contains(r#"href="/""#));
        assert!(html.contains(r#"min="0001-01-01""#));
        assert!(html.contains(r#"max="9999-12-31""#));
        assert!(html.contains("class=\"stage-night-sky\""));
        assert_eq!(html.matches("--n:").count(), 6);
    }
}
