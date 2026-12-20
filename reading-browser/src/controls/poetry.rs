//! Search the same two fields a reader can see on each card. Build the index
//! only when needed and release it as soon as the reader leaves this grid.
use super::{elements, focus, one, target};
use crate::navigation;
use js_sys::{JsString, RegExp};
use std::cell::RefCell;
use ui::{document, listen};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement, KeyboardEvent};

struct Card {
    link: HtmlElement,
    title: String,
    verse: String,
}

thread_local! {
    static CARDS: RefCell<Option<Vec<Card>>> = const { RefCell::new(None) };
    static PUNCTUATION: RegExp = RegExp::new(r"[\s\p{P}]+", "gu");
}

fn normalize(text: &str) -> String {
    let folded = JsString::from(text)
        .normalize("NFKC")
        .trim()
        .to_lower_case();
    PUNCTUATION.with(|pattern| folded.replace_by_pattern(pattern, "").into())
}

fn field(link: &Element, selector: &str) -> String {
    link.query_selector(selector)
        .ok()
        .flatten()
        .and_then(|el| el.text_content())
        .map_or_else(String::new, |text| normalize(&text))
}

fn index() -> Vec<Card> {
    elements(document().query_selector_all("#poem-list a.poem").unwrap())
        .map(|link| Card {
            title: field(&link, "h2"),
            verse: field(&link, "p"),
            link: link.unchecked_into(),
        })
        .collect()
}

fn input() -> Option<HtmlInputElement> {
    one("#poem-query")?.dyn_into().ok()
}

fn filter(value: &str) {
    let term = normalize(value);
    let (found, total) = CARDS.with_borrow_mut(|slot| {
        let cards = slot.get_or_insert_with(index);
        let mut found = 0;
        for card in cards.iter() {
            let visible = card.title.contains(&term) || card.verse.contains(&term);
            if card.link.hidden() == visible {
                card.link.set_hidden(!visible);
            }
            found += usize::from(visible);
        }
        (found, cards.len())
    });
    if let Some(el) = one("#no-poems") {
        let _ = el.toggle_attribute_with_force("hidden", found > 0);
    }
    if let Some(el) = one(".poem-search button") {
        let _ = el.toggle_attribute_with_force("hidden", value.is_empty());
    }
    if let Some(el) = one("#poem-count") {
        let label = if term.is_empty() {
            total.to_string()
        } else {
            format!("{found} of {total}")
        };
        el.set_text_content(Some(&label));
    }
}

fn update(value: &str) {
    filter(value);
    navigation::remember_poem_query(value);
}

fn clear(input: &HtmlInputElement) {
    input.set_value("");
    update("");
    focus(input);
}

// A verse may match several cards. In that case a unique exact title wins.
fn enter_target<'a>(
    term: &str,
    mut matches: impl Iterator<Item = (usize, &'a str)>,
) -> Option<usize> {
    if term.is_empty() {
        return None;
    }
    let first = matches.next()?;
    let Some(second) = matches.next() else {
        return Some(first.0);
    };
    let mut exact = [first, second]
        .into_iter()
        .chain(matches)
        .filter(|(_, title)| *title == term);
    let (index, _) = exact.next()?;
    exact.next().is_none().then_some(index)
}

fn open_match(term: &str) {
    let link = CARDS.with_borrow(|slot| {
        let cards = slot.as_ref()?;
        let visible = cards
            .iter()
            .enumerate()
            .filter(|(_, card)| !card.link.hidden())
            .map(|(index, card)| (index, card.title.as_str()));
        Some(cards[enter_target(term, visible)?].link.clone())
    });
    if let Some(link) = link {
        link.click();
    }
}

pub(super) fn install() {
    let doc = document();
    listen(&doc, "input", |event| {
        if let Some(input) = target(&event)
            .filter(|el| el.id() == "poem-query")
            .and_then(|el| el.dyn_into::<HtmlInputElement>().ok())
        {
            update(&input.value());
        }
    });
    listen(&doc, "click", |event| {
        if target(&event)
            .is_some_and(|el| el.closest(".poem-search button").ok().flatten().is_some())
            && let Some(input) = input()
        {
            clear(&input);
        }
    });
    listen(&doc, "keydown", |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        if key.default_prevented() || key.is_composing() || key.key_code() == 229 {
            return;
        }
        let Some(input) = target(&event)
            .filter(|el| el.id() == "poem-query")
            .and_then(|el| el.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        match key.key().as_str() {
            "Escape" if !input.value().is_empty() => {
                key.prevent_default();
                clear(&input);
            }
            "Enter" => open_match(&normalize(&input.value())),
            _ => {}
        }
    });
}

pub(super) fn mount() {
    CARDS.take();
    if let Some(input) = input() {
        if input.value().is_empty()
            && let Some(saved) = navigation::poem_query()
        {
            input.set_value(&saved);
        }
        let value = input.value();
        if !value.is_empty() {
            filter(&value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::enter_target;

    #[test]
    fn enter_requires_a_single_match_or_an_unambiguous_exact_title() {
        let find =
            |term: &str, titles: &[&str]| enter_target(term, titles.iter().copied().enumerate());
        assert_eq!(find("", &["前言"]), None);
        assert_eq!(find("江", &[]), None);
        assert_eq!(find("清风", &["夜"]), Some(0));
        assert_eq!(find("月", &["明月", "秋月"]), None);
        assert_eq!(find("月", &["明月", "月", "秋月"]), Some(1));
        assert_eq!(find("月", &["月", "月"]), None);
    }
}
