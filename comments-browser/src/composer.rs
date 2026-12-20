//! One composer per article. Keep drafts in this tab and never fetch images
//! or send text to Waline until the author explicitly posts.
mod attachment;
mod sheet;

use crate::{api, session};
use std::cell::RefCell;
use ui::{by_id, document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlDialogElement, HtmlElement, HtmlTextAreaElement, KeyboardEvent};

thread_local! {
    // Different history entries may refer to the same discussion and draft.
    static POSTING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn editor() -> HtmlTextAreaElement {
    by_id("comment-text").unchecked_into()
}

fn path() -> String {
    by_id("waline")
        .get_attribute("data-path")
        .unwrap_or_default()
}

fn status(message: &str) {
    by_id("comment-status").set_text_content(Some(message));
    by_id("composer-fallback").set_hidden(true);
}

fn draft_key() -> String {
    let target = by_id("comment-reply")
        .get_attribute("data-id")
        .unwrap_or_default();
    format!("iqwqi.comment.v1:{}#{target}", path())
}

fn save_draft(key: &str, text: &str) {
    if let Ok(Some(store)) = window().session_storage() {
        if text.is_empty() {
            let _ = store.remove_item(key);
        } else {
            let _ = store.set_item(key, text);
        }
    }
}

fn saved_draft(key: &str) -> String {
    window()
        .session_storage()
        .ok()
        .flatten()
        .and_then(|store| store.get_item(key).ok().flatten())
        .unwrap_or_default()
}

fn restore_draft() {
    let text = saved_draft(&draft_key());
    editor().set_value(&text);
    preview(false);
    count(&text);
}

// Count words in the source, excluding the attachment's encoded data.
fn words(text: &str) -> usize {
    let mut previous = false;
    let mut total = 0;
    for ch in text.chars() {
        let han = matches!(ch, '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{323af}');
        let word = ch.is_ascii_alphanumeric()
            || matches!(ch, '_' | '\u{c0}'..='\u{24f}' | '\u{400}'..='\u{4ff}');
        if han || (word && !previous) {
            total += 1;
        }
        previous = word;
    }
    total
}

fn count(text: &str) {
    let n = words(text);
    let unit = if n == 1 { "word" } else { "words" };
    by_id("comment-words").set_text_content(Some(&format!("{n} {unit}")));
    update_submit();
}

fn busy() -> bool {
    by_id("comment-box").has_attribute("aria-busy")
}

fn update_submit() {
    let button = by_id("comment-send");
    let signed_in = !by_id("comment-profile").hidden();
    let empty = editor().value().trim().is_empty() && by_id("comment-attachment").hidden();
    let _ = button.toggle_attribute_with_force("disabled", busy() || (signed_in && empty));
    let _ = button.class_list().toggle_with_force("primary", signed_in);
    let label = match (signed_in, by_id("comment-reply").hidden()) {
        (false, _) => "Sign in",
        (true, false) => "Post reply",
        (true, true) => "Post comment",
    };
    button.set_text_content(Some(label));
}

fn set_busy(active: bool) {
    let panel = by_id("comment-box");
    if active {
        let _ = panel.set_attribute("aria-busy", "true");
    } else {
        let _ = panel.remove_attribute("aria-busy");
    }
    editor().set_read_only(active);
    for id in [
        "comment-image",
        "comment-attach",
        "comment-remove-image",
        "comment-cancel",
        "comment-sign-out",
    ] {
        let _ = by_id(id).toggle_attribute_with_force("disabled", active);
    }
    update_submit();
}

fn preview(on: bool) {
    let preview = by_id("comment-preview-body");
    let button = by_id("comment-preview");
    let _ = button.set_attribute("aria-pressed", if on { "true" } else { "false" });
    button.set_title(if on { "Edit" } else { "Preview" });
    editor().set_hidden(on);
    preview.set_hidden(!on);
    // The discussion reader displays plain text and local raster images.
    // User-supplied tags and links must never become live DOM in the preview.
    preview.set_text_content(if on { Some(editor().value()) } else { None }.as_deref());
}

// The reader caches detached DOM trees. Leave completion on that exact
// editor so back navigation can settle it without touching the visible one.
fn finish(field: &HtmlTextAreaElement, message: &str, posted: bool) {
    let _ = field.set_attribute("data-result", message);
    let _ = field.toggle_attribute_with_force("data-posted", posted);
    if field.is_connected() {
        settle();
    }
}

fn settle() {
    let field = editor();
    if let Some(message) = field.get_attribute("data-result") {
        let _ = field.remove_attribute("data-result");
        set_busy(false);
        if field.has_attribute("data-posted") {
            let _ = field.remove_attribute("data-posted");
            clear_reply();
            sheet::close();
        }
        status(&message);
    }
}

fn clear_reply() {
    let target = by_id("comment-reply");
    for key in ["data-id", "data-root", "data-nick"] {
        let _ = target.remove_attribute(key);
    }
    target.set_hidden(true);
    by_id("comment-replying").set_text_content(None);
    by_id("comment-heading").set_text_content(Some("Write a comment"));
    attachment::clear();
    restore_draft();
}

pub fn reply(id: u32, root: u32, nick: &str) {
    if busy() {
        return;
    }
    let target = by_id("comment-reply");
    let id = id.to_string();
    let changed = target.get_attribute("data-id").as_deref() != Some(id.as_str());
    let _ = target.set_attribute("data-id", &id);
    let _ = target.set_attribute("data-root", &root.to_string());
    let _ = target.set_attribute("data-nick", nick);
    by_id("comment-replying").set_text_content(Some(&format!("Replying to @{nick}")));
    by_id("comment-heading").set_text_content(Some("Write a reply"));
    target.set_hidden(false);
    if changed {
        attachment::clear();
        restore_draft();
    }
    status("");
    sheet::focus();
}

fn response_target() -> Option<(u32, u32, String)> {
    let target = by_id("comment-reply");
    Some((
        target.get_attribute("data-id")?.parse().ok()?,
        target.get_attribute("data-root")?.parse().ok()?,
        target.get_attribute("data-nick")?,
    ))
}

fn send() {
    if busy() {
        return;
    }
    status("");
    if session::token().is_none() || session::user().is_none() {
        if !session::sign_in() {
            status("Allow pop-ups to sign in, or open the original discussion.");
            let link = by_id("composer-fallback");
            let _ = link.set_attribute("href", &format!("https://iqwqi.win{}#waline", path()));
            link.set_hidden(false);
        }
        return;
    }
    let mut body = editor().value();
    if let Some(src) = by_id("comment-thumbnail").get_attribute("src") {
        body.push_str("\n\n![Image](");
        body.push_str(&src);
        body.push(')');
    }
    if body.trim().is_empty() {
        return;
    }
    let reply = response_target();
    let path = path();
    let field = editor();
    let key = draft_key();
    let revision = session::revision();
    if POSTING.with_borrow(|keys| keys.contains(&key)) {
        status("This comment is already being posted.");
        return;
    }
    POSTING.with_borrow_mut(|keys| keys.push(key.clone()));
    set_busy(true);
    status("Posting…");
    spawn_local(async move {
        let target = reply
            .as_ref()
            .map(|(id, root, nick)| (*id, *root, nick.as_str()));
        let result = api::post(&path, &body, target).await;
        POSTING.with_borrow_mut(|keys| keys.retain(|pending| pending != &key));
        // Session changes already reset the live controls in mount().
        if session::revision() != revision {
            return;
        }
        match result {
            Ok(message) => {
                let original = field.value();
                if saved_draft(&key) == original {
                    save_draft(&key, "");
                }
                let current = field.is_connected();
                finish(&field, &message, true);
                if current {
                    crate::refresh();
                } else if document().get_element_by_id("comment-composer").is_some()
                    && draft_key() == key
                {
                    // The same route may also be open in a fresh history entry.
                    if !busy()
                        && editor().value() == original
                        && by_id("comment-attachment").hidden()
                    {
                        restore_draft();
                        status(&message);
                    }
                    crate::refresh();
                }
            }
            Err(message) => finish(&field, &message, false),
        }
    });
}

fn action(event: Event) {
    let Some(target) = event
        .target()
        .and_then(|node| node.dyn_into::<Element>().ok())
    else {
        return;
    };
    let Ok(Some(button)) = target.closest("#comment-composer button") else {
        return;
    };
    if button.has_attribute("disabled") {
        return;
    }
    match button.id().as_str() {
        "comment-open" => sheet::focus(),
        "comment-done" => sheet::close(),
        "comment-view" => {
            let _ = by_id("comment-portrait")
                .unchecked_into::<HtmlDialogElement>()
                .show_modal();
        }
        "comment-close" => by_id("comment-portrait")
            .unchecked_into::<HtmlDialogElement>()
            .close(),
        "comment-sign-out" => {
            save_draft(&draft_key(), "");
            clear_reply();
            session::sign_out();
            status("");
        }
        "comment-send" => send(),
        "comment-cancel" => {
            clear_reply();
            status("");
            let _ = editor().focus();
        }
        "comment-attach" => by_id("comment-image").click(),
        "comment-remove-image" => {
            attachment::clear();
            status("");
            update_submit();
        }
        "comment-preview" => preview(!editor().hidden()),
        _ => (),
    }
}

// A native file picker dispatches click again, and showModal() may dispatch
// focusin immediately. Keep the original user gesture and allow re-entry.
fn listen_reentrant(event: &str, handler: fn(Event)) {
    let callback = Closure::<dyn Fn(Event)>::new(handler).into_js_value();
    let _ = document().add_event_listener_with_callback(event, callback.unchecked_ref());
}

pub fn install() {
    listen_reentrant("click", action);
    listen(&document(), "keydown", |ev| {
        if let Some(key) = ev.dyn_ref::<KeyboardEvent>()
            && (key.meta_key() || key.ctrl_key())
            && key.key() == "Enter"
            && !key.repeat()
            && !key.is_composing()
            && ev
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .is_some_and(|el| el.id() == "comment-text")
            && !by_id("comment-profile").hidden()
        {
            ev.prevent_default();
            send();
        }
    });
    listen(&document(), "input", |ev| {
        if ev
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .is_some_and(|el| el.id() == "comment-text")
        {
            let text = editor().value();
            save_draft(&draft_key(), &text);
            status("");
            count(&text);
        }
    });
    attachment::install();
    sheet::install();
}

pub fn mount() {
    let Ok(Some(root)) = document().query_selector("#waline [data-composer]") else {
        return;
    };
    let root: HtmlElement = root.unchecked_into();
    sheet::mount();
    if root.hidden() {
        restore_draft();
        root.set_hidden(false);
    }
    let user = session::user();
    let profile = by_id("comment-profile");
    let previous = profile.get_attribute("data-user");
    let current = user.as_ref().map(|u| u.id.to_string()).unwrap_or_default();
    let revision = session::revision().to_string();
    if profile.get_attribute("data-revision").as_deref() != Some(revision.as_str()) {
        status("");
        set_busy(false);
        if previous.is_some_and(|id| !id.is_empty() && id != current) {
            if current.is_empty() {
                // A 401 must leave text, reply target and attachment intact.
                status("Sign in again to post your comment.");
            } else {
                save_draft(&draft_key(), "");
                clear_reply();
            }
            by_id("comment-portrait")
                .unchecked_into::<HtmlDialogElement>()
                .close();
        }
        let _ = profile.set_attribute("data-user", &current);
        let _ = profile.set_attribute("data-revision", &revision);
    }
    profile.set_hidden(user.is_none());
    let (nick, avatar) = user.map(|u| (u.nick, u.avatar)).unwrap_or_default();
    by_id("comment-name").set_text_content(Some(&nick));
    for id in ["comment-photo", "comment-full-photo"] {
        let img = by_id(id);
        if avatar.is_empty() {
            let _ = img.remove_attribute("src");
        } else {
            let _ = img.set_attribute("src", &avatar);
            let _ = img.set_attribute("alt", &format!("{nick}’s profile picture"));
        }
        img.set_hidden(avatar.is_empty());
    }
    by_id("comment-view").set_hidden(avatar.is_empty());
    settle();
    update_submit();
}

#[cfg(test)]
mod tests {
    #[test]
    fn count_mixed_sources() {
        assert_eq!(super::words("Rust Web，评论！"), 4);
        assert_eq!(super::words("  "), 0);
        assert_eq!(super::words("Código"), 1);
    }
}
