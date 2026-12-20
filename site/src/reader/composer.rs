//! The same controls stay mounted while the mobile editor is open.
use dioxus::prelude::*;

pub fn view() -> Element {
    rsx! {
        div { id: "comment-composer", "data-composer": "", hidden: true,
            button { id: "comment-open", class: "comment-open-editor", "type": "button",
                "aria-haspopup": "dialog", "aria-controls": "comment-sheet", "Open editor"
            }
            div { id: "comment-dock",
                div { id: "comment-box", class: "wl-comment", "data-comment-editor": "",
                    div { id: "comment-profile", class: "wl-login-info", hidden: true,
                        div { class: "comment-account",
                            img { id: "comment-photo", class: "wl-avatar", alt: "", "referrerpolicy": "no-referrer", hidden: true }
                            button { id: "comment-sign-out", "type": "button", title: "Sign out", "aria-label": "Sign out",
                                span { "Sign out" }
                                svg { width: "14", height: "14", "viewBox": "0 0 16 16", "aria-hidden": "true",
                                    path { d: "M5 5l6 6M11 5l-6 6", "stroke": "currentColor", "stroke-width": "1.6", "stroke-linecap": "round" }
                                }
                            }
                        }
                        span { id: "comment-name", class: "wl-login-nick" }
                        button { id: "comment-view", "type": "button", class: "comment-current-avatar",
                            "data-comment-current-avatar": "", "aria-label": "View profile picture",
                            "aria-haspopup": "dialog", "aria-controls": "comment-portrait", "View"
                        }
                    }
                    div { class: "wl-panel",
                        div { id: "comment-reply", hidden: true,
                            span { id: "comment-replying" }
                            button { id: "comment-cancel", "type": "button", "Cancel reply" }
                        }
                        textarea { id: "comment-text", class: "wl-editor", "aria-label": "Write a comment",
                            placeholder: "Write a comment…", "aria-describedby": "comment-replying comment-status" }
                        div { id: "comment-preview-body", class: "wl-preview", role: "region",
                            "aria-label": "Comment preview", hidden: true }
                        div { id: "comment-attachment", hidden: true,
                            img { id: "comment-thumbnail", alt: "Attached image" }
                            button { id: "comment-remove-image", "type": "button", "Remove image" }
                        }
                        div { class: "wl-footer",
                            div { class: "wl-actions",
                                a { href: "https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax", target: "_blank",
                                    rel: "noopener noreferrer", "aria-label": "Markdown help", title: "Markdown help",
                                    svg { width: "18", height: "18", "viewBox": "0 0 20 20", "fill": "none", "aria-hidden": "true",
                                        rect { x: "1", y: "5", width: "18", height: "10", "rx": "1", "stroke": "currentColor", "stroke-width": "1.7" }
                                        path { d: "M4 13V7.5l3 3 3-3V13M15 7v5m-2.5-2 2.5 2.5 2.5-2.5", "stroke": "currentColor", "stroke-width": "1.7" }
                                    }
                                }
                                input { id: "comment-image", "type": "file", accept: "image/png,image/jpeg,image/webp",
                                    "aria-label": "Choose an image", hidden: true }
                                button { id: "comment-attach", class: "wl-action", "type": "button",
                                    title: "Upload an image", "aria-label": "Upload an image",
                                    svg { width: "21", height: "21", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                                        "stroke-width": "1.8", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true",
                                        rect { x: "2", y: "3", width: "20", height: "18", "rx": "3" }
                                        circle { "cx": "8", "cy": "8.5", "r": "1.5" }
                                        path { d: "M3 18l5-5 5 5m-2-2 5-5 5 5" }
                                    }
                                }
                                button { id: "comment-preview", class: "wl-action", "type": "button",
                                    title: "Preview", "aria-label": "Preview", "aria-pressed": "false", "aria-controls": "comment-preview-body",
                                    svg { width: "21", height: "21", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                                        "stroke-width": "1.8", "stroke-linecap": "round", "aria-hidden": "true",
                                        path { d: "M11 21H7a5 5 0 0 1-5-5V7a5 5 0 0 1 5-5h9a5 5 0 0 1 5 5v5m-6 3 6 6" }
                                        circle { "cx": "11", "cy": "11", "r": "5.5" }
                                    }
                                }
                            }
                            div { class: "comment-submit",
                                span { id: "comment-words", class: "wl-text-number", "0 words" }
                                button { id: "comment-send", class: "wl-btn", "type": "button",
                                    "aria-keyshortcuts": "Control+Enter Meta+Enter", "Sign in" }
                            }
                        }
                        p { id: "comment-status", role: "status" }
                        a { id: "composer-fallback", hidden: true, "Open the original discussion" }
                    }
                }
            }
            dialog { id: "comment-sheet", class: "comment-editor-sheet", "aria-labelledby": "comment-heading",
                div { class: "comment-sheet-header",
                    strong { id: "comment-heading", "Write a comment" }
                    button { id: "comment-done", class: "comment-sheet-done", "type": "button", "Done" }
                }
            }
            dialog { id: "comment-portrait", class: "comment-avatar-dialog", "aria-labelledby": "comment-photo-label",
                div { class: "comment-dialog-header",
                    strong { id: "comment-photo-label", "Profile picture" }
                    button { id: "comment-close", class: "comment-dialog-close", "type": "button", "Close" }
                }
                img { id: "comment-full-photo", alt: "", "referrerpolicy": "no-referrer" }
            }
        }
    }
}
