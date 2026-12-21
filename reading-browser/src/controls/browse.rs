//! Search tag labels or the titles and excerpts on poem cards. Build the index
//! only when needed and release it as soon as the reader leaves this grid.
use super::{elements, focus, one, target};
use crate::navigation;
use js_sys::{JsString, RegExp};
use std::cell::RefCell;
use ui::{document, listen};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement, KeyboardEvent};

#[derive(Clone, Copy)]
enum Kind {
    Tag,
    Poem,
}

struct Card {
    link: HtmlElement,
    title: String,
    verse: String,
}

thread_local! {
    static CARDS: RefCell<Option<Vec<Card>>> = const { RefCell::new(None) };
    static PUNCTUATION: RegExp = RegExp::new(r"[\s\p{P}]+", "gu");
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Tag => "tag",
            Self::Poem => "poem",
        }
    }

    fn history_key(self) -> &'static str {
        match self {
            Self::Tag => "tagQuery",
            Self::Poem => "poemQuery",
        }
    }

    fn normalize(self, text: &str) -> String {
        let folded = JsString::from(text)
            .normalize("NFKC")
            .trim()
            .to_lower_case();
        match self {
            Self::Tag => folded.into(),
            Self::Poem => PUNCTUATION.with(|pattern| folded.replace_by_pattern(pattern, "").into()),
        }
    }

    fn field(self, link: &Element, selector: &str) -> String {
        link.query_selector(selector)
            .ok()
            .flatten()
            .and_then(|el| el.text_content())
            .map_or_else(String::new, |text| self.normalize(&text))
    }

    fn index(self) -> Vec<Card> {
        let (links, title) = match self {
            Self::Tag => ("#tag-list > a", "span"),
            Self::Poem => ("#poem-list a.poem", "h2"),
        };
        elements(document().query_selector_all(links).unwrap())
            .map(|link| Card {
                title: self.field(&link, title),
                verse: match self {
                    Self::Tag => String::new(),
                    Self::Poem => self.field(&link, "p"),
                },
                link: link.unchecked_into(),
            })
            .collect()
    }
}

// A leading hash is optional. Preserve punctuation inside tags such as C++ and C#.
fn query(folded: &str) -> &str {
    folded.strip_prefix('#').map_or(folded, str::trim_start)
}

fn input(el: Element) -> Option<(Kind, HtmlInputElement)> {
    let kind = match el.id().as_str() {
        "tag-query" => Kind::Tag,
        "poem-query" => Kind::Poem,
        _ => return None,
    };
    Some((kind, el.dyn_into().ok()?))
}

fn current_input() -> Option<(Kind, HtmlInputElement)> {
    input(one("#poem-query, #tag-query")?)
}

fn filter(kind: Kind, value: &str) {
    let folded = kind.normalize(value);
    let term = query(&folded);
    let name = kind.name();
    let (found, total) = CARDS.with_borrow_mut(|slot| {
        let cards = slot.get_or_insert_with(|| kind.index());
        let mut found = 0;
        for card in cards.iter() {
            let visible = card.title.contains(term) || card.verse.contains(term);
            if card.link.hidden() == visible {
                card.link.set_hidden(!visible);
            }
            found += usize::from(visible);
        }
        (found, cards.len())
    });
    if let Some(el) = one(&format!("#no-{name}s")) {
        let _ = el.toggle_attribute_with_force("hidden", found > 0);
    }
    if let Some(el) = one(&format!(".{name}-search button")) {
        let _ = el.toggle_attribute_with_force("hidden", value.is_empty());
    }
    if let Some(el) = one(&format!("#{name}-count")) {
        let label = if term.is_empty() {
            total.to_string()
        } else {
            format!("{found} of {total}")
        };
        el.set_text_content(Some(&label));
    }
}

fn update(kind: Kind, value: &str) {
    filter(kind, value);
    navigation::remember_query(kind.history_key(), value);
}

fn clear(kind: Kind, input: &HtmlInputElement) {
    input.set_value("");
    update(kind, "");
    focus(input);
}

// For partial results such as C++ and C++11, a unique exact match wins.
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
    listen(&doc, "change", |event| {
        if let Some(field) = target(&event).and_then(|el| el.dyn_into::<HtmlInputElement>().ok())
            && field.name() == "post-filter"
            && field.checked()
        {
            navigation::remember_query("postFilter", &field.value());
        }
    });
    listen(&doc, "input", |event| {
        if let Some((kind, field)) = target(&event).and_then(input) {
            update(kind, &field.value());
        }
    });
    listen(&doc, "click", |event| {
        if let Some(el) = target(&event)
            && let Ok(Some(_)) = el.closest(".poem-search button, .tag-search button")
            && let Some((kind, field)) = current_input()
        {
            clear(kind, &field);
        }
    });
    listen(&doc, "keydown", |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        if key.default_prevented() || key.is_composing() || key.key_code() == 229 {
            return;
        }
        let Some((kind, field)) = target(&event).and_then(input) else {
            return;
        };
        match key.key().as_str() {
            "Escape" if !field.value().is_empty() => {
                key.prevent_default();
                clear(kind, &field);
            }
            "Enter" => open_match(query(&kind.normalize(&field.value()))),
            _ => {}
        }
    });
}

pub(super) fn mount() {
    CARDS.take();
    if let Some(value) = navigation::saved_query("postFilter")
        && matches!(value.as_str(), "all" | "single" | "series")
        && let Some(field) = one(&format!("input[name=post-filter][value={value}]"))
            .and_then(|el| el.dyn_into::<HtmlInputElement>().ok())
    {
        field.set_checked(true);
    }
    if let Some((kind, field)) = current_input() {
        if field.value().is_empty()
            && let Some(saved) = navigation::saved_query(kind.history_key())
        {
            field.set_value(&saved);
        }
        let value = field.value();
        if !value.is_empty() {
            filter(kind, &value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{enter_target, query};

    #[test]
    fn remove_only_the_optional_leading_hash_from_a_folded_tag() {
        assert_eq!(query("#  c++"), "c++");
        assert_eq!(query("c#"), "c#");
        assert_eq!(query("##"), "#");
        assert_eq!(query("# github pages"), "github pages");
        assert_eq!(query("#"), "");
    }

    #[test]
    fn enter_requires_a_single_match_or_an_unambiguous_exact_title() {
        let find =
            |term: &str, titles: &[&str]| enter_target(term, titles.iter().copied().enumerate());
        assert_eq!(find("c++", &["c++11", "c++"]), Some(1));
        assert_eq!(find("", &["前言"]), None);
        assert_eq!(find("江", &[]), None);
        assert_eq!(find("清风", &["夜"]), Some(0));
        assert_eq!(find("月", &["明月", "秋月"]), None);
        assert_eq!(find("月", &["明月", "月", "秋月"]), Some(1));
        assert_eq!(find("月", &["月", "月"]), None);
    }
}
