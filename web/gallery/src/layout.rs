//! Shared by the inline entry and the main gallery. Whichever runs first owns
//! initial placement. A late module must never overwrite a drag or start over.
use js_sys::{JSON, Math, Number, Reflect};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, NodeList, Storage};

pub fn restore(root: &HtmlElement, cards: &NodeList) {
    if root.has_attribute("data-wall-placed") {
        return;
    }
    if let Ok(Some(storage)) = ui::window().local_storage() {
        for i in 0..cards.length() {
            if let Some(card) = cards.item(i)
                && let Some(id) = card
                    .unchecked_ref::<Element>()
                    .get_attribute("data-photo-id")
            {
                place(root, &storage, &id);
            }
        }
    }
    let _ = root.set_attribute("data-wall-placed", "");
}

pub fn decimal(value: f64) -> String {
    Number::from(value).to_string_with_radix(10).unwrap().into()
}

fn place(root: &HtmlElement, storage: &Storage, id: &str) -> Option<()> {
    let raw = storage.get_item(&["photo-wall-", id].concat()).ok()??;
    let saved = JSON::parse(&raw).ok()?;
    let number = |key: &str| {
        Reflect::get(&saved, &key.into())
            .ok()?
            .as_f64()
            .filter(|n| n.is_finite())
    };
    let (x, y) = (number("x")?, number("y")?);
    let angle = number("rotation").unwrap_or_default() % 360.;
    let style = root.style();
    let set = |key: &str, value: f64, unit: &str| {
        let _ = style.set_property(
            &["--photo-", id, "-", key].concat(),
            &(decimal(value) + unit),
        );
    };
    set("x", x, "px");
    set("y", y, "px");
    set("rotation", angle, "deg");
    set("cos", Math::cos(angle.to_radians()).abs(), "");
    set("sin", Math::sin(angle.to_radians()).abs(), "");
    if let Some(z) = number("zIndex").filter(|v| Number::is_safe_integer(&(*v).into())) {
        set("z", z, "");
    }
    Some(())
}
