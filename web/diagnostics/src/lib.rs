mod chooser;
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
    outcome.set_inner_text(&format!("{} · {result}", report.label()));
    let cards = !report.cards.is_empty();
    by_id("scores").set_hidden(cards);
    let home = report.home.as_ref();
    for (id, value) in [
        ("first-byte", home.and_then(|h| h.ttfb)),
        ("home-ready", home.and_then(|h| h.ready)),
        ("median", report.median()),
    ] {
        by_id(id).set_inner_text(&ms(value));
    }
    let rows: Vec<_> = if cards {
        report
            .cards
            .iter()
            .map(|c| {
                (
                    c.name.to_string(),
                    c.result.as_ref().map(|s| s.elapsed).map_err(|e| *e),
                )
            })
            .collect()
    } else {
        report
            .switches
            .iter()
            .enumerate()
            .map(|(i, s)| (format!("#{}", i + 1), Ok(s.elapsed)))
            .collect()
    };
    by_id("switches").set_hidden(rows.is_empty());
    by_id("chart-title").set_inner_text(if cards {
        "Tap to ready"
    } else {
        "Article switches"
    });
    let list = by_id("times");
    list.set_class_name(if cards { "cards" } else { "" });
    list.set_text_content(None);
    let max = rows
        .iter()
        .filter_map(|(_, time)| time.ok())
        .max()
        .unwrap_or(1)
        .max(1);
    for (name, time) in rows {
        let row = document().create_element("li").unwrap();
        let label = document().create_element("b").unwrap();
        label.set_text_content(Some(&name));
        let _ = row.append_child(&label);
        let value = document().create_element("span").unwrap();
        match time {
            Ok(elapsed) => {
                let bar = document().create_element("meter").unwrap();
                let _ = bar.set_attribute("aria-hidden", "true");
                let _ = bar.set_attribute("max", &max.to_string());
                let _ = bar.set_attribute("value", &elapsed.to_string());
                let _ = row.append_child(&bar);
                value.set_text_content(Some(&ms(Some(elapsed))));
            }
            Err(message) => {
                value.set_class_name("failed");
                value.set_text_content(Some(message));
            }
        }
        let _ = row.append_child(&value);
        let _ = list.append_child(&row);
    }
    field().set_value(&report.text(result));
    let _ = by_id("details").remove_attribute("open");
    by_id("copy-status").set_inner_text("Your results stay in this tab.");
    outcome.scroll_into_view();
    focus(&outcome);
}

fn start() {
    if !by_id("stage").hidden() || document().hidden() {
        return;
    }
    let cards = if by_id("card-options").hidden() {
        vec![]
    } else {
        let selected = chooser::selected();
        if selected.is_empty() {
            return;
        }
        selected
    };
    let wifi: HtmlInputElement = by_id("wifi").unchecked_into();
    let mut report = Report {
        proxy: by_id("proxy")
            .unchecked_into::<HtmlInputElement>()
            .checked(),
        network: if wifi.checked() { "Wi-Fi" } else { "5G" },
        ..Report::default()
    };
    by_id("panel").set_hidden(true);
    by_id("stage").set_hidden(false);
    focus(&by_id("stop"));
    spawn_local(async move {
        let mut probe = match Probe::new(!cards.is_empty()) {
            Ok(probe) => probe,
            Err(message) => return stop(message),
        };
        let result = probe.run(&mut report, &cards).await;
        if probe.connected() {
            let phase = by_id("phase").inner_text();
            let status = match result {
                Ok(()) if report.cards.iter().any(|c| c.result.is_err()) => {
                    "Some cards failed".to_owned()
                }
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
    chooser::install();
}
