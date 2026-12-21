//! Only the greenhouse and date chips change when the calendar turns.
//! Rebuild the windowsill or stamp album only when its contents change.
use crate::{
    art,
    collection::Collection,
    core::{Hunt, Plant, Room, SPECIES, VISITORS, WEATHER, shift},
};
use chrono::{Datelike, NaiveDate as Date};
use ui::{by_id, document};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

const NAMES: [&str; 6] = [
    "Mentha",
    "Trifolium",
    "Cactaceae",
    "Helianthus",
    "Convallaria",
    "Mimosa pudica",
];
const LINES: [&str; 6] = [
    "清清凉凉，把忙碌的一天放慢一点。",
    "小小的三片叶子，也有自己的好运气。",
    "不着急喝水，也会认真长大。",
    "把脸转向有光的地方。",
    "安静的小铃铛，等一阵风经过。",
    "轻轻碰碰，日子也会有一点回应。",
];
const NOTES: [[&str; 3]; 4] = [
    [
        "今天的快递是一颗露珠，正在慢慢送来。",
        "蜗牛说：走得慢，也能把今天走完。",
        "叶子上的小路，刚刚多了一条银色脚印。",
    ],
    [
        "飞蛾把一小片夜色，轻轻放在窗边。",
        "它不是迷路了，只是想多看一眼发亮的叶子。",
        "今晚的航线：从一盏小灯，到另一颗星。",
    ],
    [
        "七星巡逻员检查过了，今天的叶子很安全。",
        "一位穿圆点外套的访客，申请在叶尖休息。",
        "它数了数身上的星星，决定借一颗给今天。",
    ],
    [
        "猫路过窗台，留下一小块暖和的安静。",
        "它假装只是路过，其实已经看了很久。",
        "窗边的位置暂时被占领了，请轻声经过。",
    ],
];

fn child(parent: &Element, tag: &str, class: &str, text: &str) -> Element {
    let node = document().create_element(tag).unwrap();
    if !class.is_empty() {
        node.set_class_name(class);
    }
    if !text.is_empty() {
        node.set_text_content(Some(text));
    }
    if tag == "button" {
        attr(&node, "type", "button");
    }
    let _ = parent.append_child(&node);
    node
}

pub fn input() -> HtmlInputElement {
    by_id("plant-date").unchecked_into()
}

pub fn text(id: &str, body: &str) {
    by_id(id).set_text_content(Some(body));
}
pub fn toggle(node: &Element, class: &str, on: bool) {
    let _ = node.class_list().toggle_with_force(class, on);
}
pub fn attr(node: &Element, key: &str, value: &str) {
    let _ = node.set_attribute(key, value);
}

pub fn notice(message: &str) {
    text("notice", message);
    toggle(&by_id("notice"), "error", false);
}

pub fn mark_chip(date: Date, current: bool) {
    if let Some(chip) = document().get_element_by_id(&format!("saved-date-{date}")) {
        toggle(&chip, "current", current);
        attr(
            &chip,
            "aria-current",
            if current { "date" } else { "false" },
        );
    }
}

pub fn saved(selected: bool) {
    let b = by_id("save-button");
    b.set_text_content(Some(if selected {
        "Remove plant"
    } else {
        "Save plant +"
    }));
    toggle(&b, "saved", selected);
    toggle(&b, "primary", !selected);
    attr(&b, "aria-pressed", if selected { "true" } else { "false" });
    attr(
        &b,
        "aria-label",
        if selected {
            "Remove this plant from your windowsill"
        } else {
            "Save this plant to your windowsill"
        },
    );
}

