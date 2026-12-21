//! Recover old mixed-case tag bookmarks only when the tag exists.
//! Keep the 404 links as ordinary navigation, even if the bookmark is malformed.
use js_sys::decode_uri_component;

pub fn recover(keys: &str) -> Option<()> {
    let location = ui::window().location();
    let path = location.pathname().ok()?;
    let raw = path.strip_prefix("/tags/")?;
    let raw = raw.strip_suffix('/').unwrap_or(raw);
    let key = decode_uri_component(raw)
        .ok()?
        .trim()
        .normalize("NFC")
        .to_lower_case();
    let found = keys
        .split_ascii_whitespace()
        .find(|label| decode_uri_component(label).is_ok_and(|decoded| decoded == key))?;
    let target = format!("/tags/{found}/");
    if target != path {
        let query = location.search().ok()?;
        let hash = location.hash().ok()?;
        location.replace(&format!("{target}{query}{hash}")).ok()?;
    }
    Some(())
}
