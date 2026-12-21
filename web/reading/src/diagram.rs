//! Inline diagrams grow with the article. Full-screen diagrams pan on both axes.
use std::cell::RefCell;
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, Event, HtmlDialogElement, HtmlElement, PointerEvent, WheelEvent};

fn closest(event: &Event, selector: &str) -> Option<Element> {
    event
        .target()?
        .dyn_ref::<Element>()?
        .closest(selector)
        .ok()?
}

const FIT: i32 = 1000;

// Anchor the same point relative to the image center. When the image
// still fits, the extra space in the card is not part of the drawing.
fn scroll_after_zoom(scroll: i32, range: i32, next_range: i32, old: i32, scale: i32) -> i32 {
    let offset = f64::from(scroll) - f64::from(range) / 2.0;
    let next = f64::from(next_range) / 2.0 + offset * f64::from(scale) / f64::from(old);
    (next.round() as i32).clamp(0, next_range)
}

fn zoom(port: &Element, numerator: i32, denominator: i32) {
    let style = port.unchecked_ref::<HtmlElement>().style();
    let old = style
        .get_property_value("--graph-zoom")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(FIT);
    let scale = if numerator == 0 {
        FIT
    } else {
        (old * numerator / denominator).clamp(300, 5000)
    };
    if scale == FIT {
        let _ = style.remove_property("--graph-zoom");
        port.set_scroll_left(0);
        port.set_scroll_top(0);
        return;
    }
    let range_x = || (port.scroll_width() - port.client_width()).max(0);
    let range_y = || (port.scroll_height() - port.client_height()).max(0);
    let (x, y) = (port.scroll_left(), port.scroll_top());
    let (width, height) = (range_x(), range_y());
    let _ = style.set_property("--graph-zoom", &scale.to_string());
    port.set_scroll_left(scroll_after_zoom(x, width, range_x(), old, scale));
    port.set_scroll_top(scroll_after_zoom(y, height, range_y(), old, scale));
}

fn wheel(event: WheelEvent) {
    if event.ctrl_key()
        || event.meta_key()
        || event.alt_key()
        || event.shift_key()
        || event.default_prevented()
        || event.delta_y() == 0.0
    {
        return;
    }
    if let Some(port) = closest(&event, ".mermaid-container") {
        event.prevent_default();
        zoom(&port, if event.delta_y() > 0.0 { 9 } else { 11 }, 10);
    }
}

fn fullscreen(panel: &Element) -> Option<()> {
    if let Some(dialog) = panel.closest(".mermaid-dialog").ok()? {
        dialog.unchecked_ref::<HtmlDialogElement>().close();
        return Some(());
    }
    let dialog = panel
        .next_element_sibling()?
        .dyn_into::<HtmlDialogElement>()
        .ok()?;
    if dialog.first_child().is_none() {
        // Leave the inline view and its scroll position untouched behind the dialog.
        let copy: Element = panel.clone_node_with_deep(true).ok()?.unchecked_into();
        let toggle = copy.query_selector(".mermaid-fullscreen").ok()??;
        for attr in ["aria-label", "title"] {
            toggle.set_attribute(attr, "Exit full screen").ok()?;
        }
        toggle.set_attribute("autofocus", "").ok()?;
        dialog.append_child(&copy).ok()?;
        // Only the dialog intercepts wheel events. The listener is reclaimed with it.
        let handler = Closure::<dyn FnMut(WheelEvent)>::new(wheel).into_js_value();
        dialog
            .add_event_listener_with_callback("wheel", handler.unchecked_ref())
            .ok()?;
    }
    zoom(&dialog.query_selector(".mermaid-container").ok()??, 0, 1);
    dialog.show_modal().ok()
}

fn click(event: Event) -> Option<()> {
    let button = closest(&event, "[data-diagram-action]")?;
    let panel = button.closest(".mermaid-panel").ok()??;
    let port = panel.query_selector(".mermaid-container").ok()??;
    match button.get_attribute("data-diagram-action")?.as_str() {
        "zoom-in" => zoom(&port, 6, 5),
        "zoom-out" => zoom(&port, 5, 6),
        "reset" => zoom(&port, 0, 1),
        "fullscreen" => return fullscreen(&panel),
        _ => {}
    }
    Some(())
}

struct Drag {
    port: Element,
    id: i32,
    x: i32,
    y: i32,
}

thread_local! {
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    static PAN: Closure<dyn FnMut(Event)> = Closure::new(pan);
}

fn start(event: Event) {
    let Some(port) = closest(&event, ".mermaid-container") else {
        return;
    };
    let p: PointerEvent = event.unchecked_into();
    if !p.is_primary()
        || p.button() != 0
        || p.pointer_type() == "touch"
        || (port.scroll_width() <= port.client_width()
            && port.scroll_height() <= port.client_height())
    {
        return;
    }
    p.prevent_default();
    let _ = port.set_pointer_capture(p.pointer_id());
    // No pointer-move work while reading or after navigating to another article.
    PAN.with(|cb| {
        let _ =
            document().add_event_listener_with_callback("pointermove", cb.as_ref().unchecked_ref());
    });
    DRAG.replace(Some(Drag {
        x: port.scroll_left() + p.client_x(),
        y: port.scroll_top() + p.client_y(),
        id: p.pointer_id(),
        port,
    }));
}

fn end_drag() {
    if DRAG.take().is_some() {
        PAN.with(|cb| {
            let _ = document()
                .remove_event_listener_with_callback("pointermove", cb.as_ref().unchecked_ref());
        });
    }
}

fn pan(event: Event) {
    DRAG.with_borrow(|drag| {
        if let Some(drag) = drag {
            let p: PointerEvent = event.unchecked_into();
            if p.pointer_id() == drag.id {
                drag.port.set_scroll_left(drag.x - p.client_x());
                drag.port.set_scroll_top(drag.y - p.client_y());
            }
        }
    });
}

pub fn install() {
    let doc = document();
    listen(&doc, "click", |event| {
        click(event);
    });
    listen(&doc, "pointerdown", start);
    for name in ["pointerup", "pointercancel", "lostpointercapture"] {
        listen(&doc, name, |event| {
            let p: PointerEvent = event.unchecked_into();
            if DRAG.with_borrow(|d| d.as_ref().is_some_and(|drag| drag.id == p.pointer_id())) {
                end_drag();
            }
        });
    }
    listen(&window(), "blur", |_| {
        end_drag();
    });
}

pub fn mount() {
    end_drag();
    if let Ok(tools) = document().query_selector_all(".mermaid-tools[hidden]") {
        for i in 0..tools.length() {
            if let Some(node) = tools.get(i) {
                let _ = node.unchecked_ref::<Element>().remove_attribute("hidden");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_diagram_only_pans_after_filling_the_column() {
        // The 366 px transfer diagram fits a 668 px column through three
        // zoom steps. The fourth produces a 759 px image.
        assert_eq!(scroll_after_zoom(0, 0, 0, 1440, 1728), 0);
        assert_eq!(scroll_after_zoom(0, 0, 91, 1728, 2073), 46);
        assert_eq!(scroll_after_zoom(46, 91, 0, 2073, 1728), 0);
    }

    #[test]
    fn zoom_keeps_a_panned_point_in_view_and_clamps_at_the_edges() {
        assert_eq!(scroll_after_zoom(175, 300, 500, 1000, 1200), 280);
        assert_eq!(scroll_after_zoom(0, 500, 300, 1200, 1000), 0);
        assert_eq!(scroll_after_zoom(500, 500, 300, 1200, 1000), 300);
    }
}
