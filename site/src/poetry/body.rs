//! Poetry uses the same safe Markdown renderer as the technical notes.
//! A hard break ends a verse line. A soft break stays within its paragraph.
use anyhow::Result;
use pulldown_cmark::{Event, Parser};
use std::borrow::Cow;

pub(super) fn render(markdown: &str) -> Result<String> {
    let source = verse_quotes(markdown);
    let rendered = crate::markdown::render_with_routes(&source, |path| {
        matches!(path, "/calendar/" | "/gallery/" | "/poetry/")
    })?;
    Ok(rendered.html)
}

// The original typography pass joins adjacent text across hard breaks before
// deciding quote direction. Preserve the closing quote at such line starts
// (e.g. in LDDDL) without rewriting authored curly quotes or code.
fn verse_quotes(source: &str) -> Cow<'_, str> {
    if !source.contains("\n\"") {
        return Cow::Borrowed(source);
    }
    let mut adjusted = String::new();
    let mut start = 0;
    let mut after_break = false;
    for (event, range) in Parser::new(source).into_offset_iter() {
        if after_break
            && matches!(&event, Event::Text(text) if text.starts_with('"'))
            && source[range.start..].starts_with('"')
            && source[..range.start]
                .trim_end()
                .trim_end_matches('\\')
                .trim_end()
                .ends_with(|c: char| c.is_alphanumeric() || matches!(c, '.' | '!' | '?'))
        {
            adjusted.push_str(&source[start..range.start]);
            adjusted.push('”');
            start = range.start + 1;
        }
        after_break = event == Event::HardBreak;
    }
    if start == 0 {
        return Cow::Borrowed(source);
    }
    adjusted.push_str(&source[start..]);
    Cow::Owned(adjusted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_verse_lines_from_stanzas_and_prose() -> Result<()> {
        let html = render("甲  \n乙\n丙\n\n丁\n\n---\n\n**日期**：24.1.1")?;
        assert!(html.contains("<p>甲<br />\n乙\n丙</p>\n<p>丁</p>"));
        assert!(html.contains("<hr />\n<p><strong>日期</strong>：24.1.1</p>"));
        Ok(())
    }

    #[test]
    fn preserve_english_punctuation_at_line_breaks() -> Result<()> {
        let html = render("It's late...  \nIt means: \"Love\".  \n\"L: a \"letter\".  \n“Left”")?;
        assert!(
            html.contains(
                "It’s late…<br />\nIt means: “Love”.<br />\n”L: a “letter”.<br />\n“Left”"
            )
        );
        assert_eq!(
            html,
            render("It's late...\\\nIt means: \"Love\".\\\n\"L: a \"letter\".\\\n“Left”")?
        );
        assert_eq!(
            verse_quotes("```\nEnd.  \n\"Quote\n```"),
            "```\nEnd.  \n\"Quote\n```"
        );
        Ok(())
    }

    #[test]
    fn allow_only_the_exact_long_prose_wrapper() -> Result<()> {
        let html = render(
            "<div class=\"poetry-long\">\n\n**玉兰**\n\n</div>\n\n<div class=\"poetry-long\" onclick=\"unsafe()\">\n\n<script>unsafe()</script>\n\n</div>",
        )?;
        assert!(html.contains("<div class=\"poetry-long\">\n<p><strong>玉兰</strong></p>\n</div>"));
        assert_eq!(html.matches("<div ").count(), 1);
        assert_eq!(html.matches("</div>").count(), 1);
        assert!(!html.contains("<script"));
        Ok(())
    }
}
