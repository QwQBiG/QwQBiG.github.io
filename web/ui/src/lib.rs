//! Shared browser UI, civil date helpers and the timer snapshot format.
mod dom;
pub mod footer;
pub mod timer;
pub use dom::{by_id, document, focus, listen, scroll_behavior, window};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{HtmlElement, MediaQueryList, PointerEvent};

pub fn query(rule: &str) -> MediaQueryList {
    window().match_media(rule).unwrap().unwrap()
}

pub fn relative(el: &HtmlElement, x: i32, y: i32) -> (f64, f64) {
    let r = el.get_bounding_client_rect();
    let axis = |v: i32, origin: f64, length: f64| {
        (2.0 * (v as f64 - origin) / length.max(1.0) - 1.0).clamp(-1.0, 1.0)
    };
    (axis(x, r.left(), r.width()), axis(y, r.top(), r.height()))
}

// Avoid pulling a general floating point formatter into the client.
pub fn angle(v: f64) -> String {
    let n = (v * 100.).round() as i32;
    let sign = if n < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}deg", n.abs() / 100, n.abs() % 100)
}
fn tilt(card: HtmlElement, reduced: MediaQueryList) {
    let Some(glare) = card.query_selector(".glare").unwrap() else {
        return;
    };
    let glare: HtmlElement = glare.unchecked_into();
    let sample = Rc::new(Cell::new(None));
    for event in ["pointerenter", "pointermove"] {
        let next = sample.clone();
        let el = card.clone();
        let reflection = glare.clone();
        let reduced = reduced.clone();
        listen(&card, event, move |ev| {
            let p: PointerEvent = ev.unchecked_into();
            if p.pointer_type() == "touch" || reduced.matches() {
                return;
            }
            if next.replace(Some((p.client_x(), p.client_y()))).is_some() {
                return;
            }
            let (next, el, reflection) = (next.clone(), el.clone(), reflection.clone());
            let frame = Closure::once_into_js(move || {
                let Some((x, y)) = next.take() else {
                    return;
                };
                let (u, v) = relative(&el, x, y);
                let rot = format!(
                    "perspective(1200px) rotateX({}) rotateY({}) scale(1.02)",
                    angle(-10. * v),
                    angle(10. * u)
                );
                let _ = el.style().set_property("transform", &rot);
                let (gx, gy) = (((u + 1.) * 50.) as i32, ((v + 1.) * 50.) as i32);
                let _=reflection.style().set_property("background",&format!("radial-gradient(circle at {gx}% {gy}%,#ffffff99,#ffffff4d 25%,#ffffff1f 50%,transparent 70%)"));
                let _ = reflection.style().set_property("opacity", "1");
            });
            let _ = window().request_animation_frame(frame.unchecked_ref());
        });
    }
    for event in ["pointerleave", "pointercancel", "change"] {
        let (next, el, reflection) = (sample.clone(), card.clone(), glare.clone());
        let target: &web_sys::EventTarget = if event == "change" { &reduced } else { &card };
        listen(target, event, move |_| {
            next.take();
            let _ = el.style().set_property("transform", "perspective(1200px)");
            let _ = reflection.style().remove_property("opacity");
        });
    }
}

pub fn tilt_cards() {
    let reduced = query("(prefers-reduced-motion: reduce)");
    if let Ok(cards) = document().query_selector_all("[data-tilt=true]") {
        for i in 0..cards.length() {
            if let Some(card) = cards.item(i) {
                tilt(card.unchecked_into(), reduced.clone());
            }
        }
    }
}

/// Shared by pages with a floating Home link, including the in-place reader.
pub fn mount_inner_page() {
    tilt_cards();
    listen(&window(), "pageswap", |event| {
        let _ = mark_home_return(&event);
    });
}

// PageSwapEvent is not in web-sys yet. Mark only this outgoing transition,
// never the cached document. Without it the home animation works on its own.
fn mark_home_return(event: &web_sys::Event) -> Option<()> {
    use js_sys::{Function, Reflect};
    use wasm_bindgen::JsValue;

    let get = |object: &JsValue, key: &str| Reflect::get(object, &key.into()).ok();
    let transition = get(event, "viewTransition")?;
    if !transition.is_object() {
        return None;
    }
    let entry = get(&get(event, "activation")?, "entry")?;
    let url = web_sys::Url::new(&get(&entry, "url")?.as_string()?).ok()?;
    if url.pathname() != "/" {
        return None;
    }
    let types = get(&transition, "types")?;
    let add = get(&types, "add")?.dyn_into::<Function>().ok()?;
    add.call1(&types, &"home-return".into()).ok()?;
    Some(())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Prefetch {
    Speculative,
    Intent,
}

impl Prefetch {
    fn allowed(self, save_data: bool, network: Option<&str>) -> bool {
        !save_data
            && match network {
                Some("slow-2g" | "2g") => false,
                Some("3g") => self == Self::Intent,
                _ => true,
            }
    }
}

/// Preserve an intentional head start on 3G without warming unrelated media.
/// Browsers without Network Information still get the bounded fast path.
pub fn can_prefetch(kind: Prefetch) -> bool {
    if document().hidden() {
        return false;
    }
    let Ok(connection) = js_sys::Reflect::get(&window().navigator(), &"connection".into()) else {
        return true;
    };
    if !connection.is_object() {
        return true;
    }
    let read = |key: &str| js_sys::Reflect::get(&connection, &key.into()).ok();
    let network = read("effectiveType").and_then(|v| v.as_string());
    let save_data = read("saveData").and_then(|v| v.as_bool()) == Some(true);
    kind.allowed(save_data, network.as_deref())
}

/// Public URLs stay stable. Only technical articles have a smaller document
/// for transitions once the reading module is running.
pub fn reader_resource(path: &str) -> String {
    if path.starts_with("/cs/posts/") && path.len() > "/cs/posts/".len() && path.ends_with('/') {
        format!("{path}reader.json")
    } else {
        path.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::{Prefetch::*, reader_resource};

    #[test]
    fn slow_links_reserve_bandwidth_for_selected_destinations() {
        for kind in [Intent, Speculative] {
            assert!(!kind.allowed(true, Some("4g")));
            assert!(!kind.allowed(false, Some("slow-2g")));
            assert!(!kind.allowed(false, Some("2g")));
            assert!(kind.allowed(false, Some("4g")));
            assert!(kind.allowed(false, None));
        }
        assert!(Intent.allowed(false, Some("3g")));
        assert!(!Speculative.allowed(false, Some("3g")));
    }

    #[test]
    fn only_article_directories_have_payloads() {
        let path = "/cs/posts/notes/%E7%AC%94/";
        assert_eq!(reader_resource(path), format!("{path}reader.json"));
        for other in [
            "/cs/",
            "/cs/posts/",
            "/search/",
            "/poetry/posts/a/",
            "/cs/posts/a/reader.json",
        ] {
            assert_eq!(reader_resource(other), other);
        }
    }
}
