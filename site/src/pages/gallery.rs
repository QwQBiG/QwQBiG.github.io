use dioxus::prelude::*;
use std::fmt::Write;

pub const CSS: &str = concat!(
    include_str!("../../../static/styles/foundation/inner-page.css"),
    include_str!("../../../static/styles/foundation/compact.css"),
    include_str!("../../../static/styles/foundation/motion.css"),
    include_str!("../../../static/styles/components/glass.css"),
    include_str!("../../../static/styles/components/floating-nav.css"),
    include_str!("../../../static/styles/pages/gallery/shell.css"),
    include_str!("../../../static/styles/components/tilt.css"),
    include_str!("../../../static/styles/pages/gallery/positions.css"),
    include_str!("../../../static/styles/pages/gallery/entrance.css"),
    include_str!("../../../static/styles/pages/gallery/interactions.css"),
);

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Photo {
    id: String,
    scale: Option<f64>,
    width: u32,
    height: u32,
    alt: String,
    placeholder: String,
    thumb2x: String,
    srcset: String,
    avif_srcset: String,
    preview: String,
    preview_width: u32,
    preview_height: u32,
    preview_srcset: String,
}

fn photos() -> Vec<Photo> {
    let photos: Vec<Photo> = serde_json::from_str(include_str!(
        "../../../static/generated/gallery/manifest.json"
    ))
    .expect("gallery manifest");
    let mut ids = std::collections::HashSet::new();
    for photo in &photos {
        // IDs also become CSS custom property names and keys in the saved wall.
        assert!(
            !photo.id.is_empty()
                && photo
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                && ids.insert(&photo.id),
            "invalid or duplicate gallery ID: {}",
            photo.id
        );
        assert!(
            photo.width > 0
                && photo.height > 0
                && photo.preview_width > 0
                && photo.preview_height > 0
                && photo.scale.unwrap_or(1.) > 0.,
            "invalid dimensions for gallery photo {}",
            photo.id
        );
    }
    photos
}

// HTML sizes uses the first match. Reverse this exact list for the CSS cascade.
const TIERS: [(&str, u32); 6] = [
    ("(width < 480px)", 120),
    ("(width < 768px) and (height < 400px)", 120),
    ("(width < 768px)", 150),
    ("(height < 560px)", 150),
    ("(width < 1200px)", 240),
    ("(height < 800px)", 240),
];
const DESKTOP_WIDTH: u32 = 360;

fn wall_breakpoints() -> String {
    let mut css = format!(":root{{--gallery-card-size:{DESKTOP_WIDTH}px}}");
    for (query, width) in TIERS.iter().rev() {
        write!(
            css,
            "@media {query}{{:root{{--gallery-card-size:{width}px}}}}"
        )
        .unwrap();
    }
    let compact = TIERS.map(|(query, _)| query).join(", ");
    write!(
        css,
        "@media {compact}{{\
        .gallery-main{{height:100dvh;flex:none}}\
        body:has(.gallery-main){{min-height:100dvh}}\
        .photo-wall .photo-card{{--anchor-y:calc(var(--frame-width) * .6)}}\
    }}"
    )
    .unwrap();
    css
}

fn wall_sizes(scale: f64) -> String {
    let candidates = TIERS.map(|(query, width)| format!("{query} {}px", width as f64 * scale));
    format!(
        "{}, {}px",
        candidates.join(", "),
        DESKTOP_WIDTH as f64 * scale
    )
}

fn preview_sizes(width: u32, height: u32) -> String {
    let mobile = 86. * width as f64 / height as f64;
    let desktop = 92. * width as f64 / height as f64;
    format!("(width < 768px) min(95vw, {width}px, {mobile}vh), min(85vw, {width}px, {desktop}vh)")
}

fn card_style(id: &str, scale: f64, ratio: f64, index: usize, count: usize) -> String {
    let rotation = [-5.0_f64, 6., -4., 5., -6.][index % 5];
    let (sin, cos) = rotation.to_radians().sin_cos();
    let width = DESKTOP_WIDTH as f64 * scale;
    // Stored offsets are relative to the original wall anchor.
    let anchor = if width < 250. { width * 0.6 } else { 100. };
    let (ring_y, ring_x) = if count > 1 {
        (index as f64 * 360. / count as f64 - 81.)
            .to_radians()
            .sin_cos()
    } else {
        (0., 0.)
    };
    let delay = index as f64 * 160.0_f64.min(1600. / count.saturating_sub(1).max(1) as f64);
    format!(
        "--scale:{scale};--ratio:{ratio};--desktop-anchor:{anchor}px;\
         --ring-cos:{ring_x:.6};--ring-sin:{ring_y:.6};\
         --initial-x:var(--photo-{id}-x);--initial-y:var(--photo-{id}-y);\
         --rotation:var(--photo-{id}-rotation,{rotation}deg);\
         --cos:var(--photo-{id}-cos,{});--sin:var(--photo-{id}-sin,{});\
         z-index:var(--photo-{id}-z,{index});--deal-delay:{delay}ms",
        cos.abs(),
        sin.abs()
    )
}

