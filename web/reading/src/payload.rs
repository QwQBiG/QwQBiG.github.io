//! Reader documents are opaque until DOMParser sees them. Keep the browser's
//! string handle through singleflight and prefetch, including inline JSON.
use js_sys::{JsString, Reflect};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, SupportedType};

// Native scheduling tests construct synthetic bodies without a JS runtime.
#[cfg(test)]
pub type Text = String;
#[cfg(not(test))]
pub type Text = JsString;
pub type Body = Rc<Text>;

// The standard bindings for both parsers take &str, which would transcode
// an entire article to UTF-8 in WASM and then back to a browser string.
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = JSON, js_name = parse)]
    fn parse_json(text: &JsString) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = "DOMParser")]
    type Parser;
    #[wasm_bindgen(constructor, catch, js_class = "DOMParser")]
    fn new() -> Result<Parser, JsValue>;
    #[wasm_bindgen(method, catch, js_class = "DOMParser", js_name = "parseFromString")]
    fn parse(this: &Parser, text: &JsString, kind: SupportedType) -> Result<Document, JsValue>;
}

pub fn body(value: JsValue) -> Option<Body> {
    let text = value.dyn_into::<JsString>().ok()?;
    if text.length() == 0 {
        return None;
    }
    #[cfg(test)]
    let text = String::from(text);
    Some(Rc::new(text))
}

pub fn bundled(script: &Element) -> Option<Body> {
    let json = Reflect::get(script, &"textContent".into()).ok()?;
    body(parse_json(json.dyn_ref()?).ok()?)
}

pub fn document(text: &Text) -> Option<Document> {
    #[cfg(test)]
    let text = &JsString::from(text.as_str());
    Parser::new()
        .ok()?
        .parse(text, SupportedType::TextHtml)
        .ok()
}
