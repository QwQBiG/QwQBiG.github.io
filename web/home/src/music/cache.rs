//! Load a complete audio file for an idle player. The owner checks cancellation
//! before installing a blob URL on the native media element.
use crate::dom::window;
use js_sys::{Array, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortSignal, Blob, Cache, HtmlMediaElement as Audio, HtmlSourceElement, Request, RequestCache,
    RequestInit, Response,
};

pub(super) fn sources(audio: &Audio) -> impl Iterator<Item = HtmlSourceElement> {
    let nodes = audio.children();
    (0..nodes.length()).filter_map(move |i| nodes.item(i)?.dyn_into().ok())
}

async fn audio_blob(response: Response, mime: &str) -> Result<Blob, JsValue> {
    let headers = response.headers();
    let kind = headers
        .get("content-type")?
        .unwrap_or_default()
        .to_ascii_lowercase();
    if response.status() != 200
        || headers.has("content-range")?
        || !(kind.starts_with("audio/")
            || kind.split(';').next() == Some("application/octet-stream"))
    {
        return Err(JsValue::UNDEFINED);
    }
    let blob: Blob = JsFuture::from(response.blob()?).await?.dyn_into()?;
    if blob.size() == 0.0 {
        return Err(JsValue::UNDEFINED);
    }
    blob.slice_with_i32_and_i32_and_content_type(0, blob.size() as i32, mime)
}

fn previous_version(url: &str, old: &str) -> bool {
    // Only evict a version of this same track. Leave other tracks, origins
    // and variations with additional query parameters untouched.
    let versioned = |part: &str| !part.is_empty() && !part.contains('&');
    match (url.split_once("?v="), old.split_once("?v=")) {
        (Some((path, new)), Some((other, prev))) => {
            path == other && new != prev && versioned(new) && versioned(prev)
        }
        _ => false,
    }
}

async fn save(cache: Cache, url: String, blob: Blob) -> Result<(), JsValue> {
    let response = Response::new_with_opt_blob(Some(&blob))?;
    JsFuture::from(cache.put_with_str(&url, &response)).await?;
    let keys = JsFuture::from(cache.keys()).await?;
    for key in Array::from(&keys) {
        let old = key.dyn_into::<Request>()?.url();
        if previous_version(&url, &old) {
            JsFuture::from(cache.delete_with_str(&old)).await?;
        }
    }
    Ok(())
}

pub(super) async fn prepare(
    source: &HtmlSourceElement,
    signal: &AbortSignal,
) -> Result<(Blob, &'static str), JsValue> {
    let url = source.src();
    let mime = source.type_();
    let cache = match window().caches() {
        Ok(storage) if !storage.is_null() && !storage.is_undefined() => {
            JsFuture::from(storage.open("iqwqi-music-v1"))
                .await
                .ok()
                .and_then(|v| v.dyn_into::<Cache>().ok())
        }
        _ => None,
    };
    if let Some(cache) = &cache
        && !signal.aborted()
        && let Ok(hit) = JsFuture::from(cache.match_with_str(&url)).await
        && let Ok(response) = hit.dyn_into::<Response>()
        && let Ok(blob) = audio_blob(response, &mime).await
    {
        return Ok((blob, "cache"));
    }
    if signal.aborted() {
        return Err(JsValue::UNDEFINED);
    }
    let opts = RequestInit::new();
    opts.set_cache(RequestCache::ForceCache);
    opts.set_signal(Some(signal));
    let _ = Reflect::set(&opts, &"priority".into(), &"low".into());
    let response = JsFuture::from(window().fetch_with_str_and_init(&url, &opts)).await?;
    let blob = audio_blob(response.dyn_into()?, &mime).await?;
    if let Some(cache) = cache.filter(|_| !signal.aborted()) {
        let copy = blob.clone();
        spawn_local(async move {
            let _ = save(cache, url, copy).await;
        });
    }
    Ok((blob, "network"))
}

#[cfg(test)]
mod tests {
    use super::previous_version;

    #[test]
    fn cache_cleanup_keeps_other_tracks_and_variants() {
        let url = "https://iqwqi.win/song.mp3?v=new";
        assert!(previous_version(url, "https://iqwqi.win/song.mp3?v=old"));
        for other in [
            url,
            "https://iqwqi.win/song.mp3",
            "https://iqwqi.win/other.mp3?v=old",
            "https://other.win/song.mp3?v=old",
            "https://iqwqi.win/song.mp3?v=old&mix=1",
        ] {
            assert!(!previous_version(url, other));
        }
    }
}
