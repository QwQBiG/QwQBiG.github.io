//! Only replace the reading surface. The floating nav and animated body stay live.
mod history;
mod prefetch;
mod recovery;
mod transition;

use crate::fetch;
pub(crate) use history::{remember_query, saved_query};
pub use prefetch::mount;
use std::cell::{Cell, RefCell};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlAnchorElement, MouseEvent};

thread_local! {
    static INTENT: Cell<u32> = const { Cell::new(0) };
    // Keep the destination reserved through the transition's deferred commit.
    // A second click must not consume a bundled Next twice or restart its read.
    static TARGET: RefCell<Option<String>> = const { RefCell::new(None) };
    static BUSY_LINK: Cell<Option<Element>> = const { Cell::new(None) };
}

const SECTIONS: [&str; 7] = [
    "/cs/",
    "/poetry/",
    "/tags/",
    "/series/",
    "/archives/",
    "/projects/",
    "/search/",
];

// The public links encode plus signs in tag keys, while canonical URLs
// use literal plus signs. Never treat a space or a slash as a separator here.
fn canonical(path: &str) -> String {
    if path.starts_with("/tags/") {
        let path = path.replace("%2B", "+").replace("%2b", "+");
        format!("https://iqwqi.win{path}")
    } else {
        format!("https://iqwqi.win{path}")
    }
}

fn reader_path(path: &str) -> bool {
    path.ends_with('/')
        && !path.contains(['?', '#'])
        && (SECTIONS.contains(&path)
            || ["/tags/", "/projects/"].iter().any(|prefix| {
                path.strip_prefix(prefix)
                    .and_then(|key| key.strip_suffix('/'))
                    .is_some_and(|key| !matches!(key, "" | "." | "..") && !key.contains('/'))
            })
            || ["/cs/posts/", "/poetry/posts/", "/poetry/genres/"]
                .iter()
                .any(|prefix| path.starts_with(prefix) && path.len() > prefix.len()))
}

fn anchor(event: &Event) -> Option<Element> {
    event
        .target()?
        .dyn_into::<Element>()
        .ok()?
        .closest("a[href]")
        .ok()?
}

fn link_path(el: Element) -> Option<String> {
    let link = el.dyn_into::<HtmlAnchorElement>().ok()?;
    let path = link.pathname();
    if !link.target().is_empty()
        || link.has_attribute("download")
        || !link.search().is_empty()
        || !link.hash().is_empty()
        || link.origin() != window().location().origin().ok()?
        || !reader_path(&path)
        || history::is_current(&path)
    {
        return None;
    }
    Some(path)
}

fn advance() -> u32 {
    let id = INTENT.get().wrapping_add(1);
    INTENT.set(id);
    id
}

fn navigating() -> bool {
    TARGET.with_borrow(Option::is_some)
}

fn begin(path: &str) -> Option<u32> {
    if TARGET.with_borrow(|target| target.as_deref() == Some(path)) {
        return None;
    }
    clear_wait();
    TARGET.set(Some(path.to_owned()));
    Some(advance())
}

fn finish(id: u32) -> bool {
    if INTENT.get() != id || TARGET.take().is_none() {
        return false;
    }
    clear_wait();
    true
}

fn waiting(link: &Element) {
    let _ = link.set_attribute("aria-busy", "true");
    BUSY_LINK.set(Some(link.clone()));
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("data-reader-loading", "");
    }
}

fn clear_wait() {
    if let Some(link) = BUSY_LINK.take() {
        let _ = link.remove_attribute("aria-busy");
        if let Some(root) = document().document_element() {
            let _ = root.remove_attribute("data-reader-loading");
        }
    }
}

fn interrupt() {
    recovery::dismiss();
    finish(INTENT.get());
    advance();
    fetch::cancel_other_pages("", None);
}

fn history_changed(same_visit: bool) {
    // A native heading jump can fire popstate. Preserve even a pending
    // speculative read, unless the jump supersedes an explicit navigation.
    if !same_visit || navigating() {
        interrupt();
        prefetch::clear();
    }
}

