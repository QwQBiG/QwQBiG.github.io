//! Waline embeds small raster images as data URLs in the posted Markdown.
//! Keep the payload out of the text field and session storage.
use super::{busy, editor, finish, set_busy, status};
use ui::{by_id, document, listen};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    ClipboardEvent, DragEvent, Event, File, FileReader, HtmlImageElement, HtmlInputElement,
};

const MAX_BYTES: f64 = 128_000.;

pub(super) fn clear() {
    let _ = by_id("comment-thumbnail").remove_attribute("src");
    by_id("comment-attachment").set_hidden(true);
}

fn raster(data: &str) -> bool {
    data.starts_with("data:image/png;base64,iVBORw0KGgo")
        || data.starts_with("data:image/jpeg;base64,/9j/")
        || data.starts_with("data:image/webp;base64,UklGR")
}

async fn decodable(src: &str) -> bool {
    if !raster(src) {
        return false;
    }
    let Ok(image) = HtmlImageElement::new() else {
        return false;
    };
    image.set_src(src);
    JsFuture::from(image.decode()).await.is_ok()
}

fn attach(file: File) {
    if busy() {
        return;
    }
    if file.size() > MAX_BYTES
        || !matches!(
            file.type_().as_str(),
            "image/png" | "image/jpeg" | "image/webp"
        )
    {
        status("Choose a PNG, JPEG or WebP image up to 128 KB.");
        return;
    }
    let Ok(reader) = FileReader::new() else {
        status("This browser can’t read that image.");
        return;
    };
    if reader.read_as_data_url(&file).is_err() {
        status("This image couldn’t be read.");
        return;
    }
    set_busy(true);
    status("Reading image…");
    let field = editor();
    let thumbnail = by_id("comment-thumbnail");
    let attachment = by_id("comment-attachment");
    let revision = crate::session::revision();
    let complete = Closure::once_into_js(move |event: Event| {
        let data = event
            .target()
            .and_then(|t| t.dyn_into::<FileReader>().ok())
            .and_then(|r| r.result().ok())
            .and_then(|value| value.as_string())
            .unwrap_or_default();
        spawn_local(async move {
            let valid = decodable(&data).await;
            if crate::session::revision() != revision {
                return;
            }
            if valid {
                let _ = thumbnail.set_attribute("src", &data);
                attachment.set_hidden(false);
                finish(&field, "", false);
            } else {
                finish(&field, "This image couldn’t be read.", false);
            }
        });
    });
    reader.set_onloadend(Some(complete.unchecked_ref()));
}

pub(super) fn install() {
    listen(&document(), "change", |event| {
        let Some(input) = event
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        if input.id() == "comment-image"
            && let Some(file) = input.files().and_then(|files| files.item(0))
        {
            input.set_value("");
            attach(file);
        }
    });
    for name in ["paste", "drop", "dragover"] {
        listen(&document(), name, move |event| {
            let Some(target) = event
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            if !matches!(target.closest("#comment-box .wl-panel"), Ok(Some(_))) {
                return;
            }
            if name == "dragover" {
                event.prevent_default();
                return;
            }
            let transfer = if name == "paste" {
                event
                    .dyn_ref::<ClipboardEvent>()
                    .and_then(ClipboardEvent::clipboard_data)
            } else {
                event
                    .dyn_ref::<DragEvent>()
                    .and_then(DragEvent::data_transfer)
            };
            if let Some(file) = transfer
                .and_then(|t| t.files())
                .and_then(|files| files.item(0))
            {
                event.prevent_default();
                attach(file);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_local_raster_headers() {
        assert!(super::raster("data:image/png;base64,iVBORw0KGgoAAA"));
        assert!(!super::raster("data:image/png;base64,PHN2Zy8+"));
        assert!(!super::raster("data:image/svg+xml;base64,PHN2Zy8+"));
        assert!(!super::raster("https://example.org/photo.jpg"));
    }
}
