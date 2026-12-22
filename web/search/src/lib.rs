//! Search is optional. A document shares one index, while each visit owns
//! its own field, results and pending history restoration.
mod history;
mod model;

use history::Saved;
use model::{Index, normalize};
use std::cell::{Cell, RefCell};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortController, Element, Event, HtmlInputElement, InputEvent, MouseEvent, RequestInit,
    Response,
};

enum Catalog {
    Empty,
    Loading,
    Ready(Index),
    Failed,
}

struct View {
    input: HtmlInputElement,
    results: Element,
    composing: bool,
    restore: Option<Saved>,
}

thread_local! {
    static INDEX:RefCell<Catalog>=const{RefCell::new(Catalog::Empty)};
    static VIEW:RefCell<Option<View>>=const{RefCell::new(None)};
    static QUEUED:Cell<bool>=const{Cell::new(false)};
}

async fn fetch() -> Result<Index, JsValue> {
    let controller = AbortController::new()?;
    let options = RequestInit::new();
    options.set_signal(Some(&controller.signal()));
    let timeout = Closure::once(move || controller.abort());
    let timer = window().set_timeout_with_callback_and_timeout_and_arguments_0(
        timeout.as_ref().unchecked_ref(),
        10_000,
    )?;
    let body = async {
        let response: Response =
            JsFuture::from(window().fetch_with_str_and_init("/posts.json", &options))
                .await?
                .dyn_into()?;
        if !response.ok() || response.redirected() {
            return Err(JsValue::NULL);
        }
        JsFuture::from(response.text()?).await
    }
    .await;
    window().clear_timeout_with_handle(timer);
    let json = body?.as_string().ok_or(JsValue::NULL)?;
    Index::parse(&json).map_err(|_| JsValue::NULL)
}

fn load() {
    if INDEX.with_borrow(|c| matches!(c, Catalog::Ready(_) | Catalog::Loading)) {
        return;
    }
    INDEX.set(Catalog::Loading);
    let projects = VIEW.with_borrow(|view| view.as_ref()?.input.get_attribute("data-projects"));
    spawn_local(async move {
        let state = match fetch().await {
            Ok(index) => Catalog::Ready(index.with_projects(projects.as_deref())),
            Err(_) => Catalog::Failed,
        };
        INDEX.set(state);
        schedule();
    });
}

fn paint() {
    let restore = VIEW.with_borrow_mut(|current| {
        let view = current.as_mut()?;
        if view.composing || !view.input.is_connected() {
            return None;
        }
        let query = normalize(&view.input.value());
        let results = &view.results;
        INDEX.with_borrow(|catalog| {
            if let Catalog::Ready(index) = catalog {
                // The marker travels with the cached result tree. Equivalent
                // edits and Back must not replace its focused elements.
                if results.get_attribute("data-query").as_ref() != Some(&query) {
                    results.set_inner_html(&index.render(&query));
                    let _ = results.set_attribute("data-query", &query);
                }
                return view.restore.take().map(|saved| (saved, results.clone()));
            }
            let message = if matches!(catalog, Catalog::Failed) {
                r#"Couldn’t load search. <button type="button" class="underline" data-retry>Try again</button>"#
            } else if query.is_empty() {
                "Type to search."
            } else {
                "Loading search…"
            };
            results.set_inner_html(&format!(
                r#"<div class="text-center text-text-muted py-12">{message}</div>"#
            ));
            None
        })
    });
    if let Some((saved, results)) = restore {
        saved.restore(&results);
    }
}

fn schedule() {
    if QUEUED.replace(true) {
        return;
    }
    let frame = Closure::once_into_js(|| {
        QUEUED.set(false);
        paint();
    });
    if window()
        .request_animation_frame(frame.unchecked_ref())
        .is_err()
    {
        QUEUED.set(false);
        paint();
    }
}

