//! The image is static. Scale its contents inside a stable native scrollport.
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
    let x = port.scroll_left() + port.client_width() / 2;
    let y = port.scroll_top() + port.client_height() / 2;
    if scale == FIT {
        let _ = style.remove_property("--graph-zoom");
    } else {
        let _ = style.set_property("--graph-zoom", &scale.to_string());
    }
    // Keep the center of a panned diagram in view as it grows or shrinks.
    port.set_scroll_left(x * scale / old - port.client_width() / 2);
    port.set_scroll_top(y * scale / old - port.client_height() / 2);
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
