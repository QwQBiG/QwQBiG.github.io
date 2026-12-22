//! A separate entry with no shared fonts, images or reader modules to warm the cache.
use dioxus::prelude::*;

pub(crate) const PATH: &str = "/diagnostics/";

pub(crate) fn page(pkg: &str) -> anyhow::Result<Element> {
    let css = crate::styles::compact(
        "diagnostics.css",
        include_str!("../../../static/styles/pages/diagnostics.css"),
    )?;
    Ok(rsx! {
        head {
            meta { charset: "utf-8" }
            meta { name: "viewport", content: "width=device-width, initial-scale=1" }
            meta { name: "robots", content: "noindex,nofollow" }
            title { "Speed check · QwQBiG’s World" }
            link { rel: "icon", href: "data:," }
            link { rel: "preload", "as": "fetch", "type": "application/wasm", "crossorigin": "anonymous", href: "{pkg}/diagnostics_bg.wasm" }
            script { "type": "module", src: "{pkg}/diagnostics.js" }
            style { dangerous_inner_html: css }
        }
        body {
            main { id: "panel",
                header {
                    span { class: "brand", "iqwqi.win" }
                    svg { view_box: "0 0 112 32", width: 112, height: 32, "aria-hidden": "true",
                        path { d: "M2 19H25Q29 19 31 14L33 10Q35 5 38 14L42 25Q45 34 48 23L54 6Q57 -3 60 8L64 20Q67 28 70 20L72 15Q74 10 77 15L79 18Q80 19 84 19H107", fill: "none", stroke: "currentColor", stroke_width: "2.5", stroke_linecap: "round" }
                        circle { cx: "107", cy: "19", r: "4", fill: "currentColor" }
                    }
                }
                h1 { "Speed check" }
                section { id: "setup",
                    nav { class: "modes", "aria-label": "Choose a check",
                        a { id: "reading-tab", href: "#reading", "Reading" }
                        a { id: "cards-tab", href: "#cards", "Home cards" }
                    }
                    p { id: "reading-intro", "We’ll open the homepage, follow five “Next” links and load a comment thread." }
                    div { id: "card-options", hidden: true,
                        p { "Time each tap from the homepage until the destination is ready, including the transition." }
                        details {
                            summary { id: "selection", "Choose cards" }
                            div { class: "presets",
                                button { id: "core", "Default" }
                                button { id: "all", "All" }
                                button { id: "none", "Clear" }
                            }
                            div { id: "choices" }
                        }
                        p { class: "hint", "The gallery loads photos. Music preloading is off for this check." }
                    }
                    fieldset {
                        legend { "Which network are you using?" }
                        div { class: "networks",
                            for (id, name) in [("wifi","Wi-Fi"), ("cell","5G")] {
                                label {
                                    input { id, "type": "radio", name: "network", value: name, checked: id == "wifi" }
                                    span { "{name}" }
                                }
                            }
                        }
                    }
                    label { class: "option proxy",
                        input { id: "proxy", "type": "checkbox" }
                        "Using a proxy"
                    }
                    button { id: "start", class: "primary", disabled: true, "Start check" }
                    p { class: "small", id: "note", role: "status", "Loading the check… If it doesn’t start, reload this page." }
                    aside {
                        strong { "Comparing networks?" }
                        p { "Start each run in a fresh private session. Close all private tabs between runs to avoid reusing cached files." }
                    }
                }
                section { id: "results", hidden: true,
                    h2 { id: "outcome", tabindex: "-1" }
                    div { id: "scores",
                        for (id, name) in [("first-byte", "First byte"), ("home-ready", "Module ready"), ("median", "Median switch")] {
                            div { class: "score", span { id: "{id}-label", "{name}" } strong { id, "—" } }
                        }
                    }
                    div { id: "switches",
                        h3 { id: "chart-title", "Article switches" }
                        ol { id: "times" }
                    }
                    button { id: "copy", class: "primary", "Copy report" }
                    p { id: "copy-status", role: "status", class: "small", "Your results stay in this tab." }
                    details { id: "details",
                        summary { "Full report" }
                        textarea { id: "report", "aria-label": "Full report", readonly: true, rows: 12 }
                    }
                    button { id: "reset", "New check" }
                }
                footer { "Reports include timings and your selections. No device model is recorded." }
            }
            div { id: "stage", hidden: true,
                div { id: "screen" }
                div { class: "bar",
                    div { role: "status",
                        span { id: "step" }
                        strong { id: "phase" }
                    }
                    button { id: "stop", "Stop" }
                }
            }
        }
    })
}
