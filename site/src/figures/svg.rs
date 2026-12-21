//! "Open diagram" navigates directly to the SVG, so the restrictions
//! browsers normally apply to an <img> alone are not sufficient.
use anyhow::{Context, Result, ensure};
use roxmltree::Document;

const SVG: &str = "http://www.w3.org/2000/svg";

// Only static geometry, text and fragment references for arrowheads.
fn allowed(name: &str, value: &str, root: bool) -> bool {
    match name {
        "marker-start" | "marker-end" => value
            .strip_prefix("url(#")
            .and_then(|rest| rest.strip_suffix(')'))
            .is_some_and(|id| {
                !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }),
        "style" => {
            root && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"#-:; .%".contains(&b))
        }
        "fill" | "stroke" => value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'#'),
        "id" | "class" | "data-id" | "data-look" | "viewBox" | "width" | "height" | "x" | "y"
        | "x1" | "x2" | "y1" | "y2" | "cx" | "cy" | "r" | "rx" | "ry" | "points" | "d"
        | "transform" | "fill-opacity" | "stroke-width" | "stroke-dasharray"
        | "stroke-linejoin" | "stroke-linecap" | "font-family" | "font-size" | "font-style"
        | "font-weight" | "text-anchor" | "dominant-baseline" | "markerWidth" | "markerHeight"
        | "markerUnits" | "refX" | "refY" | "orient" => true,
        _ => false,
    }
}

pub(super) fn validate(image: &str) -> Result<(u32, u32)> {
    let doc = Document::parse(image)?;
    let root = doc.root_element();
    ensure!(root.has_tag_name((SVG, "svg")), "expected an SVG image");
    let mut labelled = false;
    for node in doc.descendants() {
        ensure!(!node.is_pi(), "SVG processing instructions are not allowed");
        if !node.is_element() {
            continue;
        }
        let tag = node.tag_name();
        ensure!(
            node == root
                || (tag.namespace() == Some(SVG)
                    && matches!(
                        tag.name(),
                        "defs"
                            | "g"
                            | "marker"
                            | "path"
                            | "line"
                            | "circle"
                            | "ellipse"
                            | "polygon"
                            | "rect"
                            | "text"
                    )),
            "unsupported SVG element: {}",
            tag.name()
        );
        for attr in node.attributes() {
            ensure!(
                attr.namespace().is_none() && allowed(attr.name(), attr.value(), node == root),
                "unsupported SVG attribute: {}",
                attr.name()
            );
        }
        labelled |= tag.name() == "text" && node.text().is_some_and(|s| !s.trim().is_empty());
    }
    ensure!(labelled, "empty Mermaid diagram");

    // mmdflux uses a responsive width of 100%. Reserve the actual viewBox
    // on the page before the lazy image and the reader module arrive.
    let bounds = root
        .attribute("viewBox")
        .context("missing SVG viewBox")?
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()?;
    ensure!(
        bounds.len() == 4
            && bounds.iter().all(|v| v.is_finite())
            && bounds[2..].iter().all(|&v| v > 0.0 && v <= u32::MAX as f64),
        "invalid SVG viewBox"
    );
    Ok((bounds[2].ceil() as u32, bounds[3].ceil() as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_inert_diagrams_with_a_valid_view_box_can_be_opened_directly() {
        let svg = |bounds: &str, extra: &str| {
            format!(r#"<svg xmlns="{SVG}" viewBox="{bounds}"><text>Node</text>{extra}</svg>"#)
        };
        assert_eq!(validate(&svg("0 0 70.3 120", "")).unwrap(), (71, 120));
        for bounds in ["0 0", "0 0 1 0", "0 0 NaN 1"] {
            assert!(validate(&svg(bounds, "")).is_err());
        }
        for extra in [
            "<script/>",
            "<foreignObject/>",
            "<g onload='f()'/>",
            "<text href='file:/test'/>",
            "<path fill='url(https://example.com/)'/>",
            "<path marker-end='url(#arrow) url(https://example.com/)'/>",
            "<style>@import 'https://example.com/';</style>",
        ] {
            assert!(validate(&svg("0 0 20 20", extra)).is_err(), "{extra}");
        }
    }
}
