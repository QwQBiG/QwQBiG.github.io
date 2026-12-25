//! Only a failed, explicit navigation offers an alternate read. Never send a
//! background request to GitHub or replace a working document on a timeout.
use std::cell::Cell;
use ui::{by_id, document, focus, listen};
use web_sys::{Element, HtmlElement};

const REPO: &str = "https://github.com/QwQBiG/QwQBiG.github.io";

thread_local! {
    // A successful visit should not need a DOM query to clear a rare error.
    static OPEN: Cell<Option<HtmlElement>> = const { Cell::new(None) };
}

fn github(source: Option<&str>) -> String {
    match source {
        Some(path) if path.starts_with("cs/posts/") || path.starts_with("poetry/posts/") => {
            format!("{REPO}/blob/main/src/content/{path}")
        }
        _ => format!("{REPO}#readme"),
    }
}

pub(super) fn offer(link: &Element, path: &str) {
    let source = link.get_attribute("data-source");
    let retry = by_id("reader-retry");
    let _ = retry.set_attribute("href", path);
    if let Some(file) = &source {
        let _ = retry.set_attribute("data-source", file);
    } else {
        let _ = retry.remove_attribute("data-source");
    }
    let _ = by_id("reader-direct").set_attribute("href", path);
    let _ = by_id("reader-source").set_attribute("href", &github(source.as_deref()));
    let panel = by_id("reader-recovery");
    panel.set_hidden(false);
    OPEN.set(Some(panel));
    if link.matches(":focus-visible").unwrap_or(false) {
        focus(&retry);
    }
}

pub(super) fn dismiss() {
    if let Some(panel) = OPEN.take() {
        panel.set_hidden(true);
    }
}

pub(super) fn install() {
    if let Some(button) = document().get_element_by_id("reader-dismiss") {
        listen(&button, "click", |_| dismiss());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternate_links_preserve_case_and_escapes_and_never_use_a_foreign_host() {
        for source in [
            "cs/posts/TaoKeSeries/RustBase.md",
            "poetry/posts/folder-01/ST000_%E5%89%8D%E8%A8%80.md",
        ] {
            assert_eq!(
                github(Some(source)),
                format!("{REPO}/blob/main/src/content/{source}")
            );
        }
        for missing in [None, Some(""), Some("//example.org/file.md")] {
            assert_eq!(github(missing), format!("{REPO}#readme"));
        }
    }
}
