//! Waline handles passwords and OAuth in its own window. Only accept a result
//! from the exact window we opened, while it is on the configured origin.
use crate::api::get;
use js_sys::{JSON, Object, Reflect};
use std::cell::{Cell, RefCell};
use ui::{listen, query, window};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{MessageEvent, Storage, StorageEvent, Window};

const ORIGIN: &str = "https://waline.iqwqi.win";
const KEY: &str = "WALINE_USER";

#[derive(Clone, PartialEq, Eq)]
pub struct User {
    pub id: u32,
    pub nick: String,
    pub avatar: String,
    pub email: String,
    pub url: String,
    pub admin: bool,
}

#[derive(PartialEq, Eq)]
struct Account {
    user: User,
    token: String,
}

thread_local! {
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
    static CURRENT: RefCell<Option<Account>> = const { RefCell::new(None) };
    static POPUP: RefCell<Option<Window>> = const { RefCell::new(None) };
    static REVISION: Cell<u32> = const { Cell::new(0) };
}

pub fn user() -> Option<User> {
    CURRENT.with_borrow(|current| current.as_ref().map(|a| a.user.clone()))
}

pub fn token() -> Option<String> {
    CURRENT.with_borrow(|current| current.as_ref().map(|a| a.token.clone()))
}

pub fn revision() -> u32 {
    REVISION.get()
}

fn replace(account: Option<Account>) {
    if CURRENT.with_borrow(|current| *current == account) {
        return;
    }
    POPUP.take();
    CURRENT.set(account);
    REVISION.set(revision().wrapping_add(1));
    crate::session_changed();
}

pub fn safe_avatar(url: &str) -> bool {
    url.len() <= 2048
        && !url
            .bytes()
            .any(|b| b.is_ascii_control() || matches!(b, b' ' | b'\\'))
        && url
            .strip_prefix("https://")
            .and_then(|tail| tail.split_once('/'))
            .is_some_and(|(host, _)| {
                matches!(
                    host,
                    "avatars.githubusercontent.com"
                        | "iqwqi.win"
                        | "waline.iqwqi.win"
                        | "avatar.75cdn.work"
                        | "thirdqq.qlogo.cn"
                        | "cravatar.cn"
                )
            })
}

// Restrict the stored value to a single RFC 6750 bearer token before it
// reaches an Authorization header. Only Waline can authorize a request.
fn valid_token(value: &str) -> bool {
    let unpadded = value.trim_end_matches('=');
    !unpadded.is_empty()
        && value.len() <= 4096
        && unpadded
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/".contains(&b))
}

fn parse(data: &JsValue) -> Option<Account> {
    let text = |key| get(data, key).as_string().unwrap_or_default();
    let token = text("token");
    let nick = text("display_name");
    if !valid_token(&token) || nick.trim().is_empty() || nick.len() > 512 {
        return None;
    }
    let raw = get(data, "objectId");
    let id = if let Some(n) = raw.as_f64() {
        if n.fract() != 0.0 || n > u32::MAX as f64 {
            return None;
        }
        n as u32
    } else {
        raw.as_string()?.parse::<u32>().ok()?
    };
    if id == 0 {
        return None;
    }
    let mut avatar = text("avatar");
    if !safe_avatar(&avatar) {
        avatar.clear();
    }
    Some(Account {
        user: User {
            id,
            nick,
            avatar,
            email: text("email"),
            url: text("url"),
            admin: text("type") == "administrator",
        },
        token,
    })
}

fn local() -> Option<Storage> {
    window().local_storage().ok().flatten()
}

fn session() -> Option<Storage> {
    window().session_storage().ok().flatten()
}

fn read(storage: Option<Storage>) -> Option<Account> {
    let value = storage?.get_item(KEY).ok()??;
    parse(&JSON::parse(&value).ok()?)
}

fn restore() -> Option<Account> {
    let Some(account) = read(local()) else {
        return read(session());
    };
    // A remembered login in another tab supersedes any tab-only identity.
    // Leaving the old one here would resurrect it after signing out.
    if let Some(store) = session() {
        let _ = store.remove_item(KEY);
    }
    Some(account)
}

fn clear() {
    for store in [local(), session()].into_iter().flatten() {
        let _ = store.remove_item(KEY);
    }
}

