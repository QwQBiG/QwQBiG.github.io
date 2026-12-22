use crate::probe::{CARDS, Card, DEFAULT_COUNT};
use ui::{by_id, document, listen, window};
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

fn enabled() -> bool {
    window().location().hash().as_deref() == Ok("#cards")
}

fn input(i: usize) -> HtmlInputElement {
    by_id(&format!("card-{i}")).unchecked_into()
}

pub fn selected() -> Vec<Card> {
    CARDS
        .iter()
        .enumerate()
        .filter(|(i, _)| input(*i).checked())
        .map(|(_, card)| *card)
        .collect()
}

fn update() {
    let cards = enabled();
    by_id("reading-intro").set_hidden(cards);
    by_id("card-options").set_hidden(!cards);
    for (id, active) in [("cards-tab", cards), ("reading-tab", !cards)] {
        let tab = by_id(id);
        if active {
            let _ = tab.set_attribute("aria-current", "page");
        } else {
            let _ = tab.remove_attribute("aria-current");
        }
    }
    let count = selected().len();
    let caption = match count {
        0 => "Choose at least one card".into(),
        1 => "1 card selected".into(),
        _ => format!("{count} cards selected"),
    };
    by_id("selection").set_inner_text(&caption);
    let _ = by_id("start").toggle_attribute_with_force("disabled", cards && count == 0);
}

pub fn install() {
    for (i, card) in CARDS.iter().enumerate() {
        let label = document().create_element("label").unwrap();
        label.set_class_name("option");
        let check: HtmlInputElement = document().create_element("input").unwrap().unchecked_into();
        check.set_type("checkbox");
        check.set_id(&format!("card-{i}"));
        check.set_checked(i < DEFAULT_COUNT);
        let name = document().create_element("span").unwrap();
        name.set_text_content(Some(card.name));
        label.append_child(&check).unwrap();
        label.append_child(&name).unwrap();
        by_id("choices").append_child(&label).unwrap();
    }
    for (id, n) in [("all", CARDS.len()), ("none", 0), ("core", DEFAULT_COUNT)] {
        listen(&by_id(id), "click", move |_| {
            for i in 0..CARDS.len() {
                input(i).set_checked(i < n);
            }
            update();
        });
    }
    listen(&by_id("choices"), "change", |_| update());
    listen(&window(), "hashchange", |_| update());
    update();
}
