//! Render math at build time. Unsupported notation leaves an article on the original site.
use anyhow::Result;
use math_core::{LatexToMathML, MathCoreConfig, MathDisplay};

pub fn convert(source: &str, block: bool) -> Result<String> {
    let config = MathCoreConfig {
        annotation: true,
        ..Default::default()
    };
    let converter = LatexToMathML::new(config, vec![]).expect("no custom macros");
    let display = if block {
        MathDisplay::Block
    } else {
        MathDisplay::Inline
    };
    let result = converter
        .convert_with_local_state(source, display)
        .map_err(|e| anyhow::anyhow!("invalid math: {e}"))?;
    Ok(result.mathml)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_has_native_markup_and_original_notation() -> Result<()> {
        let tex = r"\frac{1}{n} \times 2^{32} \pmod{3}";
        let html = convert(tex, true)?;
        assert!(html.contains("<mfrac") && html.contains("<msup"));
        assert!(html.contains(tex));
        assert!(convert(r"\unrecognizedCommand", false).is_err());
        Ok(())
    }
}