// Keep the client-compatible schema, but do not persist additional data
// from the admin application. Unchecked Remember me is per-tab.
fn save(account: &Account, remember: bool) {
    clear();
    let user = &account.user;
    let data = Object::new();
    for (key, value) in [
        ("objectId", JsValue::from(user.id)),
        ("display_name", JsValue::from_str(&user.nick)),
        ("avatar", JsValue::from_str(&user.avatar)),
        ("email", JsValue::from_str(&user.email)),
        ("url", JsValue::from_str(&user.url)),
        (
            "type",
            JsValue::from_str(if user.admin { "administrator" } else { "guest" }),
        ),
        ("token", JsValue::from_str(&account.token)),
        ("remember", JsValue::from_bool(remember)),
    ] {
        let _ = Reflect::set(&data, &key.into(), &value);
    }
    let Some(value) = JSON::stringify(&data).ok().and_then(|s| s.as_string()) else {
        return;
    };
    if remember && local().is_some_and(|store| store.set_item(KEY, &value).is_ok()) {
        return;
    }
    if let Some(store) = session() {
        let _ = store.set_item(KEY, &value);
    }
}

fn receive(event: MessageEvent) {
    if event.origin() != ORIGIN {
        return;
    }
    let Some(source) = event.source() else { return };
    if !POPUP.with_borrow(|popup| popup.as_ref().is_some_and(|w| Object::is(w, &source))) {
        return;
    }
    let message = event.data();
    if get(&message, "type").as_string().as_deref() != Some("userInfo") {
        return;
    }
    let data = get(&message, "data");
    let Some(account) = parse(&data) else { return };
    if let Some(popup) = POPUP.take() {
        let _ = popup.close();
    }
    save(&account, get(&data, "remember").as_bool() == Some(true));
    replace(Some(account));
}

pub fn install() {
    if INSTALLED.replace(true) {
        return;
    }
    CURRENT.set(restore());
    let win = window();
    listen(&win, "message", |event| {
        if let Ok(message) = event.dyn_into::<MessageEvent>() {
            receive(message);
        }
    });
    listen(&win, "storage", |event| {
        if let Ok(change) = event.dyn_into::<StorageEvent>()
            && change.key().is_none_or(|key| key == KEY)
        {
            replace(restore());
        }
    });
    listen(&win, "pageshow", |event| {
        if get(&event, "persisted").as_bool() == Some(true) {
            replace(restore());
        }
    });
}

/// Call directly from the sign-in gesture. A mobile browser may open a
/// regular tab. Both paths need window.opener to deliver the result.
pub fn sign_in() -> bool {
    if let Some(popup) = POPUP.take()
        && popup.closed() == Ok(false)
        && popup.focus().is_ok()
    {
        POPUP.set(Some(popup));
        return true;
    }
    let url = format!("{ORIGIN}/ui/login?lng=en-US");
    let win = window();
    let opened = if query("(pointer: coarse)").matches() {
        win.open_with_url_and_target(&url, "_blank")
    } else {
        win.open_with_url_and_target_and_features(
            &url,
            "_blank",
            "popup=yes,width=1024,height=660,resizable=yes,scrollbars=yes",
        )
    };
    let Ok(Some(popup)) = opened else {
        return false;
    };
    POPUP.set(Some(popup));
    true
}

pub fn sign_out() {
    POPUP.take();
    clear();
    replace(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_avatar_paths_on_trusted_https_hosts() {
        assert!(safe_avatar(
            "https://avatars.githubusercontent.com/u/42?v=4"
        ));
        assert!(safe_avatar("https://iqwqi.win/avatar.webp"));
        for url in [
            "http://iqwqi.win/a",
            "//iqwqi.win/a",
            "https://iqwqi.win.example.org/a",
            "https://iqwqi.win@example.org/a",
            "https://iqwqi.win:8042/a",
            "https://example.org/?https://iqwqi.win/a",
            "data:image/svg+xml,<svg/>",
            "https://iqwqi.win/a\n",
        ] {
            assert!(!safe_avatar(url));
        }
    }

    #[test]
    fn accepts_only_a_single_bounded_bearer_value() {
        assert!(valid_token("test.a-_~.b+/=="));
        for token in ["", "=", "a b", "a=b", "a\r\nX: b", "Bearer test", "å"] {
            assert!(!valid_token(token));
        }
        assert!(!valid_token(&"x".repeat(4097)));
    }
}
