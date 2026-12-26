//! The two personal pages share a small interaction module but only ship
//! the styles and images needed for the current document.
use dioxus::prelude::*;

macro_rules! profile_css {
    ($($file:literal),+) => {
        concat!(
            include_str!("../../../static/styles/foundation/inner-page.css"),
            include_str!("../../../static/styles/foundation/document.css"),
            include_str!("../../../static/styles/foundation/motion.css"),
            include_str!("../../../static/styles/foundation/preflight.css"),
            include_str!("../../../static/styles/foundation/document-preflight.css"),
            include_str!("../../../static/styles/foundation/document-utilities.css"),
            include_str!("../../../static/styles/components/glass.css"),
            include_str!("../../../static/styles/components/floating-nav.css"),
            $(include_str!(concat!("../../../static/styles/", $file)),)+
        )
    };
}

pub const ABOUT_CSS: &str = profile_css!(
    "components/footer.css",
    "foundation/sans.css",
    "pages/about.css"
);
pub const FRIENDS_CSS: &str = profile_css!("pages/friends.css");

const SIZES: &str = "(max-width: 700px) 52vw, (max-width: 1220px) 26vw, 310px";
const AVIF: &str = "/generated/site/about-240.avif 240w, /generated/site/about-400.avif 400w, /generated/site/about-600.avif 600w";
const WEBP: &str = "/generated/site/about-240.webp 240w, /generated/site/about-400.webp 400w, /generated/site/about-600.webp 600w";

pub fn portrait() -> Element {
    rsx! {
        picture {
            source { "srcset": AVIF, "sizes": SIZES, "type": "image/avif" }
            img { src: "/generated/site/about-600.webp", srcset: WEBP, sizes: SIZES,
                alt: "", width: "1024", height: "1536", "loading": "eager",
                "fetchpriority": "high", "decoding": "async" }
        }
    }
}

pub fn head(pkg: &str, about: bool) -> Element {
    let (name, title, description) = if about {
        (
            "about",
            "About iqwqi · Collected works",
            "Meet iqwqi and explore the computer science notes and poems on the blog, year by year.",
        )
    } else {
        (
            "friends",
            "Blogroll - QwQBiG's World",
            "Friends’ websites and details for linking to this blog.",
        )
    };
    let canonical = format!("https://iqwqi.win/{name}/");
    rsx! {
        head {
            meta { charset: "utf-8" }
            meta { name: "viewport", content: "width=device-width, initial-scale=1.0" }
            meta { name: "color-scheme", content: "only light" }
            title { "{title}" }
            meta { name: "description", content: "{description}" }
            link { rel: "canonical", href: "{canonical}" }
            link { rel: "icon", href: "/generated/site/avatar-160.webp", "type": "image/webp" }
            style { dangerous_inner_html: crate::styles::NAVIGATION }
            if about {
                meta { "property": "og:title", content: "{title}" }
                meta { "property": "og:description", content: "{description}" }
                meta { "property": "og:type", content: "website" }
                meta { "property": "og:url", content: "{canonical}" }
                meta { "property": "og:image", content: "https://iqwqi.win/generated/site/character.webp" }
                meta { name: "twitter:card", content: "summary_large_image" }
                meta { name: "twitter:title", content: "{title}" }
                meta { name: "twitter:description", content: "{description}" }
                meta { name: "twitter:image", content: "https://iqwqi.win/generated/site/character.webp" }
                for font in ["cormorant-garamond-italic-latin", "home-sans"] {
                    link { rel:"preload", "as":"font", "type":"font/woff2", "crossorigin":"anonymous", href:"/fonts/{font}.woff2" }
                }
                link { rel: "preload", "as": "image", "type": "image/avif",
                    "imagesrcset": AVIF, "imagesizes": SIZES, "fetchpriority": "high" }
            }
            link { rel: "stylesheet", href: "{pkg}/{name}.css" }
            link { rel: "preload", "as": "fetch", "type": "application/wasm", "crossorigin": "anonymous", href: "{pkg}/profile_bg.wasm" }
            script { "type": "module", src: "{pkg}/profile.js" }
        }
    }
}
