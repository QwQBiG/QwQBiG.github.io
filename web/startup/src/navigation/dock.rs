//! Measure the grid and the dock once each. No frame-by-frame layout reads.
use ui::{by_id, query, window};
use wasm_bindgen::JsCast;
use web_sys::{DomRect, HtmlElement};

// The column and the row meet at the centre of the round avatar bubble.
const BUBBLE: i32 = 68;

fn offset(x: f64, y: f64) -> String {
    format!("{}px {}px", x.round() as i32, y.round() as i32)
}

fn center(rect: &DomRect) -> (f64, f64) {
    (rect.x() + rect.width() / 2., rect.y() + rect.height() / 2.)
}

fn icon_positions(nav: &HtmlElement) -> Vec<(HtmlElement, (f64, f64))> {
    let items = nav
        .query_selector_all(".nav-avatar, .nav-link svg")
        .unwrap();
    (0..items.length())
        .filter_map(|index| {
            let item = items.item(index)?.unchecked_into::<web_sys::Element>();
            let parent = item
                .closest(".nav-avatar, .nav-link")
                .ok()??
                .dyn_into()
                .ok()?;
            Some((parent, center(&item.get_bounding_client_rect())))
        })
        .collect()
}

// A card several screens away enters from the nearest edge. Keep the real
// origin for the icon offsets so Back can use the same path at any scroll.
fn travel_top(top: f64, height: f64, viewport: f64) -> f64 {
    // A floating-point clamp pulls its panic formatter into the inline WASM.
    top.max(-height - 8.).min(viewport + 8.)
}

pub(super) fn start(returning: bool) -> i32 {
    let nav = by_id("navCard");
    let from = nav
        .first_element_child()
        .unwrap()
        .get_bounding_client_rect();
    let viewport = window()
        .inner_height()
        .ok()
        .and_then(|h| h.as_f64())
        .unwrap_or(from.bottom());
    let origins = icon_positions(&nav);

    if query("(width < 924px)").matches() {
        let _ = by_id("home-cards").style().set_property(
            "--home-nav-slot-height",
            &format!("{}px", nav.offset_height()),
        );
    }
    if returning {
        let _ = nav.set_attribute("data-returning", "");
    } else {
        let _ = nav.set_attribute("aria-busy", "true");
    }
    let _ = nav.class_list().add_1("nav-card-layout-change");
    let to = nav.get_bounding_client_rect();
    let dx = (from.x() - to.x()).round();
    let dy = (from.y() - to.y()).round();
    let radius = f64::from(BUBBLE) / 2.;
    let offsets: Vec<_> = origins
        .into_iter()
        .map(|(item, (x, y))| {
            let (tx, ty) = center(&item.get_bounding_client_rect());
            let origin = offset(x - tx - dx, y - ty - dy);
            let bubble = offset(to.x() + radius - tx, to.y() + radius - ty);
            (item, origin, bubble)
        })
        .collect();
    let duration = if query("(pointer: coarse)").matches() {
        480
    } else {
        540
    };
    let style = nav.style();
    let _ = style.set_property("--dock-time", &format!("{duration}ms"));
    let top = travel_top(from.y(), from.height(), viewport);
    let _ = style.set_property("--dock-offset", &offset(dx, top - to.y()));
    let _ = style.set_property("--bubble", &format!("{BUBBLE}px"));
    for (name, size) in [
        ("--from-w", from.width()),
        ("--from-h", from.height()),
        ("--to-w", to.width()),
        ("--to-h", to.height()),
    ] {
        let _ = style.set_property(name, &format!("{}px", size.round() as i32));
    }
    for (item, delta, bubble) in offsets {
        let _ = item.style().set_property("--icon-offset", &delta);
        let _ = item.style().set_property("--bubble-offset", &bubble);
    }
    let _ = nav.set_attribute("data-docking", "move");
    duration
}

#[cfg(test)]
mod tests {
    use super::travel_top;

    #[test]
    fn visible_cards_keep_their_positions_and_distant_cards_stop_at_the_edge() {
        assert_eq!(travel_top(320., 281., 900.), 320.);
        assert_eq!(travel_top(-150., 332., 844.), -150.);
        assert_eq!(travel_top(1027., 332., 844.), 852.);
        assert_eq!(travel_top(-970., 332., 844.), -340.);
    }
}
