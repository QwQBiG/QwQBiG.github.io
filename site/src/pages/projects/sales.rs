//! Read-only sample dashboard. The period switch works before WebAssembly loads.
use dioxus::prelude::*;

// Brand, unit price (CNY) and quarterly sales summed over the four regions.
// https://github.com/QwQBiG/Definitely-not-a-crud/blob/f5cae37803a58e155d3fe2d67d28be74bc2f1163/database/02_seed.sql
const BRANDS: [(&str, u64, [u64; 4]); 5] = [
    ("红旗", 319_800, [3249, 3277, 2306, 3218]),
    ("中华", 117_800, [2350, 2492, 2206, 2685]),
    ("昌河", 28_800, [3271, 3140, 2603, 2853]),
    ("东风", 107_800, [3194, 3261, 2291, 2598]),
    ("吉利", 54_800, [2941, 3993, 2607, 3185]),
];

fn report(period: usize) -> ([u64; BRANDS.len()], u64, u64) {
    let units = BRANDS.map(|(_, _, quarters)| match period {
        0 => quarters.iter().sum(),
        n => quarters[n - 1],
    });
    let revenue = BRANDS
        .iter()
        .zip(units)
        .map(|((_, price, _), n)| price * n)
        .sum();
    (units, units.iter().sum(), revenue)
}

fn quantity(n: u64) -> String {
    if n < 1000 {
        return n.to_string();
    }
    format!("{},{:03}", n / 1000, n % 1000)
}

pub(super) fn dashboard() -> Element {
    rsx! {
        div { class: "sales-chart",
            div { class: "sales-heading", "Vehicle sales" span { "Sample data" } }
            fieldset {
                legend { class: "sr-only", "Sales period" }
                for (period, label) in ["Year", "Q1", "Q2", "Q3", "Q4"].iter().enumerate() {
                    input { class: "sr-only", r#type: "radio", name: "sales-period",
                        id: "sales-{period}", value: "{label}", checked: period == 0 }
                    label { "for": "sales-{period}", "{label}" }
                    {chart(period)}
                }
            }
        }
    }
}

fn chart(period: usize) -> Element {
    let (units, count, revenue) = report(period);
    let billions = revenue as f64 / 1e9;
    // Keep the same scale across quarters so comparisons are meaningful.
    let scale = if period == 0 { 14_000 } else { 4_000 };
    rsx! {
        div { class: "sales-report",
            div { class: "sales-totals",
                span { "Units sold" strong { {quantity(count)} } }
                span { "Revenue (CNY)" strong { "¥{billions:.2}B" } }
            }
            for (i, n) in units.into_iter().enumerate() {
                div { class: "sales-row",
                    span { lang: "zh-CN", {BRANDS[i].0} }
                    span { "aria-hidden": "true", style: "--sold: {n * 100 / scale}%" }
                    span { {quantity(n)} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sales_match_the_course_dataset() {
        let (annual, total, revenue) = report(0);
        assert_eq!(annual, [12050, 9733, 11867, 11344, 12726]);
        assert_eq!((total, revenue), (57_720, 7_262_175_000));
        let quarters = [1, 2, 3, 4].map(report);
        assert_eq!(quarters.map(|q| q.1), [15005, 16163, 12013, 14539]);
        assert_eq!(
            quarters.map(|q| q.2),
            [1_915_545_000, 2_002_326_400, 1_462_125_400, 1_882_178_200]
        );
    }
}
