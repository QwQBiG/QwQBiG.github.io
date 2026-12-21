//! The two existing v1 records contain dates only. Never persist a generated
//! card or write back to storage while merely viewing a date.
use crate::core::{Plant, Room, parse};
use chrono::NaiveDate as Date;
use js_sys::{Array, JSON, Reflect};
use ui::window;
use wasm_bindgen::JsValue;

pub const SAVED: &str = "daily-green-greenhouse-v1";
pub const STAMPS: &str = "daily-green-visitors-v1";
pub const LIMIT: usize = 48;

#[derive(Default)]
pub struct Collection {
    pub saved: Vec<Date>,
    pub stamps: Vec<Date>,
    pub temporary: bool,
}

impl Collection {
    pub fn load() -> Self {
        let mut collection = Self::default();
        for key in [SAVED, STAMPS] {
            let Ok(data) = read(key) else {
                collection.temporary = true;
                continue;
            };
            if let Some(values) = data {
                let dates = values.iter().map(|v| v.as_string().and_then(|s| parse(&s)));
                if key == SAVED {
                    for date in dates.flatten() {
                        if !collection.saved.contains(&date) {
                            collection.saved.push(date);
                        }
                        if collection.saved.len() == LIMIT {
                            break;
                        }
                    }
                } else {
                    for date in dates.take(100).flatten() {
                        collection.meet(date);
                        if collection.stamps.len() == 4 {
                            break;
                        }
                    }
                }
            }
        }
        collection
    }

    pub fn persist(&mut self, key: &str) {
        let dates = if key == SAVED {
            &self.saved
        } else {
            &self.stamps
        };
        // Only validated dates (digits and hyphens) enter the v1 array.
        let values: Array = dates
            .iter()
            .map(|day| JsValue::from_str(&day.to_string()))
            .collect();
        let write = || -> Option<()> {
            let encoded = JSON::stringify(&values).ok()?.as_string()?;
            let payload = format!(r#"{{"version":1,"dates":{encoded}}}"#);
            window().local_storage().ok()??.set_item(key, &payload).ok()
        };
        self.temporary |= write().is_none();
    }

    pub fn first_seen(&self, visitor: usize) -> Option<Date> {
        self.stamps
            .iter()
            .copied()
            .find(|&d| Room::on(d).visitor == visitor)
    }

    pub fn meet(&mut self, date: Date) -> bool {
        if self.first_seen(Room::on(date).visitor).is_some() {
            return false;
        }
        self.stamps.push(date);
        true
    }

    pub fn toggle(&mut self, date: Date) -> Option<bool> {
        if let Some(pos) = self.saved.iter().position(|&d| d == date) {
            self.saved.remove(pos);
            Some(false)
        } else if self.saved.len() < LIMIT {
            self.saved.insert(0, date);
            Some(true)
        } else {
            None
        }
    }

    pub fn album(&self) -> [Slot; 6] {
        let mut album = std::array::from_fn(|_| Slot::default());
        for &day in &self.saved {
            let plant = Plant::on(day);
            let slot = &mut album[plant.kind];
            slot.latest.get_or_insert((day, plant));
            slot.moon |= plant.moon;
            slot.count += 1;
        }
        album
    }
}

#[derive(Default)]
pub struct Slot {
    pub latest: Option<(Date, Plant)>,
    pub moon: bool,
    pub count: usize,
}

fn read(key: &str) -> Result<Option<Array>, JsValue> {
    let Some(raw) = window()
        .local_storage()?
        .ok_or(JsValue::NULL)?
        .get_item(key)?
    else {
        return Ok(None);
    };
    if raw.is_empty() {
        return Ok(None);
    }
    let data = JSON::parse(&raw)?;
    if !data.is_object() || Reflect::get(&data, &"version".into())?.as_f64() != Some(1.) {
        return Ok(None);
    }
    let dates = Reflect::get(&data, &"dates".into())?;
    Ok(Array::is_array(&dates).then(|| Array::from(&dates)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::shift;

    #[test]
    fn saved_dates_are_newest_first_and_removable_at_capacity() {
        let mut book = Collection::default();
        let date = parse("2026-11-07").unwrap();
        for i in 0..48 {
            assert_eq!(book.toggle(shift(date, i).unwrap()), Some(true));
        }
        assert_eq!(book.toggle(shift(date, -1).unwrap()), None);
        assert_eq!(book.saved.first().copied(), shift(date, 47));
        let album = book.album();
        assert!(album[2].moon);
        assert_eq!(album.iter().map(|s| s.count).sum::<usize>(), 48);
        assert_eq!(book.toggle(date), Some(false));
        assert_eq!(book.toggle(date), Some(true));
        assert_eq!(book.album()[2].latest.unwrap().0, date);
    }

    #[test]
    fn a_stamp_keeps_the_first_encounter() {
        let mut book = Collection::default();
        let first = parse("2026-11-07").unwrap();
        assert!(book.meet(first));
        assert!(!book.meet(parse("2026-11-19").unwrap()));
        assert_eq!(book.first_seen(0), Some(first));
    }
}
