use crate::cards::{NAV_LINKS, glass};
use dioxus::prelude::*;

pub const TIMER_CSS: &str = concat!(
    include_str!("../../../static/styles/foundation/sans.css"),
    include_str!("../../../static/styles/foundation/serif.css"),
    include_str!("../../../static/styles/foundation/inner-page.css"),
    include_str!("../../../static/styles/foundation/compact.css"),
    include_str!("../../../static/styles/foundation/motion.css"),
    include_str!("../../../static/styles/components/glass.css"),
    include_str!("../../../static/styles/components/floating-nav.css"),
    include_str!("../../../static/styles/pages/timer.css"),
);

pub fn page(pkg: &str, css: &str) -> Element {
    rsx! {
        head {
            meta { charset: "utf-8" }
            meta { name: "viewport", content: "width=device-width, initial-scale=1.0" }
            meta { name: "color-scheme", content: "only light" }
            title { "Timer - QwQBiG's World" }
            meta { name: "description", content: "Set a countdown or measure elapsed time in seconds or milliseconds." }
            link { rel: "canonical", href: "https://iqwqi.win/timer/" }
            link { rel: "icon", href: "/generated/site/avatar-160.webp", "type": "image/webp" }
            style { dangerous_inner_html: crate::styles::NAVIGATION }
            for font in ["home-sans", "home-serif-italic", "cormorant-garamond-italic-latin"] {
                link { rel: "preload", "as": "font", "type": "font/woff2", href: "/fonts/{font}.woff2", "crossorigin": "anonymous" }
            }
            link { rel: "preload", "as": "fetch", "type": "application/wasm", "crossorigin": "anonymous", href: "{pkg}/timer_bg.wasm" }
            script { "type": "module", src: "{pkg}/timer.js" }
            style { dangerous_inner_html: css }
        }
        body { class: "site-page-shell gradient-bg",
            {floating_nav("")}
            main { class: "timer-page",
                form {
                    class: "timer-card", "aria-labelledby": "timer-heading",
                    "data-timer": "", "data-controls": "", autocomplete: "off", inert: true,
                    {controls()}
                    div { class: "dial",
                        {dial_face()}
                        {readout()}
                    }
                    {actions()}
                }
                p { class: "timer-unavailable", role: "status",
                    noscript { "Enable JavaScript to use the timer." }
                    span {
                        "The timer hasn’t loaded. "
                        a { href: "/timer/", "Try again" }
                        "."
                    }
                }
            }
        }
    }
}

pub(crate) fn floating_nav(active: &str) -> Element {
    let links = rsx! {
        div { class: "nav-container",
            a { href: "/#home-return-motion", "data-home-return-link": "", "aria-label": "Home",
                div { class: "nav-avatar",
                    img { src: "/generated/site/avatar-160.webp", alt: "iqwqi", width: "32", height: "32" }
                }
            }
            nav { class: "nav-links", "aria-label": "Site",
                for (path, label, icon) in NAV_LINKS {
                    a {
                        href: crate::cards::nav_url(path),
                        class: if active == path { "nav-link-item plain-action is-active" } else { "nav-link-item plain-action" },
                        "aria-current": if active == path { "page" },
                        title: "{label}", "aria-label": "{label}",
                        svg {
                            "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                            "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true",
                            "stroke-width": if path == "poetry" { "1.8" } else { "2" },
                            // Paint the two pages of the Poetry icon separately, including the shared spine.
                            if path == "poetry" {
                                for stroke in icon.split_inclusive('Z') {
                                    path { d: "{stroke}" }
                                }
                            } else {
                                path { d: "{icon}" }
                            }
                        }
                    }
                }
            }
        }
    };
    rsx! {
        div { id: "floatingNavCard", {glass("floating-nav", false, false, links)} }
    }
}

fn controls() -> Element {
    let modes = [
        ("countdown", "Countdown"),
        ("stopwatch", "Stopwatch"),
        ("precision", "Precision"),
    ];
    rsx! {
        header {
            h1 { id: "timer-heading", "Timer" }
            button {
                class: "sound", "type": "button", "aria-label": "Countdown sound",
                "aria-pressed": "false", title: "Turn countdown sound on", "data-sound": "",
                svg {
                    "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                    "stroke-width": "1.6", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true",
                    path { d: "M4 9h4l5-4v14l-5-4H4z" }
                    path { class: "muted-icon", d: "m17 10 4 4m0-4-4 4" }
                    path { class: "sound-icon", d: "M16 9a4 4 0 0 1 0 6m3-9a8 8 0 0 1 0 12" }
                }
            }
        }
        div { class: "modes", role: "group", "aria-label": "Timer mode",
            for (mode, label) in modes {
                button {
                    "type": "button", "data-mode": "{mode}",
                    "aria-pressed": if mode == "countdown" { "true" } else { "false" },
                    "{label}"
                }
            }
        }
    }
}

