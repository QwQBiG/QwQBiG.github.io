//! The year fragment is the single source of truth for both the engraving
//! and the catalogue. Keep the original DOM, including open lists, in place.
use std::rc::Rc;
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, MouseEvent};

struct Year {
    hash: String,
    choice: HtmlElement,
    volume: HtmlElement,
    track: Element,
    caption: Element,
    panel: HtmlElement,
    reflection: String,
}

impl Year {
    fn read(choice: HtmlElement) -> Option<Self> {
        let hash = choice.get_attribute("href")?;
        let number = hash.strip_prefix("#year-")?.parse::<u32>().ok()?;
        let slot = choice.get_attribute("data-slot")?.parse::<u8>().ok()?;
        let volume: HtmlElement = choice
            .closest("[data-disc-volume]")
            .ok()??
            .dyn_into()
            .ok()?;
        let track = volume
            .query_selector(&format!("[data-disc-year='{number}']"))
            .ok()??;
        let caption = volume
            .query_selector(&format!("[data-caption-year='{number}']"))
            .ok()??;
        let panel = document().get_element_by_id(&hash[1..])?.dyn_into().ok()?;
        Some(Self {
            hash,
            choice,
            volume,
            track,
            caption,
            panel,
            reflection: format!("{}deg", u16::from(slot) * 16),
        })
    }

    fn select(&self, selected: bool) {
        if selected {
            let _ = self.choice.set_attribute("aria-current", "true");
        } else {
            let _ = self.choice.remove_attribute("aria-current");
        }
        self.panel.set_hidden(!selected);
        let _ = self
            .track
            .class_list()
            .toggle_with_force("is-selected", selected);
        let _ = self
            .caption
            .toggle_attribute_with_force("data-current", selected);
    }
}

struct Collection {
    years: Vec<Year>,
    volumes: Vec<HtmlElement>,
    status: Element,
}

fn elements(root: &Element, selector: &str) -> Option<Vec<HtmlElement>> {
    let nodes = root.query_selector_all(selector).ok()?;
    (0..nodes.length())
        .map(|i| nodes.item(i)?.dyn_into().ok())
        .collect()
}

impl Collection {
    fn read(root: &Element) -> Option<Self> {
        let years: Vec<_> = elements(root, ".year-link")?
            .into_iter()
            .map(Year::read)
            .collect::<Option<_>>()?;
        if years.is_empty() {
            return None;
        }
        Some(Self {
            years,
            volumes: elements(root, "[data-disc-volume]")?,
            status: root.query_selector("[data-year-status]").ok()??,
        })
    }

    fn display(&self, selected: &Year, announce: bool) {
        let focused = document()
            .active_element()
            .and_then(|node| node.closest("[data-disc-volume]").ok().flatten());
        for volume in &self.volumes {
            volume.set_hidden(volume != &selected.volume);
        }
        for year in &self.years {
            year.select(year.hash == selected.hash);
        }
        let _ = selected
            .volume
            .style()
            .set_property("--reflection-angle", &selected.reflection);
        // Switching discs hides the old control. Move focus before the next Tab,
        // without jumping from the record to the list of works.
        if focused.is_some_and(|old| old.unchecked_ref::<HtmlElement>() != &selected.volume) {
            ui::focus(&selected.choice);
        }
        if announce {
            self.status.set_text_content(Some(&format!(
                "Showing works from {}.",
                selected.hash.trim_start_matches("#year-")
            )));
        }
    }

    fn restore(&self) {
        let hash = window().location().hash().unwrap_or_default();
        let year = self
            .years
            .iter()
            .find(|y| y.hash == hash)
            .unwrap_or(&self.years[0]);
        self.display(year, false);
    }

    fn click(&self, event: Event) {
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
        let Some(hash) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|el| {
                el.closest("a.year-link, a.volume-link, a[data-disc-choice]")
                    .ok()
                    .flatten()
            })
            .and_then(|link| link.get_attribute("href"))
        else {
            return;
        };
        let Some(year) = self.years.iter().find(|y| y.hash == hash) else {
            return;
        };
        // A denied History API still leaves a usable native fragment link.
        if window().location().hash().ok().as_ref() != Some(&hash)
            && window()
                .history()
                .and_then(|h| h.push_state_with_url(&JsValue::NULL, "", Some(&hash)))
                .is_err()
        {
            return;
        }
        mouse.prevent_default();
        self.display(year, true);
    }
}

pub fn install(root: Element) {
    let Some(collection) = Collection::read(&root).map(Rc::new) else {
        return;
    };
    collection.restore();
    let _ = root.set_attribute("data-ready", "");
    for event in ["hashchange", "popstate", "pageshow"] {
        let collection = Rc::clone(&collection);
        listen(&window(), event, move |_| collection.restore());
    }
    listen(&root, "click", move |event| collection.click(event));
}