pub fn collection(book: &Collection, day: Date) {
    let n = book.saved.len();
    text("saved-count", &n.to_string());
    let album = book.album();
    let count = album.iter().filter(|slot| slot.latest.is_some()).count();
    text("album-progress", &format!("{count} of 6 species collected"));
    let description = match n {
        0 => "Save a plant to keep it on your windowsill.".into(),
        1 => "1 plant on your windowsill.".into(),
        _ => format!("{n} plants on your windowsill."),
    };
    text("sill-description", &description);
    by_id("empty-note").set_hidden(n != 0);
    let slots = by_id("album");
    slots.set_text_content(None);
    for (i, info) in album.iter().enumerate() {
        let name = SPECIES[i];
        let (root, leaves, moon, sub) = if let Some((date, plant)) = info.latest {
            let button = child(&slots, "button", "album-slot unlocked", "");
            attr(
                &button,
                "aria-label",
                &format!("View the {} saved on {date}", name.to_ascii_lowercase()),
            );
            attr(&button, "data-day", &date.to_string());
            (
                button,
                plant.leaves,
                plant.moon,
                format!("{} saved", info.count),
            )
        } else {
            (
                child(&slots, "div", "album-slot", ""),
                4,
                false,
                "Not collected".into(),
            )
        };
        child(&root, "div", "album-art", "").set_inner_html(&art::plant(i, leaves, moon, true));
        child(&root, "div", "album-name", name);
        child(&root, "div", "album-sub", &sub);
        if info.moon {
            let star = child(&root, "span", "album-moon", "☾");
            attr(&star, "aria-label", "Moonlit plant collected");
        }
    }
    let chips = by_id("saved-dates");
    chips.set_text_content(None);
    for &date in &book.saved {
        let chip = child(&chips, "button", "date-chip", &date.to_string());
        chip.set_id(&format!("saved-date-{date}"));
        attr(&chip, "data-day", &date.to_string());
        attr(
            &chip,
            "aria-label",
            &format!("View the plant saved on {date}"),
        );
        mark_chip(date, day == date);
    }
}

pub fn stamps(book: &Collection) {
    let stamps = by_id("guest-stamps");
    stamps.set_text_content(None);
    for (i, label) in VISITORS.iter().enumerate() {
        let (root, caption) = if let Some(date) = book.first_seen(i) {
            let b = child(&stamps, "button", "guest-stamp found", "");
            attr(
                &b,
                "aria-label",
                &format!("Revisit the {} on {date}", label.to_ascii_lowercase()),
            );
            attr(&b, "data-day", &date.to_string());
            (b, "Met")
        } else {
            (child(&stamps, "div", "guest-stamp", ""), "Not yet met")
        };
        let art = child(&root, "span", "", "");
        art.set_inner_html(art::visitor(i));
        attr(&art, "aria-hidden", "true");
        child(&root, "span", "guest-label", label);
        child(&root, "span", "guest-caption", caption);
    }
    text(
        "guest-progress",
        &format!(
            "{} of 4 visitors met. Select a stamp to revisit that day.",
            book.stamps.len()
        ),
    );
}

pub fn greeting(room: Room) {
    toggle(&by_id("visitor-button"), "greeted", true);
    text(
        "guest-title",
        &format!(
            "A note from the {}",
            VISITORS[room.visitor].to_ascii_lowercase()
        ),
    );
    let note = by_id("visitor-note");
    attr(&note, "lang", "zh-CN");
    note.set_text_content(Some(&format!("「{}」", NOTES[room.visitor][room.note])));
    toggle(&note, "revealed", true);
    let _ = note.focus();
}

pub fn light(night: bool, moon: bool) {
    toggle(&by_id("scene"), "night-room", night);
    let (label, motto) = match (night, moon) {
        (true, _) => ("Lamplight", "STAY A LITTLE LONGER."),
        (false, true) => ("Moonlight", "A LITTLE PIECE OF MOONLIGHT."),
        _ => ("Morning light", "TAKE YOUR TIME."),
    };
    text("room-label", label);
    text("scene-note", motto);
    attr(
        &by_id("night-button"),
        "aria-pressed",
        if night { "true" } else { "false" },
    );
    text("night-text", if night { "Daylight" } else { "Nightfall" });
}

pub fn atmosphere(room: Room, met: bool) {
    let visitor = room.visitor;
    attr(&by_id("scene"), "data-weather", WEATHER[room.weather]);
    text(
        "weather-label",
        ["Sunshine", "Light rain", "Mist", "Breeze"][room.weather],
    );
    by_id("visitor-art").set_inner_html(art::visitor(visitor));
    let b = by_id("visitor-button");
    attr(
        &b,
        "data-kind",
        ["snail", "moth", "ladybird", "cat"][visitor],
    );
    toggle(&b, "greeted", met);
    attr(
        &b,
        "aria-label",
        &format!("Greet the {}", VISITORS[visitor].to_ascii_lowercase()),
    );
    text("guest-title", "Who’s visiting?");
    let note = by_id("visitor-note");
    note.set_text_content(Some("Tap the visitor in the greenhouse to read its note."));
    let _ = note.remove_attribute("lang");
    toggle(&note, "revealed", false);
}

