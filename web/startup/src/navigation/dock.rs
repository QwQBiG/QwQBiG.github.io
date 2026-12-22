//! Measure the grid and the dock once each. No frame-by-frame layout reads.
use ui::{by_id, query, window};
use wasm_bindgen::JsCast;
use web_sys::{DomRect, HtmlElement};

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

pub(super) fn start(returning: bool) -> i32 {
    let nav = by_id("navCard");
    let from = nav
        .first_element_child()
        .unwrap()
        .get_bounding_client_rect();
    let visible = from.bottom() > 0.
        && window()
            .inner_height()
            .ok()
            .and_then(|h| h.as_f64())
            .is_some_and(|height| from.top() < height);
    let origins = visible.then(|| icon_positions(&nav));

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
    let Some(origins) = origins else {
        // A clock or calendar tap may start several screens away from the nav.
        let _ = nav.set_attribute("data-docking", "appear");
        return 280;
    };

    let to = nav.get_bounding_client_rect();
    let dx = from.x() - to.x();
    let dy = from.y() - to.y();
    let offsets: Vec<_> = origins
        .into_iter()
        .map(|(item, (x, y))| {
            let (tx, ty) = center(&item.get_bounding_client_rect());
            (item, offset(x - tx - dx, y - ty - dy))
        })
        .collect();
    let duration = if query("(pointer: coarse)").matches() {
        480
    } else {
        540
    };
    let style = nav.style();
    let _ = style.set_property("--dock-time", &format!("{duration}ms"));
    let _ = style.set_property("--dock-offset", &offset(dx, dy));
    for (name, size) in [
        ("--from-w", from.width()),
        ("--from-h", from.height()),
        ("--to-w", to.width()),
        ("--to-h", to.height()),
    ] {
        let _ = style.set_property(name, &format!("{}px", size.round() as i32));
    }
    for (item, delta) in offsets {
        let _ = item.style().set_property("--icon-offset", &delta);
    }
    let _ = nav.set_attribute("data-docking", "move");
    duration
}
