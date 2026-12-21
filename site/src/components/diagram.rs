//! A fixed-size SVG is available at first paint, before any WASM runs.
use dioxus::prelude::*;

const TOOLS: [(&str, &str, &str); 4] = [
    ("zoom-out", "Zoom out", "M19 13H5v-2h14v2z"),
    (
        "reset",
        "Reset view",
        "M17.65 6.35A7.958 7.958 0 0 0 12 4c-4.42 0-7.99 3.58-7.99 8s3.57 8 7.99 8c3.73 0 6.84-2.55 7.73-6h-2.08A5.99 5.99 0 0 1 12 18c-3.31 0-6-2.69-6-6s2.69-6 6-6c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z",
    ),
    ("zoom-in", "Zoom in", "M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z"),
    (
        "fullscreen",
        "Enter full screen",
        "M7 14H5v5h5v-2H7v-3zm-2-4h2V7h3V5H5v5zm12 7h-3v2h5v-5h-2v3zM14 5v2h3v3h2V5h-5z",
    ),
];

pub fn view(src: &str, width: u32, height: u32, alt: &str) -> String {
    dioxus_ssr::render_element(rsx! {
        div { class: "mermaid-wrapper",
            div { class: "mermaid-panel",
                div { class: "code-header", lang: "en",
                    a { class: "mermaid-source", href: "{src}", title: "Open diagram", "Mermaid" }
                    div { class: "mermaid-tools", hidden: true,
                        for (action, label, icon) in TOOLS {
                            button { "type": "button", class: "mermaid-{action}", "data-diagram-action": "{action}",
                                title: "{label}", "aria-label": "{label}",
                                svg { width: "14", height: "14", "viewBox": "0 0 24 24", "aria-hidden": "true",
                                    path { fill: "currentColor", d: "{icon}" }
                                }
                            }
                        }
                    }
                }
                div { class: "mermaid-content-wrapper",
                    div { class: "mermaid-container", tabindex: "0", role: "group", "aria-label": "{alt}",
                        style: "--graph-width:{width}px;--graph-ratio:{width}/{height}",
                        img { alt: "{alt}", width: "{width}", height: "{height}", src: "{src}",
                            loading: "lazy", decoding: "async", draggable: "false" }
                    }
                }
            }
            dialog { class: "mermaid-dialog", "aria-label": "{alt}" }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagram_is_readable_and_linked_without_wasm() {
        let html = view("/fig.svg", 300, 120, "read <write>");
        assert!(html.contains("href=\"/fig.svg\""));
        assert!(html.contains("src=\"/fig.svg\""));
        assert!(html.contains("width=\"300\"") && html.contains("height=\"120\""));
        assert!(html.contains("alt=\"read &#60;write&#62;\""));
        assert_eq!(html.matches("data-diagram-action=").count(), 4);
    }
}
