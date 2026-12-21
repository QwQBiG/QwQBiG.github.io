//! Clipboard writes must begin in the click handler, while user activation
//! is still available. The native disclosure also works without WebAssembly.
use js_sys::{Function, Promise, Reflect};
use std::cell::Cell;
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::Element;

thread_local! {
    static REQUEST: Cell<u32> = const { Cell::new(0) };
}

// A restricted browser can omit the API, throw synchronously or reject the
// promise. All three cases should open the same selectable site details.
fn write_text(text: &str) -> Result<Promise, JsValue> {
    let clipboard = Reflect::get(&window().navigator(), &"clipboard".into())?;
    let write = Reflect::get(&clipboard, &"writeText".into())?.dyn_into::<Function>()?;
    write.call1(&clipboard, &text.into())?.dyn_into()
}

fn find(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

fn feedback(request: u32, copied: bool) {
    if request != REQUEST.get() {
        return;
    }
    let (Some(label), Some(status)) = (find("[data-copy-label]"), find("[data-copy-status]"))
    else {
        return;
    };
    if copied {
        label.set_text_content(Some("Copied"));
        status.set_text_content(Some("Site details copied."));
    } else {
        if let Some(details) = find("[data-site-details]") {
            let _ = details.set_attribute("open", "");
        }
        label.set_text_content(Some("Copy site details"));
        status.set_text_content(Some("Select and copy the details below."));
    }
    let reset = Closure::once_into_js(move || {
        if request == REQUEST.get() {
            label.set_text_content(Some("Copy site details"));
            status.set_text_content(None);
        }
    });
    let _ =
        window().set_timeout_with_callback_and_timeout_and_arguments_0(reset.unchecked_ref(), 3000);
}

pub fn install() {
    let Some(button) = find("[data-copy-site]") else {
        return;
    };
    let Some(text) = button.get_attribute("data-copy-text") else {
        return;
    };
    listen(&button, "click", move |_| {
        // Only the newest click may update or clear the live status.
        let request = REQUEST.get().wrapping_add(1);
        REQUEST.set(request);
        match write_text(&text) {
            Ok(promise) => spawn_local(async move {
                feedback(request, JsFuture::from(promise).await.is_ok());
            }),
            Err(_) => feedback(request, false),
        }
    });
    let _ = button.remove_attribute("disabled");
}
