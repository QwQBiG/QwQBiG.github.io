//! The presentation markup used by the notes. Tokenize only author HTML,
//! never generated Markdown, syntax highlighting or MathML.
use html5gum::{StartTag, Token, Tokenizer};
use pulldown_cmark::{CowStr, Event};
use pulldown_cmark_escape::{escape_html, escape_html_body_text};
use std::fmt::Write;

pub(super) const TABLE: &str =
    r#"<div class="article-table-scroll" tabindex="0" role="group" aria-label="Scrollable table">"#;

#[derive(Clone)]
enum Open {
    Element(String),
    Region,
    WrappedTable,
    BitLabels,
}

impl Open {
    fn name(&self) -> &str {
        match self {
            Self::Element(name) => name,
            Self::Region | Self::BitLabels => "div",
            Self::WrappedTable => "table",
        }
    }

    fn close(self, out: &mut String) {
        write!(out, "</{}>", self.name()).unwrap();
        if matches!(self, Self::WrappedTable) {
            out.push_str("</div>");
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Markup(Vec<Open>);

fn attr<'a>(tag: &'a StartTag<()>, key: &str) -> Option<&'a str> {
    std::str::from_utf8(&tag.attributes.get(key.as_bytes())?.value).ok()
}

// Accept one declaration, never copy the original style into the output.
fn declaration<'a>(tag: &'a StartTag<()>, property: &str) -> Option<&'a str> {
    let style = attr(tag, "style")?.trim();
    let (key, value) = style.strip_suffix(';').unwrap_or(style).split_once(':')?;
    (key.trim() == property).then(|| value.trim())
}

