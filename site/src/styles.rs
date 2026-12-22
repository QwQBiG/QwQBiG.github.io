//! Serialize each complete, ordered sheet once, before computing its public URL.
//! Avoid rule merging and selector removal. WASM adds classes after first paint.
use anyhow::{Result, anyhow, ensure};
use lightningcss::stylesheet::{ParserOptions, PrinterOptions, StyleSheet};

pub fn compact(name: &str, source: &str) -> Result<String> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("css");
    let sheet = StyleSheet::parse(
        source,
        ParserOptions {
            filename: name.to_owned(),
            ..Default::default()
        },
    )
    .map_err(|error| anyhow!("Parsing {name}: {error}"))?;
    let css = sheet
        .to_css(PrinterOptions {
            minify: true,
            ..Default::default()
        })
        .map_err(|error| anyhow!("Printing {name}: {error}"))?
        .code;
    ensure!(
        !css.to_ascii_lowercase().contains("</style"),
        "Invalid inline CSS in {name}"
    );
    Ok(css)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_license_dynamic_states_and_order() -> Result<()> {
        let css = compact(
            "fixture.css",
            "/*! notice */ /* note */ .active {display:grid} @media (width < 600px) { .active { display:flex } }",
        )?;
        assert!(css.contains("notice") && !css.contains("note"));
        assert_eq!(css.matches(".active").count(), 2);
        assert!(css.find("grid").unwrap() < css.find("flex").unwrap());
        assert!(compact("bad.css", "a{content:'</STYLE>'}").is_err());
        Ok(())
    }

    #[test]
    fn only_reader_swaps_use_snapshots() -> Result<()> {
        let reader = compact("reading.css", crate::reader::CSS)?;
        assert!(reader.contains("::view-transition-old(root)"));
        assert!(reader.contains("::view-transition-new(root)"));
        // Full navigations keep the live page until the next paint.
        assert!(!reader.contains("@view-transition"));
        Ok(())
    }

    #[test]
    fn profile_pages_do_not_carry_the_article_typography() {
        for source in [crate::profile::ABOUT_CSS, crate::profile::FRIENDS_CSS] {
            assert!(!source.contains(".prose"));
        }
        assert!(crate::reader::CSS.contains(".prose"));
    }
}
