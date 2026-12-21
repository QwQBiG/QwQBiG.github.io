//! The blogroll and the details readers can copy into their own link lists.
use dioxus::prelude::*;

struct Friend {
    name: &'static str,
    // HTTPS address without the scheme. Keep a blog's subdirectory in the link.
    address: &'static str,
    description: &'static str,
    monogram: &'static str,
}

const FRIENDS: &[Friend] = &[];

const NAME: &str = "iqwqi's world";
const WEBSITE: &str = "https://iqwqi.win/";
const AVATAR: &str = "https://iqwqi.win/generated/site/avatar-160.webp";
const DETAILS: [(&str, &str); 3] = [
    ("Site name", NAME),
    ("Website", WEBSITE),
    ("Avatar", AVATAR),
];

pub fn page(pkg: &str) -> Element {
    rsx! {
        {crate::profile::head(pkg, false)}
        body { class: crate::reader::SHELL,
            {crate::timer::floating_nav("friends")}
            main { class: "friends-page",
                div { class: "friends-layout",
                    section { class: "friends-collection", "aria-labelledby": "friends-title",
                        header { class: "friends-header",
                            p { class: "eyebrow", "FRIENDS" }
                            h1 { id: "friends-title", "Blogroll" }
                        }
                        div { class: "collection-heading",
                            span { "Friends’ sites" }
                            span { class: "collection-rule", "aria-hidden": "true" }
                        }
                        {list(FRIENDS)}
                    }
                    {site_card()}
                }
            }
        }
    }
}

fn list(friends: &[Friend]) -> Element {
    rsx! {
        div { class: "friends-list",
            for site in friends {
                a {
                    class: "friend-card", href: "https://{site.address}",
                    target: "_blank", rel: "noopener noreferrer",
                    "aria-label": "Visit {site.name} (opens in a new tab)",
                    span { class: "friend-monogram", "aria-hidden": "true", "{site.monogram}" }
                    div { class: "friend-info",
                        div { class: "friend-title", h2 { "{site.name}" } }
                        p { class: "friend-description", "{site.description}" }
                        span { class: "friend-domain", {site.address.split('/').next().unwrap_or_default()} }
                    }
                    span { class: "external-arrow", "aria-hidden": "true",
                        svg { "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                            "stroke-width": "1.7", "stroke-linecap": "round", "stroke-linejoin": "round",
                            path { d: "M7 17 17 7M7 7h10v10" }
                        }
                    }
                }
            }
            if friends.is_empty() {
                p { class: "empty-message", "No sites listed yet." }
            }
        }
    }
}

fn site_card() -> Element {
    let text = DETAILS
        .map(|(label, value)| format!("{label}: {value}"))
        .join("\n");
    rsx! {
        aside { class: "site-card", "aria-labelledby": "site-card-title",
            p { class: "site-card-label", "Link to this blog" }
            div { class: "site-identity",
                img { class: "site-avatar", src: "/generated/site/avatar-160.webp", alt: "iqwqi’s avatar",
                    width: "56", height: "56", "decoding": "async" }
                div {
                    h2 { id: "site-card-title", "{NAME}" }
                    a { class: "site-address", href: "{WEBSITE}", "iqwqi.win" }
                }
            }
            button { "type": "button", disabled: true, class: "copy-button", "data-copy-site": "", "data-copy-text": "{text}",
                svg { "aria-hidden": "true", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                    "stroke-width": "1.7", "stroke-linecap": "round", "stroke-linejoin": "round",
                    rect { x: "8", y: "8", width: "12", height: "12", rx: "2" }
                    path { d: "M16 8V4a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h4" }
                }
                span { "data-copy-label": "", "Copy site details" }
            }
            p { class: "copy-status", "data-copy-status": "", role: "status", "aria-live": "polite" }
            details { class: "site-details", "data-site-details": "",
                summary {
                    span { "Site details" }
                    svg { "aria-hidden": "true", "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor",
                        "stroke-width": "1.7", "stroke-linecap": "round", "stroke-linejoin": "round",
                        path { d: "m7 10 5 5 5-5" }
                    }
                }
                dl {
                    for (label, value) in DETAILS {
                        div { dt { "{label}" } dd { "{value}" } }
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
    fn blogroll_keeps_links_and_empty_state_distinct() {
        let empty = dioxus_ssr::render_element(list(&[]));
        assert!(empty.contains("No sites listed yet."));
        assert!(!empty.contains("friend-card"));
        let populated = dioxus_ssr::render_element(list(&[Friend {
            name: "Gallery",
            address: "iqwqi.win/gallery/",
            description: "Photos & notes",
            monogram: "G",
        }]));
        assert!(populated.contains(r#"href="https://iqwqi.win/gallery/""#));
        assert!(populated.contains(r#"class="friend-domain">iqwqi.win</span>"#));
        assert!(populated.contains(r#"rel="noopener noreferrer""#));
        assert!(!populated.contains("empty-message"));
    }

    #[test]
    fn copy_and_native_disclosure_use_the_public_site() {
        let html = dioxus_ssr::render_element(page("/pkg/test"));
        assert!(html.contains(r#"data-copy-text="Site name: iqwqi"#));
        assert!(html.contains(&format!("\nWebsite: {WEBSITE}\nAvatar: {AVATAR}")));
        assert!(html.contains("disabled"));
        assert!(html.contains("<details"));
        assert!(html.contains(&format!("<dd>{AVATAR}</dd>")));
    }
}