fn click(event: Event) {
    let Some(m) = event.dyn_ref::<MouseEvent>() else {
        return;
    };
    if m.default_prevented()
        || m.button() != 0
        || m.alt_key()
        || m.shift_key()
        || m.ctrl_key()
        || m.meta_key()
    {
        return;
    }
    let Some(link) = anchor(&event) else {
        return;
    };
    let Some(path) = link_path(link.clone()) else {
        return;
    };
    event.prevent_default();
    let Some(id) = begin(&path) else {
        return;
    };
    recovery::dismiss();
    let (cached, following) = prefetch::take(&path);
    fetch::cancel_other_pages(&path, following.as_deref());
    let request = cached.is_none().then(|| {
        waiting(&link);
        prefetch::promote(&link, &path)
    });
    // Give the small search document a head start on slow links. A fast
    // response mounts immediately and never waits for this optional hint.
    if request.is_some() && path == "/search/" {
        const DOCUMENT_LEAD_MS: i32 = 85;
        let prepare = Closure::once_into_js(move || {
            if INTENT.get() == id && navigating() {
                crate::modules::prepare_search();
            }
        });
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(
            prepare.unchecked_ref(),
            DOCUMENT_LEAD_MS,
        );
    }
    spawn_local(async move {
        let text = match request {
            Some(read) => read.body().await,
            None => cached.ok_or(fetch::Failure::FullPage),
        };
        if INTENT.get() != id {
            return;
        }
        // Exclude the wait indicator from the outgoing snapshot and Back cache.
        clear_wait();
        match text {
            Ok(body) if history::open(&path, &body, id).is_some() => return,
            Err(fetch::Failure::Unavailable) => {
                finish(id);
                recovery::offer(&link, &path);
                return;
            }
            _ => {}
        }
        // Missing payload, incompatible build, or History API unavailable.
        finish(id);
        let _ = window().location().assign(&path);
    });
}

pub fn install() {
    INTENT.set(history::install());
    recovery::install();
    prefetch::install();
    listen(&document(), "click", click);
    listen(&window(), "popstate", |_| history::traverse());
    listen(&window(), "pagehide", |_| interrupt());
}

#[cfg(test)]
mod tests {
    use super::{INTENT, begin, canonical, finish, interrupt, navigating, reader_path};

    #[test]
    fn repeated_clicks_share_a_visit_until_commit_and_stale_commits_leave_it_alone() {
        let a = begin("a").unwrap();
        assert_eq!(begin("a"), None);
        assert_eq!(INTENT.get(), a);
        let b = begin("b").unwrap();
        let latest = begin("a").unwrap();
        assert!(!finish(a));
        assert!(!finish(b));
        assert!(navigating());
        assert_eq!(begin("a"), None);
        assert!(finish(latest));
        assert!(!finish(latest));
        assert!(!navigating());
        let retry = begin("a").unwrap();
        interrupt();
        assert!(!finish(retry));
        assert!(!navigating());
    }

    #[test]
    fn tag_canonicals_only_decode_plus_signs() {
        for key in ["c++", "c%2B%2B", "c%2b%2b"] {
            assert_eq!(
                canonical(&format!("/tags/{key}/")),
                "https://iqwqi.win/tags/c++/"
            );
        }
        assert_eq!(
            canonical("/tags/github%20pages/"),
            "https://iqwqi.win/tags/github%20pages/"
        );
        assert_eq!(
            canonical("/tags/%E8%AF%8D/"),
            "https://iqwqi.win/tags/%E8%AF%8D/"
        );
        assert_eq!(
            canonical("/cs/posts/x%2B/"),
            "https://iqwqi.win/cs/posts/x%2B/"
        );
    }

    #[test]
    fn only_routes_with_a_shared_reader_surface_swap_in_place() {
        for path in [
            "/cs/",
            "/cs/posts/rustseries/rustbasics/",
            "/poetry/",
            "/poetry/posts/first/",
            "/poetry/genres/%E8%AF%8D/",
            "/series/",
            "/projects/",
            "/projects/car-sales/",
            "/search/",
            "/archives/",
            "/tags/",
            "/tags/c%2B%2B/",
            "/tags/github%20pages/",
            "/tags/%E8%AF%8D/",
        ] {
            assert!(reader_path(path), "{path}");
        }
        for path in [
            "/poetry",
            "/poetry/genres/",
            "/poetry/posts/",
            "/poetry/tags/abc/",
            "/tags",
            "/tags//",
            "/tags/rust/other/",
            "/series/other/",
            "/projects",
            "/projects//",
            "/projects/garden",
            "/projects/garden/demo/",
            "/projects/java/car-sales-management-system/",
            "/garden/",
            "/friends/",
            "/archives/#year-2026",
            "/archives/2026/",
            "/calendar/",
            "/",
        ] {
            assert!(!reader_path(path), "{path}");
        }
    }
}