fn mount() {
    let doc = document();
    let Some(input) = doc
        .get_element_by_id("search-input")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
    else {
        VIEW.take();
        return;
    };
    if VIEW.with_borrow(|slot| slot.as_ref().is_some_and(|v| v.input == input)) {
        return;
    }
    let Some(results) = doc.get_element_by_id("search-results") else {
        return;
    };
    let draft = input.get_attribute("data-draft");
    let cached = input.has_attribute("data-bound");
    let composing = draft.as_deref() == Some("composing");
    let interacted =
        input.has_attribute("data-interacted") || input.matches(":focus").unwrap_or(false);
    let _ = input.remove_attribute("data-interacted");
    let _ = input.set_attribute("data-bound", "");
    let _ = input.remove_attribute("data-draft");
    let mut restore = None;
    if !cached {
        let saved = Saved::read();
        if let Some(saved) = saved
            && draft.is_none()
            && (input.value().is_empty() || input.value() == saved.query)
        {
            input.set_value(&saved.query);
            if interacted {
                history::remember(&saved.query, None, 0.);
            } else {
                restore = Some(saved);
            }
        } else if !composing && (draft.is_some() || !input.value().is_empty()) {
            history::remember(&input.value(), None, 0.);
        }
    }
    VIEW.set(Some(View {
        input,
        results,
        composing,
        restore,
    }));
    load();
    paint();
}

fn edit(event: Event) {
    let Some(node) = event.target() else { return };
    VIEW.with_borrow_mut(|current| {
        let Some(view) = current.as_mut() else { return };
        if node.dyn_ref::<HtmlInputElement>() != Some(&view.input) {
            return;
        }
        view.restore = None;
        match event.type_().as_str() {
            "compositionstart" => view.composing = true,
            "compositionend" => view.composing = false,
            _ if event
                .dyn_ref::<InputEvent>()
                .is_some_and(InputEvent::is_composing) =>
            {
                view.composing = true
            }
            _ => {}
        }
        if !view.composing {
            history::remember(&view.input.value(), None, 0.);
            schedule();
        }
    });
}

fn click(event: Event) {
    let Some(mouse) = event.dyn_ref::<MouseEvent>() else {
        return;
    };
    if mouse.default_prevented()
        || mouse.button() != 0
        || mouse.meta_key()
        || mouse.ctrl_key()
        || mouse.shift_key()
        || mouse.alt_key()
    {
        return;
    }
    let Some(target) = event.target().and_then(|n| n.dyn_into::<Element>().ok()) else {
        return;
    };
    let Some(input) = VIEW.with_borrow(|v| v.as_ref().map(|view| view.input.clone())) else {
        return;
    };
    if target.has_attribute("data-series-query") {
        input.set_value(&target.text_content().unwrap_or_default());
        history::remember(&input.value(), None, 0.);
        if mouse.detail() == 0 {
            let _ = input.focus();
        }
        schedule();
    } else if target.has_attribute("data-retry") {
        load();
        schedule();
    } else if let Ok(Some(link)) = target.closest("a[href]")
        && !link.has_attribute("download")
        && !link.has_attribute("target")
    {
        let focused = mouse.detail() == 0
            && link.class_list().contains("search-result-item")
            && document().active_element().as_ref() == Some(&link);
        let href = if focused {
            link.get_attribute("href")
        } else {
            None
        };
        history::remember(
            &input.value(),
            href,
            window().scroll_y().unwrap_or_default(),
        );
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    let doc = document();
    for name in ["input", "compositionstart", "compositionend"] {
        listen(&doc, name, edit);
    }
    // Save the source entry before the reader pushes the destination.
    let click = Closure::wrap(Box::new(click) as Box<dyn FnMut(Event)>);
    doc.add_event_listener_with_callback_and_bool("click", click.as_ref().unchecked_ref(), true)
        .unwrap();
    click.forget();
    for name in ["pointerdown", "wheel", "keydown"] {
        listen(&window(), name, |_| {
            VIEW.with_borrow_mut(|current| {
                if let Some(view) = current
                    && view.restore.take().is_some()
                {
                    history::remember(&view.input.value(), None, 0.);
                }
            });
        });
    }
    listen(&doc, "reader:mount", |_| mount());
    mount();
    if let Ok(event) = Event::new("search:ready") {
        let _ = doc.dispatch_event(&event);
    }
}