fn preload_thumbnail(photo: &Photo) -> Element {
    rsx! {
        link {
            rel: "preload", "as": "image", "type": "image/avif",
            "imagesrcset": "{photo.avif_srcset}", "imagesizes": wall_sizes(photo.scale.unwrap_or(1.)),
            "fetchpriority": "high"
        }
    }
}

// The wall waits for the leading pair. Keep both responsive hints inert
// until the visitor actually selects the gallery on the homepage.
pub(super) fn thumbnail_template() -> Element {
    let photos = photos();
    rsx! {
        template { id: "gallery-thumbnail",
            for photo in photos.iter().take(2) { {preload_thumbnail(photo)} }
        }
    }
}

pub fn page(pkg: &str, layout: &str) -> Element {
    let photos = photos();
    let count = photos.len();
    rsx! {
        head {
            meta { charset: "utf-8" }
            meta { name: "viewport", content: "width=device-width, initial-scale=1.0" }
            meta { name: "color-scheme", content: "only light" }
            title { "Gallery - QwQBiG's World" }
            meta { name: "description", content: "Drag photos around the gallery or select one for a closer look." }
            link { rel: "canonical", href: "https://iqwqi.win/gallery/" }
            link { rel: "icon", href: "/generated/site/avatar-160.webp", "type": "image/webp" }
            style { dangerous_inner_html: crate::styles::NAVIGATION }
            link { rel: "stylesheet", href: "{pkg}/gallery.css" }
            link { rel: "preload", "as": "fetch", "type": "application/wasm", "crossorigin": "anonymous", href: "{pkg}/gallery_bg.wasm" }
            if let Some(first) = photos.first() { {preload_thumbnail(first)} }
            script { "type": "module", dangerous_inner_html: layout }
            script { "type": "module", src: "{pkg}/gallery.js" }
            style { dangerous_inner_html: wall_breakpoints() }
        }
        body { class: "site-page-shell gradient-bg",
            {crate::timer::floating_nav("")}
            main { class: "gallery-main flex-1 h-screen relative overflow-hidden",
                div { class: "photo-wall", "data-photo-wall": "",
                    for (index, photo) in photos.iter().enumerate() {
                        {card(photo, index, count)}
                    }
                }
            }
            {preview(count)}
        }
    }
}

fn card(photo: &Photo, index: usize, count: usize) -> Element {
    let scale = photo.scale.unwrap_or(1.);
    let ratio = photo.height as f64 / photo.width as f64;
    let sizes = wall_sizes(scale);
    let priority = if index < 2 { "high" } else { "auto" };
    rsx! {
        a {
            class: "photo-card", "data-photo-id": "{photo.id}", "data-ratio": "{ratio}",
            "data-preview-width": "{photo.preview_width}", "data-preview-height": "{photo.preview_height}",
            href: "{photo.preview}", "draggable": "false",
            style: card_style(&photo.id, scale, ratio, index, count),
            div { class: "photo-pose",
                div { class: "photo-frame",
                    div { class: "gallery-image", style: "aspect-ratio:{photo.preview_width} / {photo.preview_height}",
                        picture { style: "--photo-placeholder:url('{photo.placeholder}')",
                            source { "type": "image/avif", "srcset": "{photo.avif_srcset}", "sizes": "{sizes}" }
                            img {
                                "srcset": "{photo.srcset}", "sizes": "{sizes}", src: "{photo.thumb2x}",
                                alt: "{photo.alt}", width: "{photo.width}", height: "{photo.height}",
                                "fetchpriority": "{priority}", "loading": "eager", "decoding": "async", "draggable": "false"
                            }
                        }
                        img {
                            "data-gallery-full": "{photo.preview}", "data-srcset": "{photo.preview_srcset}",
                            alt: "", "aria-hidden": "true", "sizes": preview_sizes(photo.preview_width, photo.preview_height),
                            width: "{photo.preview_width}", height: "{photo.preview_height}",
                            "fetchpriority": "low", "loading": "eager", "decoding": "async", "draggable": "false"
                        }
                    }
                }
            }
        }
    }
}