fn title_id(value: &str) -> bool {
    value.ends_with("-header-title")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn container(tag: &StartTag<()>, out: &mut String) -> Option<Open> {
    let count = tag.attributes.len();
    let class = attr(tag, "class");
    match (class, count) {
        (None, 4)
            if attr(tag, "role") == Some("region")
                && attr(tag, "tabindex") == Some("0")
                && declaration(tag, "overflow-x") == Some("auto") =>
        {
            let label = attr(tag, "aria-label")?;
            out.push_str(r#"<div role="region" aria-label=""#);
            escape_html(&mut *out, label).unwrap();
            out.push_str(r#"" tabindex="0" class="article-table-region">"#);
            return Some(Open::Region);
        }
        (None, 1) if declaration(tag, "min-width") == Some("32rem") => {
            out.push_str(r#"<div class="article-table-wide">"#);
        }
        (Some("ip-header-diagram ip-header-wide"), 4)
            if attr(tag, "role") == Some("group") && attr(tag, "tabindex") == Some("0") =>
        {
            let id = attr(tag, "aria-labelledby").filter(|id| title_id(id))?;
            write!(out,r#"<div class="ip-header-diagram ip-header-wide" role="group" tabindex="0" aria-labelledby="{id}">"#).unwrap();
        }
        (Some("ip-header-title"), 2) => {
            let id = attr(tag, "id").filter(|id| title_id(id))?;
            write!(out, r#"<div class="ip-header-title" id="{id}">"#).unwrap();
        }
        (Some(name @ ("ip-cell" | "ip-cell tcp-flags")), 2) => {
            let percent: f64 = declaration(tag, "width")?.strip_suffix('%')?.parse().ok()?;
            let bits = percent * 32.0 / 100.0;
            if !(1.0..=32.0).contains(&bits) || bits.fract() != 0.0 {
                return None;
            }
            write!(
                out,
                r#"<div class="{name}" style="grid-column:span {bits}">"#
            )
            .unwrap();
        }
        (Some("bit-labels"), 1) => {
            out.push_str(r#"<div class="bit-labels">"#);
            return Some(Open::BitLabels);
        }
        (
            Some(
                name @ ("comparison-table" | "poetry-long" | "ip-header-diagram"
                | "ip-header-title" | "ip-row" | "ip-row optional" | "ip-row data"
                | "ip-cell full" | "flag-row"),
            ),
            1,
        ) => {
            write!(out, r#"<div class="{name}">"#).unwrap();
        }
        _ => return None,
    }
    Some(Open::Element("div".into()))
}

impl Markup {
    pub(super) fn in_region(&self) -> bool {
        self.0.iter().any(|e| matches!(e, Open::Region))
    }

    pub(super) fn finish(self, html: &mut String) {
        for element in self.0.into_iter().rev() {
            element.close(html);
        }
    }

    // Unsupported fragments stay literal. Commit
    // the stack only if the entire fragment is valid. A region can span
    // multiple HTML blocks separated by a Markdown table.
    pub(super) fn render(&mut self, raw: &str) -> Option<String> {
        let mut next = self.clone();
        let mut out = String::new();
        let mut tokens = Tokenizer::new(raw);
        while let Some(token) = tokens.next() {
            match token.ok()? {
                Token::String(text) => {
                    escape_html_body_text(&mut out, std::str::from_utf8(&text.value).ok()?)
                        .unwrap();
                }
                Token::StartTag(tag) => {
                    let name = std::str::from_utf8(&tag.name).ok()?;
                    if name == "br" && tag.attributes.is_empty() {
                        out.push_str("<br>");
                        continue;
                    }
                    if tag.self_closing {
                        return None;
                    }
                    if name == "span"
                        && matches!(next.0.last(), Some(Open::BitLabels))
                        && tag.attributes.is_empty()
                    {
                        let Token::String(text) = tokens.next()?.ok()? else {
                            return None;
                        };
                        let bit: u8 = std::str::from_utf8(&text.value).ok()?.trim().parse().ok()?;
                        if bit >= 32
                            || !matches!(tokens.next()?.ok()?, Token::EndTag(t) if t.name == b"span")
                        {
                            return None;
                        }
                        write!(
                            out,
                            r#"<span data-bit="{bit}" style="grid-column:{}">{bit}</span>"#,
                            bit + 1
                        )
                        .unwrap();
                        continue;
                    }
                    let frame = next.open(&tag, name, &mut out)?;
                    next.0.push(frame);
                }
                Token::EndTag(tag) => {
                    let frame = next.0.pop()?;
                    if frame.name().as_bytes() != tag.name.as_slice() {
                        return None;
                    }
                    frame.close(&mut out);
                }
                Token::Comment(_) => {}
                _ => return None,
            }
        }
        *self = next;
        Some(out)
    }

    fn open(&self, tag: &StartTag<()>, name: &str, out: &mut String) -> Option<Open> {
        if name == "div" {
            return container(tag, out);
        }
        if name == "p" && tag.attributes.len() == 1 && attr(tag, "align") == Some("center") {
            out.push_str(r#"<p align="center">"#);
        } else if tag.attributes.is_empty()
            && (phrasing(name)
                || matches!(
                    name,
                    "p" | "table" | "caption" | "thead" | "tbody" | "tfoot" | "tr" | "th" | "td"
                ))
        {
            if name == "table" && !self.in_region() {
                out.push_str(TABLE);
                out.push_str("<table>");
                return Some(Open::WrappedTable);
            }
            write!(out, "<{name}>").unwrap();
        } else {
            return None;
        }
        Some(Open::Element(name.into()))
    }
}

fn phrasing(name: &str) -> bool {
    matches!(
        name,
        "span"
            | "b"
            | "strong"
            | "i"
            | "em"
            | "del"
            | "code"
            | "kbd"
            | "sub"
            | "sup"
            | "mark"
            | "s"
            | "u"
    )
}

/// Promote a literal opening tag only when its partner is in the same
/// text block. In particular, Vec<U> and incomplete tags are plain text.
#[derive(Default)]
pub(super) struct InlineTags(Vec<usize>);

impl InlineTags {
    pub(super) fn render<'a>(&mut self, raw: CowStr<'a>, events: &mut [Event<'a>]) -> Event<'a> {
        if matches!(raw.as_ref(), "<br>" | "<br/>" | "<br />") {
            return Event::InlineHtml(raw);
        }
        if let Some(tag) = raw.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
            if phrasing(tag) {
                self.0.push(events.len());
            } else if let Some(close) = tag.strip_prefix('/')
                && let Some(&pos) = self.0.last()
                && let Event::Text(open) = &events[pos]
                && open.get(1..open.len() - 1) == Some(close)
            {
                self.0.pop();
                events[pos] = Event::InlineHtml(open.clone());
                return Event::InlineHtml(raw);
            }
        }
        Event::Text(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::super::render;
    use anyhow::Result;

    #[test]
    fn packet_fields_and_bit_labels_share_a_grid() -> Result<()> {
        let page = render(
            r#"<div aria-labelledby="ipv4-header-title" role="group"
             tabindex="0" class="ip-header-diagram ip-header-wide">
<div class="ip-header-title" id="ipv4-header-title">首部</div>
<div class="bit-labels"><span>0</span><span>4</span><span>31</span></div>
<div class="ip-row">
<div style="width:9.375%" class="ip-cell">3位<br/>标志</div>
<div class="ip-cell" style="width: 40.625%;">片偏移</div>
<div class="ip-cell" style="width: 50%;">校验和</div>
</div>
</div>"#,
        )?;
        assert!(page.html.contains("aria-labelledby=\"ipv4-header-title\""));
        assert!(page.html.contains(r#"data-bit="4" style="grid-column:5""#));
        assert!(page.html.contains("3位<br>标志"));
        for bits in [3, 13, 16] {
            assert!(page.html.contains(&format!("grid-column:span {bits}\"")));
        }
        Ok(())
    }

    #[test]
    fn text_and_attribute_entities_are_escaped_once() -> Result<()> {
        let page = render(
            r#"<div tabindex="0" role="region" style="overflow-x: auto" aria-label="A &amp; &quot;B&quot;">

| key |
| --- |
| 1 |

</div>

<p align="center"><b>A &amp; B</b></p>

Vec<T> and <kbd>Enter</kbd> or x<sup>2</sup>"#,
        )?;
        assert!(page.html.contains(r#"aria-label="A &amp; &quot;B&quot;""#));
        assert!(!page.html.contains("article-table-scroll"));
        assert!(page.html.contains("<b>A &amp; B</b>"));
        assert!(
            page.html
                .contains("Vec&lt;T&gt; and <kbd>Enter</kbd> or x<sup>2</sup>")
        );
        Ok(())
    }

    #[test]
    fn no_untrusted_styles_attributes_or_unmatched_closers() -> Result<()> {
        for raw in [
            r#"<div class="ip-cell" style="width:50%;position:fixed">"#,
            r#"<div class="ip-cell" style="width:103.125%">"#,
            r#"<div class="ip-cell" style="width:NaN%">"#,
            r#"<div class="ip-header-title" id="waline">"#,
            r#"<div class="ip-row" onmouseover="alert(1)">"#,
            r#"<div class="bit-labels"><span>32</span></div>"#,
            r#"<div class="ip-row"><script>unsafe()</script>"#,
            r#"</div>"#,
        ] {
            let page = render(raw)?;
            assert!(
                !page.html.contains("<div") && !page.html.contains("</div>"),
                "{raw}"
            );
            assert!(!page.html.contains("<script"));
        }
        Ok(())
    }

    #[test]
    fn inline_tags_are_paired_locally_and_generics_are_literal() -> Result<()> {
        let html =
            render("Vec<U> and Map<S> with <em>unfinished\n\nnext</em> <kbd><b>Esc</b></kbd>")?
                .html;
        assert!(html.contains("Vec&lt;U&gt; and Map&lt;S&gt; with &lt;em&gt;unfinished"));
        assert!(html.contains("next&lt;/em&gt; <kbd><b>Esc</b></kbd>"));
        Ok(())
    }

    #[test]
    fn handwritten_tables_scroll_and_code_examples_remain_literal() -> Result<()> {
        let page = render("<table><tr><th>Key</th><td>value</td></tr></table>\n\n`<kbd>A</kbd>`")?;
        assert_eq!(page.html.matches(super::TABLE).count(), 1);
        assert!(page.html.contains("<td>value</td></tr></table></div>"));
        assert!(page.html.contains("&lt;kbd&gt;"));
        Ok(())
    }
}
