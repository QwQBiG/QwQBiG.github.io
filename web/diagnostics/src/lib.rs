mod probe;
mod report;
mod timing;

use probe::Probe;
use report::{Report, ms};
use ui::{by_id, document, focus, listen, window};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlInputElement, HtmlTextAreaElement};

const HINT: &str = "Keep this tab visible until the check finishes.";

fn leave_preview() {
    by_id("screen").set_text_content(None);
    by_id("stage").set_hidden(true);
    by_id("panel").set_hidden(false);
}

fn stop(reason: &str) {
    if !by_id("stage").hidden() {
        // Detaching also invalidates the running task, even if another
        // check starts before the next animation frame.
        leave_preview();
        by_id("note").set_inner_text(reason);
        focus(&by_id("start"));
    }
}

fn field() -> HtmlTextAreaElement {
    by_id("report").unchecked_into()
}

fn finish(report: Report, result: &str) {
    leave_preview();
    by_id("setup").set_hidden(true);
    by_id("results").set_hidden(false);
    let outcome = by_id("outcome");
    outcome.set_inner_text(&format!("{} · {result}", report.network));
    let home = report.home.as_ref();
    for (id, value) in [
        ("first-byte", home.and_then(|h| h.ttfb)),
        ("home-ready", home.and_then(|h| h.ready)),
        ("median", report.median()),
    ] {
        by_id(id).set_inner_text(&ms(value));
    }
    by_id("switches").set_hidden(report.switches.is_empty());
    let list = by_id("times");
    list.set_text_content(None);
    let max = report
        .switches
        .iter()
        .map(|s| s.elapsed)
        .max()
        .unwrap_or(1)
        .max(1);
    for (index, sample) in report.switches.iter().enumerate() {
        let row = document().create_element("li").unwrap();
        row.set_text_content(Some(&format!("#{}", index + 1)));
        let bar = document().create_element("meter").unwrap();
        let _ = bar.set_attribute("aria-hidden", "true");
        let _ = bar.set_attribute("max", &max.to_string());
        let _ = bar.set_attribute("value", &sample.elapsed.to_string());
        let value = document().create_element("span").unwrap();
        value.set_text_content(Some(&ms(Some(sample.elapsed))));
        let _ = row.append_child(&bar);
        let _ = row.append_child(&value);
        let _ = list.append_child(&row);
    }
    field().set_value(&report.text(result));
    let _ = by_id("details").remove_attribute("open");
    by_id("copy-status").set_inner_text("Only you can share this report.");
    outcome.scroll_into_view();
    focus(&outcome);
}

fn start() {
    if !by_id("stage").hidden() || document().hidden() {
        return;
    }
    let wifi: HtmlInputElement = by_id("wifi").unchecked_into();
    let mut report = Report {
        network: if wifi.checked() { "Wi-Fi" } else { "5G" },
        ..Report::default()
    };
    by_id("panel").set_hidden(true);
    by_id("stage").set_hidden(false);
    focus(&by_id("stop"));
    spawn_local(async move {
        let mut probe = match Probe::new() {
            Ok(probe) => probe,
            Err(message) => return stop(message),
        };
        let result = probe.run(&mut report).await;
        if probe.connected() {
            let phase = by_id("phase").inner_text();
            let status = match result {
                Ok(()) => "Complete".to_owned(),
                Err(error) => format!("{phase} · {error}"),
            };
            finish(report, &status);
        }
    });
}

async fn copy() {
    let value = field().value();
    let clipboard = window().navigator().clipboard();
    let copied = !clipboard.is_undefined()
        && !clipboard.is_null()
        && js_sys::Reflect::get(&clipboard, &"writeText".into())
            .is_ok_and(|method| method.is_function())
        && JsFuture::from(clipboard.write_text(&value)).await.is_ok();
    let status = by_id("copy-status");
    if copied {
        status.set_inner_text("Report copied.");
    } else {
        let _ = by_id("details").set_attribute("open", "");
        let text = field();
        let _ = text.focus();
        text.select();
        status.set_inner_text("Select and copy the report below.");
    }
}

#[wasm_bindgen(start)]
pub fn mount() {
    listen(&by_id("start"), "click", |_| start());
    listen(&by_id("stop"), "click", |_| {
        stop("Check stopped. Start again when ready.")
    });
    listen(&document(), "visibilitychange", |_| {
        if document().hidden() {
            stop("Check interrupted. Keep this tab visible and try again.");
        }
    });
    listen(&by_id("copy"), "click", |_| spawn_local(copy()));
    listen(&by_id("reset"), "click", |_| {
        by_id("results").set_hidden(true);
        by_id("setup").set_hidden(false);
        by_id("note").set_inner_text(HINT);
        focus(&by_id("start"));
    });
    by_id("note").set_inner_text(HINT);
    let _ = by_id("start").remove_attribute("disabled");
}
