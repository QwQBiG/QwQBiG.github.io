//! Only list reads can be shared. A write is always a single explicit
//! gesture, never retried after a timeout or ambiguous network failure.
use crate::session;
use asyncband::singleflight::Group;
use js_sys::{JSON, Object, Reflect};
use std::{cell::Cell, rc::Rc};
use ui::window;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Headers, RequestCache, RequestCredentials, RequestInit, RequestRedirect,
    Response,
};

const ENDPOINT: &str = "https://waline.iqwqi.win/api/comment";
type Reads = Group<(String, u32, u32), Result<JsValue, String>>;
thread_local! {
    static READS: Rc<Reads> = Rc::new(Group::new());
    static CHANGES: Cell<u32> = const { Cell::new(0) };
}

pub fn epoch() -> String {
    format!("{}-{}", session::revision(), CHANGES.get())
}

pub fn get(object: &JsValue, key: &str) -> JsValue {
    Reflect::get(object, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

fn valid_path(path: &str) -> bool {
    ["/cs/posts/", "/poetry/posts/"]
        .iter()
        .any(|prefix| path.starts_with(prefix) && path.len() > prefix.len())
        && path.ends_with('/')
        && !path.contains(['?', '#', '\\'])
        && !path.contains("//")
        && !path.split('/').any(|part| part == "." || part == "..")
        && !path.chars().any(char::is_control)
}

async fn request(url: &str, method: &str, body: Option<Object>) -> Result<JsValue, JsValue> {
    let options = RequestInit::new();
    options.set_method(method);
    options.set_credentials(RequestCredentials::Omit);
    options.set_redirect(RequestRedirect::Error);
    options.set_cache(RequestCache::NoStore);
    let headers = Headers::new()?;
    if let Some(token) = session::token() {
        headers.set("Authorization", &format!("Bearer {token}"))?;
    }
    if let Some(payload) = body {
        headers.set("Content-Type", "application/json")?;
        options.set_body(&JSON::stringify(&payload)?.into());
    }
    options.set_headers(&headers);
    let controller = AbortController::new()?;
    options.set_signal(Some(&controller.signal()));
    let timeout = Closure::once(move || controller.abort());
    let win = window();
    let timer = win.set_timeout_with_callback_and_timeout_and_arguments_0(
        timeout.as_ref().unchecked_ref(),
        12_000,
    )?;
    let result = async {
        let response: Response = JsFuture::from(win.fetch_with_str_and_init(url, &options))
            .await?
            .dyn_into()?;
        if !response.ok() {
            return Err(JsValue::from(response.status()));
        }
        let envelope = JsFuture::from(response.json()?).await?;
        let code = get(&envelope, "errno");
        let data = get(&envelope, "data");
        if code.as_f64() != Some(0.)
            || get(&envelope, "errmsg").is_truthy()
            || data.is_null()
            || data.is_undefined()
        {
            return Err(code);
        }
        Ok(data)
    }
    .await;
    win.clear_timeout_with_handle(timer);
    result
}

async fn send(url: &str, method: &str, body: Option<Object>) -> Result<JsValue, String> {
    let revision = session::revision();
    let result = request(url, method, body).await;
    if revision != session::revision() {
        return Err("The account has changed.".into());
    }
    match result {
        Ok(data) => {
            if method != "GET" {
                CHANGES.set(CHANGES.get().wrapping_add(1));
            }
            Ok(data)
        }
        Err(code) if code.as_f64() == Some(401.) && session::token().is_some() => {
            session::sign_out();
            Err("Your session expired. Sign in again.".into())
        }
        Err(code) if code.as_f64() == Some(429.) => {
            Err("Too many requests. Please wait a moment.".into())
        }
        Err(_) if method == "POST" => {
            Err("Couldn’t confirm the post. Check the discussion before trying again.".into())
        }
        Err(_) => Err("Couldn’t reach the discussion. Try again.".into()),
    }
}

// The original Waline client uses decodeURI on the encoded canonical path.
// Use the same thread key for listing and posting, including Chinese slugs.
fn thread(path: &str) -> Result<String, String> {
    let path: String = js_sys::decode_uri(path)
        .map_err(|_| "Unknown article.")?
        .into();
    if !valid_path(&path) {
        return Err("Unknown article.".into());
    }
    Ok(path)
}

pub async fn list(path: &str, page: u32, sort: &str) -> Result<JsValue, String> {
    let path = js_sys::encode_uri_component(&thread(path)?);
    let url = format!("{ENDPOINT}?path={path}&pageSize=8&page={page}&lang=en-US&sortBy={sort}");
    let key = (url.clone(), session::revision(), CHANGES.get());
    READS
        .with(Rc::clone)
        .work(key, async || send(&url, "GET", None).await)
        .await
}

pub async fn post(
    path: &str,
    body: &str,
    reply: Option<(u32, u32, &str)>,
) -> Result<String, String> {
    let path = thread(path)?;
    if body.trim().is_empty() {
        return Err("Check the article and comment before posting.".into());
    }
    let user = session::user().ok_or("Sign in to post a comment.")?;
    let ua = window().navigator().user_agent().unwrap_or_default();
    let payload = Object::new();
    let set = |key: &str, value: JsValue| {
        Reflect::set(&payload, &key.into(), &value).map_err(|_| "Couldn’t prepare your comment.")
    };
    for (key, value) in [
        ("comment", body),
        ("url", path.as_str()),
        ("nick", &user.nick),
        ("mail", &user.email),
        ("link", &user.url),
        ("ua", &ua),
    ] {
        set(key, value.into())?;
    }
    if let Some((id, root, nick)) = reply {
        if id == 0 || root == 0 {
            return Err("Select a comment to reply to.".into());
        }
        set("pid", id.into())?;
        set("rid", root.into())?;
        set("at", nick.into())?;
    }
    let data = send(&format!("{ENDPOINT}?lang=en-US"), "POST", Some(payload)).await?;
    if !get(&data, "objectId").is_truthy() {
        return Err("Couldn’t confirm the post. Check the discussion before trying again.".into());
    }
    Ok(match get(&data, "status").as_string().as_deref() {
        Some("waiting") => "Your comment is awaiting approval.",
        Some("approved") => "Comment posted.",
        _ => "Comment submitted.",
    }
    .into())
}

pub async fn like(id: u32, value: bool) -> Result<(), String> {
    let payload = Object::new();
    Reflect::set(&payload, &"like".into(), &value.into())
        .map_err(|_| "Couldn’t update the like.")?;
    send(&format!("{ENDPOINT}/{id}?lang=en-US"), "PUT", Some(payload)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_thread_paths_without_queries_or_dot_segments() {
        for path in [
            "/cs/posts/rustseries/rustbasics/",
            "/cs/posts/随笔/",
            "/poetry/posts/folder-01/st000_前言/",
            "/cs/posts/rustseries/",
        ] {
            assert!(valid_path(path));
        }
        for path in [
            "/cs/",
            "/poetry/posts/",
            "/poetry/genres/词/",
            "/poetry/posts/../",
            "/cs/posts//",
            "/cs/posts/../",
            "/cs/posts/x?next=/",
            "/cs/posts/x/#waline/",
            "https://another.site/cs/posts/a/",
        ] {
            assert!(!valid_path(path));
        }
    }
}
