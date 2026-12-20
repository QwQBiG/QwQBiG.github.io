//! Anonymous, bounded reads. Overlapping callers share the entire response,
//! including body consumption, but a failure does not poison the next try.
use asyncband::singleflight::Group;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use ui::window;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, RequestCredentials, RequestInit, Response};

type Reads = Group<String, Result<String, JsValue>>;
thread_local! {
    static READS: Rc<Reads> = Rc::new(Group::new());
    static ACTIVE: RefCell<HashMap<String,AbortController>> = RefCell::new(HashMap::new());
}

pub fn cancel_other_pages(next: &str) {
    ACTIVE.with_borrow(|reads| {
        for (key, request) in reads {
            if key.starts_with("/cs/") && key != next {
                request.abort();
            }
        }
    });
}

pub async fn read(url: String) -> Result<String, JsValue> {
    let group = READS.with(Rc::clone);
    group
        .work(url.clone(), async || {
            let controller = AbortController::new()?;
            let options = RequestInit::new();
            options.set_credentials(RequestCredentials::Omit);
            options.set_signal(Some(&controller.signal()));
            let timeout_controller = controller.clone();
            let timeout = Closure::once(move || timeout_controller.abort());
            let browser = window();
            let delay = if url.starts_with('/') { 5_000 } else { 10_000 };
            let id = browser.set_timeout_with_callback_and_timeout_and_arguments_0(
                timeout.as_ref().unchecked_ref(),
                delay,
            )?;
            ACTIVE.with_borrow_mut(|requests| requests.insert(url.clone(), controller));
            let result = async {
                let response: Response =
                    JsFuture::from(browser.fetch_with_str_and_init(&url, &options))
                        .await?
                        .dyn_into()?;
                if !response.ok() || response.redirected() {
                    return Err(JsValue::from(response.status()));
                }
                JsFuture::from(response.text()?)
                    .await?
                    .as_string()
                    .ok_or(JsValue::NULL)
            }
            .await;
            browser.clear_timeout_with_handle(id);
            ACTIVE.with_borrow_mut(|requests| requests.remove(&url));
            result
        })
        .await
}
