//! Keep fetch and parsing outside the browser's render-suppression window.
//! The only callback work is committing the already validated page.
use js_sys::{Function, Promise, Reflect};
use ui::{document, query};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};

pub(super) fn present(commit: impl FnOnce() + 'static) {
    let doc = document();
    // web-sys currently gates this API behind web_sys_unstable_apis.
    let start = Reflect::get(&doc, &"startViewTransition".into())
        .ok()
        .and_then(|v| v.dyn_into::<Function>().ok());
    let Some(start) =
        start.filter(|_| !doc.hidden() && !query("(prefers-reduced-motion: reduce)").matches())
    else {
        return commit();
    };
    let update = Closure::once_into_js(commit);
    let Ok(transition) = start.call1(&doc, &update) else {
        // A synchronous exception means the browser didn't queue the update.
        let _ = update
            .unchecked_ref::<Function>()
            .call0(&JsValue::UNDEFINED);
        return;
    };
    // A second navigation or a resize can skip the animation. The browser
    // still runs the update in this case, so never commit a second time.
    if let Ok(value) = Reflect::get(&transition, &"ready".into())
        && let Ok(ready) = value.dyn_into::<Promise>()
    {
        let ready = JsFuture::from(ready);
        spawn_local(async move {
            let _ = ready.await;
        });
    }
}
