//! One set of controls per document, shared by every code block.
use dioxus::prelude::*;

pub(crate) fn controls() -> Element {
    rsx! {
        div { class: "code-search-overlay", hidden: true, role: "search", "aria-label": "Find in code",
            div { class: "code-search-card",
                div { class: "code-search-header",
                    span { class: "code-search-title",
                        svg { width: "16", height: "16", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor", "stroke-width": "1.75", "stroke-linecap": "round", "aria-hidden": "true",
                            circle { "cx": "10.5", "cy": "10.5", "r": "6.5" }
                            path { d: "m16 16 4.5 4.5" }
                        }
                        span { class: "code-search-label", "Find in code" }
                    }
                    button { class: "code-search-close", "type": "button", "aria-label": "Close code search",
                        svg { width: "14", height: "14", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor", "stroke-width": "1.75", "stroke-linecap": "round", "aria-hidden": "true",
                            path { d: "m6 6 12 12M6 18 18 6" }
                        }
                    }
                }
                div { class: "code-search-body",
                    div { class: "code-search-input-wrapper",
                        input { "type": "text", class: "code-search-input", "aria-label": "Find in code", placeholder: "At least 2 characters", "autocapitalize": "none", "autocorrect": "off", "spellcheck": "false" }
                    }
                    div { class: "code-search-controls",
                        span { class: "code-search-count", role: "status", "0/0" }
                        div { class: "code-search-buttons",
                            for (direction, label, points) in [("prev", "Previous match", "18 15 12 9 6 15"), ("next", "Next match", "6 9 12 15 18 9")] {
                                button { class: "code-search-{direction}", "type": "button", "aria-label": "{label}",
                                    svg { width: "16", height: "16", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor", "stroke-width": "2", "aria-hidden": "true",
                                        polyline { points: "{points}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        dialog { class: "code-copy-dialog", "aria-labelledby": "manual-copy-title",
            form { method: "dialog",
                label { "for": "manual-copy-source", id: "manual-copy-title", "Copy code manually" }
                button { "Close" }
            }
            p { id: "manual-copy-hint", "Use your device’s Copy command." }
            textarea { id: "manual-copy-source", readonly: true, "wrap": "off", "aria-describedby": "manual-copy-hint" }
        }
    }
}
