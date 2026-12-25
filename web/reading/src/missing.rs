//! Recover old sales and mixed-case tag bookmarks. The HTML links stay
//! usable even if a bookmark is malformed or a redirect fails.
use js_sys::decode_uri_component;

pub fn sales_bookmark(target: &str) -> Option<()> {
    if !target.starts_with("https://cars.iqwqi.win/projects/java/car-sales-management-system/") {
        return None;
    }
    let location = ui::window().location();
    let query = location.search().ok()?;
    let hash = location.hash().ok()?;
    location.replace(&format!("{target}{query}{hash}")).ok()
}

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
