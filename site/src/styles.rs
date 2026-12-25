//! Serialize each complete, ordered sheet once, before computing its public URL.
//! Avoid rule merging and selector removal. WASM adds classes after first paint.
use anyhow::{Result, anyhow, ensure};
use lightningcss::stylesheet::{ParserOptions, PrinterOptions, StyleSheet};
use lightningcss::targets::{Features, Targets};

// The destination needs to opt in before its external stylesheet arrives.
pub const NAVIGATION: &str = include_str!("../../static/styles/foundation/navigation.css");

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
            // Chrome 109 needs flat selectors for the navigation card. Keep
            // all other features, including modern transitions, as authored.
            targets: Targets {
                include: Features::Nesting,
                ..Default::default()
            },
            ..Default::default()
        })
        .map_err(|error| anyhow!("Printing {name}: {error}"))?
        .code;
    ensure!(
        !css.to_ascii_lowercase().contains("</style"),
        "Invalid inline CSS in {name}"
    );
    #[cfg(feature = "diagnostics")]
    crate::diagnostics::size(name, css.len());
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
    fn flatten_nesting_preserving_specificity_and_media_scope() -> Result<()> {
        let css = compact(
            "dock.css",
            "#dock, .card { & .link { display: grid }
                @media (hover: hover) { & .link { display: flex } }
            }",
        )?;
        assert!(
            css.contains(":is(#dock,.card) .link{display:grid}"),
            "{css}"
        );
        assert!(
            css.contains("(hover:hover){:is(#dock,.card) .link{display:flex}}"),
            "{css}"
        );
        Ok(())
    }

    #[test]
    fn gradient_covers_the_canvas_without_animating_paint() -> Result<()> {
        let canvas = compact("navigation.css", NAVIGATION)?;
        assert!(canvas.contains("background-color:#f7d7e6"));
        let motion = compact(
            "motion.css",
            include_str!("../../static/styles/foundation/motion.css"),
        )?;
        let start = motion.find("@keyframes gradientShift").unwrap();
        let frames = motion[start..].split("}}").next().unwrap();
        assert!(
            frames.contains("transform:") && frames.contains("-75%"),
            "{frames}"
        );
        assert!(!frames.contains("background-position"));
        assert!(motion.contains("prefers-reduced-motion:no-preference"));
        assert!(motion.contains("min-height:100lvh"));
        Ok(())
    }

    #[test]
    fn portrait_and_player_pulses_avoid_layout_and_shadow_repaints() -> Result<()> {
        let home = compact("home.css", crate::home::HOME_CSS)?;
        for (name, property) in [
            ("breathe", "transform:"),
            ("breathe-shadow", "opacity:"),
            ("bar1", "transform:"),
            ("bar2", "transform:"),
            ("bar3", "transform:"),
        ] {
            let start = home.find(&format!("@keyframes {name}{{")).unwrap();
            let frames = home[start..].split("}}").next().unwrap();
            assert!(
                frames.contains(property)
                    && !frames.contains("height:")
                    && !frames.contains("box-shadow"),
                "{frames}"
            );
        }
        Ok(())
    }

    #[test]
    fn full_navigations_reveal_a_live_destination() -> Result<()> {
        let opt_in = compact("navigation.css", NAVIGATION)?;
        assert!(opt_in.contains("types:site") || opt_in.contains("types: site"));
        assert!(opt_in.contains("prefers-reduced-motion:no-preference"));
        let reader = compact("reading.css", crate::reader::CSS)?;
        assert!(reader.contains("::view-transition-old(root)"));
        assert!(reader.contains("::view-transition-new(root)"));
        for sheet in [reader, compact("home.css", crate::home::HOME_CSS)?] {
            assert!(sheet.contains(":active-view-transition-type(site){view-transition-name:none"));
            for name in ["home-departure", "inner-departure"] {
                assert!(sheet.contains(&format!("::view-transition-old({name})")));
                assert!(!sheet.contains(&format!("::view-transition-new({name})")));
            }
        }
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