fn dial_face() -> Element {
    rsx! {
        svg { class: "dial-face", "viewBox": "0 0 280 280", "aria-hidden": "true",
            defs {
                linearGradient {
                    id: "timer-ink", "x1": "0", "y1": "0", "x2": "1", "y2": "1", "gradientUnits": "objectBoundingBox",
                    stop { "stop-color": "var(--ink-start)" }
                    stop { offset: ".52", "stop-color": "var(--ink-end)" }
                    stop { offset: "1", "stop-color": "#78bde6" }
                }
            }
            circle { class: "track", "cx": "140", "cy": "140", "r": "131" }
            circle {
                class: "progress", "cx": "140", "cy": "140", "r": "131", "pathLength": "1",
                "stroke": "url(#timer-ink)", "transform": "rotate(-90 140 140)", "data-progress": "",
            }
            g { class: "hand",
                circle { "cx": "140", "cy": "9", "r": "5", "fill": "var(--ink-start)", "stroke": "white", "stroke-width": "2.2" }
            }
            for i in 0..60 {
                line {
                    "x1": "140", "y1": "15", "x2": "140", "y2": if i % 5 == 0 { "22" } else { "18" },
                    class: if i % 5 == 0 { "tick major" } else { "tick" },
                    "transform": format!("rotate({} 140 140)", i * 6),
                }
            }
        }
    }
}

fn readout() -> Element {
    rsx! {
        div { class: "dial-center",
            div { class: "clock-dots", "aria-hidden": "true", i {} i {} i {} }
            div { class: "digits", role: "timer", "aria-live": "off", "aria-label": "Time remaining",
                div { class: "readout",
                    span { class: "part",
                        input {
                            "aria-label": "Minutes", name: "minutes", "inputmode": "numeric",
                            "maxlength": "2", value: "25", enterkeyhint: "next",
                        }
                        span { "data-minutes": "", "25" }
                    }
                    span { class: "dial-seconds", ":"
                        span { class: "part",
                            input {
                                "aria-label": "Seconds", name: "seconds", "inputmode": "numeric",
                                "maxlength": "2", value: "00", enterkeyhint: "done",
                            }
                            span { "data-seconds": "", "00" }
                        }
                    }
                }
            }
            div { class: "caption",
                button { "type": "button", "data-edit": "",
                    svg {
                        "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                        "stroke-width": "1.8", "stroke-linejoin": "round", "aria-hidden": "true",
                        path { d: "M4 20l4.5-1L20 7.5a2.5 2.5 0 0 0-3.5-3.5L5 15.5zM14 6.5l3.5 3.5" }
                    }
                    "Set time"
                }
                span { class: "status", role: "status", "data-status": "" }
                span { role: "timer", "aria-label": "Milliseconds", "data-fraction": "", hidden: true, ".000" }
            }
        }
    }
}

fn actions() -> Element {
    rsx! {
        div { class: "actions",
            button { "type": "submit", class: "primary", "data-primary": "", disabled: true,
                svg { "viewBox": "0 0 20 20", "aria-hidden": "true", "fill": "currentColor",
                    path { class: "play-icon", d: "M5.5 3.6a.85.85 0 0 1 1.3-.72l10.1 6.4a.85.85 0 0 1 0 1.44l-10.1 6.4a.85.85 0 0 1-1.3-.72z" }
                    path { class: "pause-icon", d: "M5 3.5h3.5v13H5zm6.5 0H15v13h-3.5z" }
                }
                span { "data-action": "", "Start" }
            }
            button { "type": "button", class: "reset", "data-reset": "", disabled: true,
                svg {
                    "viewBox": "0 0 24 24", "aria-hidden": "true", "fill": "none", "stroke": "currentColor",
                    "stroke-width": "1.7", "stroke-linecap": "round", "stroke-linejoin": "round",
                    path { d: "M3 10a9 9 0 1 1 1.6 7M3 4v6h6" }
                }
                "Reset"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_dial_has_three_modes_and_an_initial_countdown() {
        let html = dioxus_ssr::render_element(page("/pkg", TIMER_CSS));
        for mode in ["countdown", "stopwatch", "precision"] {
            assert!(html.contains(&format!("data-mode=\"{mode}\"")));
        }
        assert!(html.contains("data-minutes=\"\">25"));
        assert!(html.contains("data-seconds=\"\">00"));
        assert_eq!(html.matches("class=\"tick major\"").count(), 12);
        assert_eq!(html.matches("class=\"tick\"").count(), 48);
        assert!(html.contains("pathLength=\"1\""));
    }

    #[test]
    fn navigation_remains_available_before_the_timer_can_submit() {
        let html = dioxus_ssr::render_element(page("/pkg", TIMER_CSS));
        let (shell, rest) = html.split_once("<form ").unwrap();
        assert!(shell.contains("href=\"/#home-return-motion\" data-home-return-link"));
        let (form, fallback) = rest.split_once("</form>").unwrap();
        assert!(form.split_once('>').unwrap().0.contains("inert"));
        let start = form
            .split('<')
            .find(|s| s.contains("data-primary"))
            .unwrap();
        assert!(start.contains("disabled"));
        assert!(fallback.contains("href=\"/timer/\""));
        assert!(fallback.contains("Enable JavaScript to use the timer."));
        assert!(!fallback.contains("https://iqwqi.win/"));
        assert!(html.contains("src=\"/pkg/timer.js\""));
        assert!(!html.contains("/pkg/home"));
    }
}
