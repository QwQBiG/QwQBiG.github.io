//! Keep reader bodies in the browser, including the one bundled successor.
use js_sys::{JsString, Reflect};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, SupportedType};

// Native scheduling tests construct synthetic bodies without a JS runtime.
#[cfg(test)]
pub type Payload = String;
#[cfg(not(test))]
pub enum Payload {
    Html(JsString),
    Parsed(Document),
}
pub type Body = Rc<Payload>;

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
    #[cfg(not(test))]
    let text = Payload::Html(text);
    Some(Rc::new(text))
}

pub fn bundled(script: &Element) -> Option<Body> {
    let json = Reflect::get(script, &"textContent".into()).ok()?;
    body(parse_json(json.dyn_ref()?).ok()?)
}

pub fn document(payload: &Payload) -> Option<Document> {
    #[cfg(test)]
    let text = &JsString::from(payload.as_str());
    #[cfg(not(test))]
    let text = match payload {
        Payload::Parsed(doc) => return Some(doc.clone()),
        Payload::Html(text) => text,
    };
    Parser::new()
        .ok()?
        .parse(text, SupportedType::TextHtml)
        .ok()
}

// DOMParser can start subresource requests even in a detached document.
// Only try the site's own bounded, script-free fragment, and skip anything
// that could load media. The comments form has empty <img> placeholders.
#[cfg(not(test))]
pub fn prepare_next(body: &mut Body) {
    let Some(payload) = Rc::get_mut(body) else {
        return;
    };
    let Payload::Html(html) = payload else { return };
    // A network response can be newer than the page carrying the hint.
    // Bound the scan in UTF-16 units without copying the string into WASM.
    if html.length() > 224 * 1024 {
        return;
    }
    let resource = js_sys::RegExp::new(
        r#"\b(?:src|srcset|poster|background)\s*=|<(?:iframe|object|embed|script|style|image|use)\b|<link\b(?! rel="canonical")|url\s*\("#,
        "i",
    );
    if html.search(&resource) < 0
        && let Some(doc) = document(payload)
    {
        *payload = Payload::Parsed(doc);
    }
}