pub fn specimen(date: Date, plant: Plant) {
    let iso = date.to_string();
    input().set_value(&iso);
    text(
        "day-label",
        [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ][date.weekday().num_days_from_monday() as usize],
    );
    let i = plant.kind;
    text("plant-name", SPECIES[i]);
    text("botanical-name", NAMES[i]);
    text(
        "plant-line",
        if plant.moon {
            "像借来的一小束月光，安安静静地发亮。"
        } else {
            LINES[i]
        },
    );
    text("specimen-no", &format!("NO. 0{}", i + 1));
    text(
        "variant-text",
        if plant.moon {
            "Moonlit · Rare"
        } else {
            "Morning green · Common"
        },
    );
    for (id, class) in [
        ("variant", "rare"),
        ("specimen", "rare-card"),
        ("scene", "moonlight"),
    ] {
        toggle(&by_id(id), class, plant.moon);
    }
    text("scene-date", &iso);
    text("specimen-date", &iso);
    attr(&by_id("specimen-date"), "datetime", &iso);
    by_id("plant-display").set_inner_html(&art::plant(i, plant.leaves, plant.moon, false));
    let variant = if plant.moon {
        "moonlit"
    } else {
        "morning green"
    };
    attr(
        &by_id("scene"),
        "aria-label",
        &format!(
            "{date}, {}, {variant}, {} of 6 leaves",
            SPECIES[i].to_ascii_lowercase(),
            plant.leaves
        ),
    );
    text("seed-id", &plant.id(date));
    text("leaf-value", &format!("{} / 6", plant.leaves));
    let meter = by_id("leaf-meter");
    attr(&meter, "aria-valuenow", &plant.leaves.to_string());
    meter.set_text_content(None);
    for n in 0..6 {
        let leaf = child(
            &meter,
            "span",
            if n < plant.leaves { "filled" } else { "" },
            "",
        );
        attr(&leaf, "aria-hidden", "true");
    }
    for (offset, id, control) in [
        (-1, "neighbor-left", "previous-day"),
        (1, "neighbor-right", "next-day"),
    ] {
        let adjacent = shift(date, offset);
        let neighbor = by_id(id);
        for button in [&neighbor, &by_id(control)] {
            let _ = button.toggle_attribute_with_force("disabled", adjacent.is_none());
        }
        let art = by_id(&format!("{id}-art"));
        if let Some(day) = adjacent {
            let p = Plant::on(day);
            attr(&neighbor, "data-date", &day.to_string());
            art.set_inner_html(&art::plant(p.kind, p.leaves, p.moon, true));
        } else {
            let _ = neighbor.remove_attribute("data-date");
            art.set_text_content(None);
        }
    }
    notice(&format!("{} grows here on {date}.", SPECIES[i]));
}

pub fn treasure(hunt: &Hunt) {
    let n = hunt.found.iter().filter(|&&f| f).count();
    text("treasure-progress", &format!("{n} of 3 found"));
    let list = by_id("treasure-list");
    list.set_text_content(None);
    for (i, g) in hunt.goals.iter().enumerate() {
        let done = hunt.found[i];
        let task = child(
            &list,
            "div",
            if done {
                "treasure-task done"
            } else {
                "treasure-task"
            },
            "",
        );
        child(&task, "span", "treasure-number", &format!("0{}", i + 1));
        let label = g.label();
        child(&task, "span", "treasure-label", &label);
        let b = child(
            &task,
            "button",
            "treasure-hint",
            if done { "Found ✓" } else { "Get a clue →" },
        );
        attr(&b, "data-goal", &i.to_string());
        if done {
            attr(&b, "disabled", "");
            attr(&b, "aria-label", &format!("{label} (found)"));
        } else {
            attr(&b, "aria-label", &format!("Get a clue: {label}"));
        }
    }
    text(
        "treasure-result",
        if n == 3 {
            "You found all three. Today’s hunt is complete!"
        } else {
            "Pick a clue to find out where to look."
        },
    );
}
