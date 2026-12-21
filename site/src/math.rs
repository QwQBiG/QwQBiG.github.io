//! Render math at build time. Invalid notation stops generation before the preview changes.
use anyhow::Result;
use math_core::{LatexToMathML, MathCoreConfig, MathDisplay};
use std::sync::LazyLock;

// Share the immutable configuration. Macros and equation numbers stay local to each expression.
static CONVERTER: LazyLock<LatexToMathML> = LazyLock::new(|| {
    let config = MathCoreConfig {
        annotation: true,
        ..Default::default()
    };
    LatexToMathML::new(config, vec![]).expect("no custom macros")
});

pub fn convert(source: &str, block: bool) -> Result<String> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("formula");
    // The HTML parent scrolls. Constraining a centered MathML box itself can
    // put its leftmost symbols outside the reachable scroll range.
    let (display, wrapper) = if block {
        (
            MathDisplay::Block,
            r#"<span class="article-math math-block" tabindex="0" role="group" aria-label="Equation">"#,
        )
    } else {
        (MathDisplay::Inline, r#"<span class="article-math">"#)
    };
    let result = CONVERTER
        .convert_with_local_state(source, display)
        .map_err(|e| anyhow::anyhow!("invalid math: {e}"))?;
    Ok(format!("{wrapper}{}</span>", result.mathml))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_has_native_markup_and_original_notation() -> Result<()> {
        let tex = r"\frac{1}{n} \times 2^{32} \pmod{3}";
        let html = convert(tex, true)?;
        assert!(html.contains(r#"tabindex="0""#));
        assert!(html.contains(r#"<math display="block">"#));
        assert!(html.contains("<mfrac") && html.contains("<msup"));
        assert!(html.contains(tex));
        assert!(convert(r"\unrecognizedCommand", false).is_err());
        Ok(())
    }

    #[test]
    fn inline_formulas_keep_comparisons_as_text_without_extra_tab_stops() -> Result<()> {
        let html = convert("a < b > c", false)?;
        assert!(html.starts_with(r#"<span class="article-math"><math>"#));
        assert!(!html.contains("tabindex"));
        let annotation = r#"<annotation encoding="application/x-tex">a &lt; b &gt; c</annotation>"#;
        assert!(html.contains(annotation));
        Ok(())
    }
}