fn preview(count: usize) -> Element {
    rsx! {
        dialog { class: "gallery-preview", "aria-label": "Photo preview",
            div { class: "gallery-preview-stage",
                button { "type": "button", class: "gallery-preview-image", "aria-label": "Dismiss photo" }
                div { class: "gallery-preview-notice",
                    span { "data-photo-status": "", role: "status" }
                    button { "type": "button", "data-photo-retry": "", hidden: true, "Retry" }
                }
            }
            div { class: "gallery-preview-pager", role: "group", "aria-label": "Photo navigation",
                if count > 1 {
                    button { "type": "button", "data-photo-step": "-1", "aria-label": "Previous photo" }
                    output { "aria-live": "polite", "aria-atomic": "true",
                        span { class: "sr-only", "Photo " }
                        strong { "data-photo-number": "" }
                        span { "aria-hidden": "true", " / " }
                        span { class: "sr-only", " of " }
                        "{count}"
                    }
                    button { "type": "button", "data-photo-step": "1", "aria-label": "Next photo" }
                }
                button { "type": "button", "data-photo-close": "", "aria-label": "Close photo preview" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_and_preview_sizes_include_compact_landscape_and_scaled_photos() {
        assert_eq!(
            wall_sizes(0.5),
            "(width < 480px) 60px, (width < 768px) and (height < 400px) 60px, \
             (width < 768px) 75px, (height < 560px) 75px, (width < 1200px) 120px, \
             (height < 800px) 120px, 180px"
        );
        let css = wall_breakpoints();
        let compact = css
            .find("@media (width < 768px) and (height < 400px)")
            .unwrap();
        assert!(css.find("@media (width < 768px){").unwrap() < compact);
        assert_eq!(
            preview_sizes(960, 1920),
            "(width < 768px) min(95vw, 960px, 43vh), min(85vw, 960px, 46vh)"
        );
    }

    #[test]
    fn cards_fall_back_to_a_ring_and_the_last_delay_is_bounded() {
        let first = card_style("file-A", 0.5, 1., 0, 7);
        assert!(first.contains("--ring-cos:0.156434;--ring-sin:-0.987688"));
        assert!(first.contains("--desktop-anchor:108px"));
        assert!(first.contains("var(--photo-file-A-x)"));
        assert!(first.contains("var(--photo-file-A-rotation,-5deg)"));
        assert!(card_style("x", 1., 1., 0, 1).contains("--ring-cos:0.000000;--ring-sin:0.000000"));
        assert!(card_style("x", 1., 1., 6, 7).contains("--deal-delay:960ms"));
        assert!(card_style("x", 1., 1., 100, 101).contains("--deal-delay:1600ms"));
    }

    #[test]
    fn only_the_two_leading_thumbnails_are_prepared_on_gallery_click() {
        let html = dioxus_ssr::render_element(thumbnail_template());
        assert!(html.starts_with("<template id=\"gallery-thumbnail\">"));
        assert_eq!(html.matches("imagesrcset=").count(), photos().len().min(2));
        assert!(!html.contains("data-gallery-full"));
    }

    #[test]
    fn static_wall_preloads_one_thumbnail_and_defers_large_sources() {
        let html = dioxus_ssr::render_element(page("/pkg", "place_cards()"));
        let manifest = photos();
        assert_eq!(html.matches("class=\"photo-card\"").count(), manifest.len());
        assert_eq!(html.matches("imagesrcset=").count(), 1);
        assert_eq!(html.matches("<dialog ").count(), 1);
        assert!(html.contains("href=\"/#home-return-motion\" data-home-return-link"));
        assert!(
            html.find("place_cards()").unwrap() < html.find("src=\"/pkg/gallery.js\"").unwrap()
        );
        assert!(html.contains("href=\"/pkg/gallery_bg.wasm\""));
        let full: Vec<_> = html
            .split('<')
            .filter(|part| part.starts_with("img ") && part.contains("data-gallery-full="))
            .collect();
        assert_eq!(full.len(), manifest.len());
        for (tag, photo) in full.iter().zip(manifest) {
            assert!(!tag.contains(" src=") && !tag.contains(" srcset="));
            assert!(tag.contains(&format!("data-gallery-full=\"{}\"", photo.preview)));
            assert!(html.contains(&format!("href=\"{}\"", photo.preview)));
        }
    }
}
