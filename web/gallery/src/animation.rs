//! Optional Web Animations API support shared by the wall and modal.
use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::JsCast;
use web_sys::{Animation, HtmlElement};

// Element.getAnimations and Element.animate are behind web-sys's unstable API flag.
// Keep both optional, including on browsers with only partial WAAPI support.
pub(super) fn animations(target: &HtmlElement) -> Array {
    Reflect::get(target, &"getAnimations".into())
        .ok()
        .and_then(|value| value.dyn_into::<Function>().ok())
        .and_then(|get| get.call0(target).ok())
        .and_then(|value| value.dyn_into::<Array>().ok())
        .unwrap_or_default()
}

pub(super) fn entrance(card: &HtmlElement) -> Option<Animation> {
    animations(card)
        .iter()
        .find(|effect| {
            Reflect::get(effect, &"animationName".into())
                .is_ok_and(|value| value == "gallery-entrance")
        })?
        .dyn_into()
        .ok()
}

pub(super) fn animate(target: &HtmlElement, from: &Object, to: &Object) -> Option<Animation> {
    let options = Object::new();
    Reflect::set(&options, &"duration".into(), &140.into()).ok()?;
    Reflect::set(&options, &"easing".into(), &"ease-out".into()).ok()?;
    Reflect::get(target, &"animate".into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?
        .call2(target, &Array::of2(from, to), &options)
        .ok()?
        .dyn_into()
        .ok()
}
