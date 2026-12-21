//! The SVG records one mark per publication. The year links and the wide
//! transparent strokes share the same native fragment targets.
use super::Year;
use chrono::Datelike;
use dioxus::prelude::*;
use std::{f64::consts::TAU, fmt::Write};

pub(super) fn platter(years: &[Year]) -> Element {
    let width = 115.0 / years.len() as f64;
    rsx! {
        div { class: "publication-disc", "aria-hidden": "true",
            div { class: "silver" }
            div { class: "diffraction" }
            div { class: "lathe" }
            div { class: "hub" }
            svg { class: "engraving", "viewBox": "0 0 500 500", "focusable": "false", "aria-hidden": "true",
                g { class: "months", "text-anchor": "middle", "dominant-baseline": "central",
                    text { "x": "250", "y": "26", "JAN" }
                    text { "x": "474", "y": "250", "transform": "rotate(90 474 250)", "APR" }
                    text { "x": "250", "y": "475", "JUL" }
                    text { "x": "26", "y": "250", "transform": "rotate(-90 26 250)", "OCT" }
                    for month in 0..12 {
                        path { d: "M250 14v4", "transform": "rotate({month * 30} 250 250)" }
                    }
                }
                for (index, year) in years.iter().rev().enumerate() {
                    {groove(year, index, width, year.number == years[0].number)}
                }
                text { class: "signature", "x": "250", "y": "184", "text-anchor": "middle", "iqwqi" }
            }
        }
    }
}

fn groove(year: &Year, index: usize, width: f64, selected: bool) -> Element {
    let n = year.number;
    let radius = 100.0 + (index as f64 + 0.5) * width;
    let band = (width * 0.7).min(13.);
    let edge = radius + band / 2.;
    let (notes, poems) = marks(year, radius, width);
    let poem_count = year.works.len() - year.notes;
    rsx! {
        g { "data-disc-year": "{n}", class: if selected { "track is-selected" } else { "track" },
            circle { class: "track-bed", "cx": "250", "cy": "250", "r": "{radius}", "stroke-width": "{band}" }
            circle { class: "track-edge", "cx": "250", "cy": "250", "r": "{edge}" }
            circle { class: "track-line", "cx": "250", "cy": "250", "r": "{radius}" }
            if poem_count > 0 {
                path { class: "marks poems", "data-marks": "{poem_count}", d: poems }
            }
            if year.notes > 0 {
                path { class: "marks notes", "data-marks": "{year.notes}", d: notes }
            }
            text { class: "matrix-year", "x": "250", "y": "336", "text-anchor": "middle", "{n}" }
            a { href: "#year-{n}", "data-disc-choice": "{n}", tabindex: "-1", "focusable": "false",
                title { "View works from {n}" }
                circle { class: "track-hit", "cx": "250", "cy": "250", "r": "{radius}", "stroke-width": "{width}" }
            }
        }
    }
}

fn marks(year: &Year, radius: f64, width: f64) -> (String, String) {
    let mut notes = String::new();
    let mut poems = String::new();
    let days = if year.works[0].when.date_naive().leap_year() {
        366.
    } else {
        365.
    };
    // Midnight on Jan 1 is twelve o'clock. Stack releases from the same
    // Shanghai calendar day radially, sharing one angle even across kinds.
    for works in year
        .works
        .chunk_by(|a, b| a.when.ordinal() == b.when.ordinal())
    {
        let angle = TAU * f64::from(works[0].when.ordinal0()) / days;
        let (sin, cos) = angle.sin_cos();
        let step = (0.88 * width / works.len() as f64).min(5.);
        let half = (0.68 * step).min(3.6) / 2.;
        let middle = (works.len() - 1) as f64 / 2.;
        for (i, work) in works.iter().enumerate() {
            let r = radius + (i as f64 - middle) * step;
            let path = if work.poem { &mut poems } else { &mut notes };
            for (command, at) in [('M', r - half), ('L', r + half)] {
                let x = 250. + at * sin;
                let y = 250. - at * cos;
                write!(path, "{command}{x:.1} {y:.1}").unwrap();
            }
        }
    }
    (notes, poems)
}
