//! Turn published Markdown into a self-contained reading fragment at build time.
mod code;
mod markup;

use markup::{InlineTags, Markup, TABLE};

use anyhow::{Result, bail};
use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub depth: u8,
    pub slug: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub html: String,
    /// Only headings shown in the desktop and mobile contents lists.
    pub headings: Vec<Heading>,
}

fn parse(body: &str) -> Parser<'_> {
    Parser::new_ext(
        body,
        Options::ENABLE_TABLES
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_SMART_PUNCTUATION
            | Options::ENABLE_MATH,
    )
}

fn language(kind: &CodeBlockKind<'_>) -> String {
    let label = match kind {
        CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or(""),
        CodeBlockKind::Indented => "",
    };
    if !label.is_empty()
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-#_".contains(&b))
    {
        label.to_ascii_lowercase()
    } else {
        "plaintext".into()
    }
}

// Check actual parser events so dollars in shell examples and escaped delimiters
// never send an ordinary article back to the original site.
pub fn supported(body: &str) -> bool {
    let mut parser = parse(body);
    while let Some(event) = parser.next() {
        match event {
            Event::InlineMath(src) if crate::math::convert(&src, false).is_err() => return false,
            Event::DisplayMath(src) if crate::math::convert(&src, true).is_err() => return false,
            Event::Start(Tag::CodeBlock(kind)) if language(&kind) == "mermaid" => {
                let Ok(source) = fence(&mut parser) else {
                    return false;
                };
                if crate::figures::lookup(&source).is_none() {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

fn fence<'a>(parser: &mut impl Iterator<Item = Event<'a>>) -> Result<String> {
    let mut source = String::new();
    for item in parser.by_ref() {
        match item {
            Event::End(TagEnd::CodeBlock) => return Ok(source),
            Event::Text(text) => source.push_str(&text),
            _ => bail!("unexpected markup in code block"),
        }
    }
    bail!("unclosed code block")
}

fn heading_slug(text: &str, used: &mut HashSet<String>) -> String {
    // Preserve repeated spaces and hyphens. Existing links depend on each one.
    let base: String = text
        .to_lowercase()
        .chars()
        .filter(|c| {
            c.is_alphabetic() || c.is_ascii_digit() || matches!(c, '０'..='９' | ' ' | '-' | '_')
        })
        .map(|c| if c == ' ' { '-' } else { c })
        .collect();
    let mut slug = base.clone();
    let mut serial = 0;
    while !used.insert(slug.clone()) {
        serial += 1;
        slug = format!("{base}-{serial}");
    }
    // Astro 5 removes a single trailing hyphen after disambiguation.
    if slug.ends_with('-') {
        slug.pop();
    }
    slug
}

fn destination(url: &mut CowStr<'_>, local: bool) {
    let scheme = url.split(['/', '?', '#']).next().unwrap_or_default();
    if let Some((name, _)) = scheme.split_once(':')
        && !matches!(
            name.to_ascii_lowercase().as_str(),
            "http" | "https" | "mailto"
        )
    {
        *url = "#".into();
    } else if !local && url.starts_with('/') && !url.starts_with("//") {
        *url = format!("https://iqwqi.win{url}").into();
    }
}

#[cfg(test)]
pub fn render(body: &str) -> Result<Rendered> {
    render_with_routes(body, |_| false)
}

pub fn render_with_routes(body: &str, is_local: impl Fn(&str) -> bool) -> Result<Rendered> {
    let mut headings = Vec::new();
    let mut used = HashSet::new();
    let mut events = Vec::new();
    let mut parser = parse(body).peekable();
    let mut heading = None;
    let mut markup = Markup::default();
    let mut inline = InlineTags::default();
    while let Some(mut event) = parser.next() {
        if matches!(
            event,
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::TableCell | TagEnd::Item)
        ) {
            inline = InlineTags::default();
        }
        let display = matches!(event, Event::DisplayMath(_));
        match &mut event {
            Event::Start(Tag::Heading { .. }) => heading = Some((events.len(), String::new())),
            Event::Text(value) | Event::Code(value) => {
                if let Some((_, text)) = &mut heading {
                    text.push_str(value);
                }
            }
            Event::End(TagEnd::Heading(level)) => {
                let (start, text) = heading.take().expect("balanced Markdown headings");
                let slug = heading_slug(&text, &mut used);
                if let Event::Start(Tag::Heading { id, .. }) = &mut events[start] {
                    *id = Some(slug.clone().into());
                }
                let depth = *level as u8;
                if depth <= 3 {
                    headings.push(Heading { depth, slug, text });
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = language(kind);
                let source = fence(&mut parser)?;
                let html = if lang == "mermaid" {
                    let figure = crate::figures::lookup(&source)
                        .ok_or_else(|| anyhow::anyhow!("missing diagram"))?;
                    crate::diagram::view(figure.src, figure.width, figure.height, figure.alt)
                } else {
                    code::render(&source, &lang)?
                };
                event = Event::Html(html.into());
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                let path = dest_url.split(['?', '#']).next().unwrap_or_default();
                let local = matches!(
                    path,
                    "/" | "/timer/"
                        | "/cs/"
                        | "/tags/"
                        | "/series/"
                        | "/archives/"
                        | "/search/"
                        | "/friends/"
                        | "/about/"
                        | "/poetry/"
                        | "/calendar/"
                        | "/gallery/"
                        | "/garden/"
                ) || is_local(path);
                destination(dest_url, local);
            }
            Event::Start(Tag::Image { dest_url, .. }) => destination(dest_url, false),
            Event::Start(Tag::Table(_)) if !markup.in_region() => {
                events.push(Event::Html(TABLE.into()));
            }
            Event::End(TagEnd::Table) if !markup.in_region() => {
                events.push(event);
                event = Event::Html("</div>".into());
            }
            Event::Start(Tag::HtmlBlock) => {
                // The Markdown parser can split a single tag across several lines.
                let mut raw = String::new();
                for part in parser.by_ref() {
                    match part {
                        Event::Html(line) => raw.push_str(&line),
                        Event::End(TagEnd::HtmlBlock) => break,
                        _ => bail!("unexpected event in HTML block"),
                    }
                }
                event = match markup.render(&raw) {
                    Some(safe) => Event::Html(safe.into()),
                    None => Event::Text(raw.into()),
                };
            }
            Event::InlineHtml(tag) => event = inline.render(tag.clone(), &mut events),
            Event::Html(raw) => event = Event::Text(raw.clone()),
            Event::InlineMath(src) | Event::DisplayMath(src) => {
                // Double dollars within a sentence still belong to that paragraph.
                let block = display
                    && matches!(events.last(), Some(Event::Start(Tag::Paragraph)))
                    && matches!(parser.peek(), Some(Event::End(TagEnd::Paragraph)));
                let markup = crate::math::convert(src, block)?;
                if let Some((_, text)) = &mut heading {
                    // Astro slugged both visual copies and the TeX annotation in a KaTeX heading.
                    let visual = markup
                        .split("<annotation")
                        .next()
                        .unwrap_or_default()
                        .split('>')
                        .filter_map(|chunk| chunk.split_once('<').map(|(label, _)| label))
                        .collect::<String>();
                    text.push_str(&visual);
                    text.push_str(src);
                    text.push_str(&visual);
                }
                event = Event::InlineHtml(markup.into());
            }
            _ => {}
        }
        events.push(event);
    }
    let mut html = String::new();
    html::push_html(&mut html, events.into_iter());
    markup.finish(&mut html);
    Ok(Rendered { html, headings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_share_ids_with_the_contents_and_old_links() -> Result<()> {
        let page = render(
            "# Axum HelloWorld 项目笔记\n## 3. 编写代码 (`src/main.rs`)\n### **代码：**\n### 代码\n#### 细节\n## map/set - 有序关联容器",
        )?;
        let ids: Vec<_> = page.headings.iter().map(|h| h.slug.as_str()).collect();
        assert_eq!(
            ids,
            [
                "axum-helloworld-项目笔记",
                "3-编写代码-srcmainrs",
                "代码",
                "代码-1",
                "mapset---有序关联容器"
            ]
        );
        for id in ids {
            assert!(page.html.contains(&format!(r#"id="{id}""#)));
        }
        assert!(page.html.contains("<code>src/main.rs</code>"));
        assert!(page.html.contains(r#"<h4 id="细节">"#));
        Ok(())
    }

    #[test]
    fn retain_fragments_and_queries_when_resolving_article_links() -> Result<()> {
        let page = render_with_routes(
            "[Local](/cs/posts/a/#toc) [Live](/tags/rust/?q=a&from=b) [Anchor](#toc) [Home](/)",
            |path| path == "/cs/posts/a/",
        )?;
        for url in [
            "/cs/posts/a/#toc",
            "https://iqwqi.win/tags/rust/?q=a&amp;from=b",
            "#toc",
            "/",
        ] {
            assert!(
                page.html.contains(&format!(r#"href="{url}""#)),
                "{}",
                page.html
            );
        }
        Ok(())
    }

    #[test]
    fn tables_get_one_scroll_region_even_inside_author_markup() -> Result<()> {
        let table = "| tool | version |\n|---|---|\n| a<br>b | 1 |\n";
        let page = render(&format!(
            r#"<div role="region" aria-label="工具" tabindex="0" style="overflow-x:auto;">
<div style="min-width:32rem;">

{table}
</div>
</div>

{table}"#
        ))?;
        assert_eq!(page.html.matches("<table>").count(), 2);
        assert_eq!(page.html.matches(TABLE).count(), 1);
        assert!(page.html.contains("aria-label=\"工具\""));
        assert!(page.html.contains("a<br>b"));
        Ok(())
    }

    #[test]
    fn math_keeps_legacy_heading_links() -> Result<()> {
        let page = render(r"#### 3. 快速幂（求 $a^b \pmod p$）")?;
        assert!(page.html.contains("3-快速幂求-abmodpab-pmod-pabmodp"));
        Ok(())
    }

    #[test]
    fn authored_text_cannot_inject_active_content() -> Result<()> {
        let page = render(
            "<script>alert('x')</script>\n\n[unsafe](javascript:foo)\n\n![photo](/assets/example.jpg)\n\n```rust\"onclick=\"foo\n</code><script>x</script>\n```",
        )?;
        assert!(!page.html.contains("<script>"));
        assert!(!page.html.contains("javascript:"));
        assert!(!page.html.contains("onclick="));
        assert!(page.html.contains("https://iqwqi.win/assets/example.jpg"));
        Ok(())
    }

    #[test]
    fn special_renderers_are_detected_only_in_context() {
        let mut used = HashSet::new();
        assert_eq!(heading_slug("O(N²) 陷阱", &mut used), "on-陷阱");
        assert_eq!(heading_slug("果酱哈^-^", &mut used), "果酱哈");
        assert!(supported("Inline $O(1)$ and display $$a+b$$"));
        assert!(!supported("```mermaid\ngraph LR\n```"));
        assert!(supported("`$N$`\n\n```bash\necho $USER $HOME\n```"));
    }

    #[test]
    fn fence_rows_keep_whitespace_and_fold_at_the_legacy_threshold() -> Result<()> {
        let page = render(&format!(
            "```text\n{}\n```\n\n```text\n{}\n```",
            "空  \n".repeat(13),
            "  \n".repeat(14)
        ))?;
        assert_eq!(page.html.matches("class=\"line\"").count(), 29);
        assert_eq!(page.html.matches("class=\"code-fold-toggle\"").count(), 1);
        assert_eq!(page.html.matches("class=\"code-search-btn\"").count(), 2);
        assert_eq!(page.html.matches("空  \n").count(), 13);
        Ok(())
    }

    #[test]
    fn code_colors_and_bracket_pairs_are_static() -> Result<()> {
        let page = render("```rust\nfn main() {\n    let x = \"(\"; // [\n}\n```")?;
        assert!(page.html.contains("token keyword declaration"));
        assert!(page.html.contains("token comment"));
        assert_eq!(page.html.matches("data-bracket-pair=").count(), 4);
        assert!(!page.html.contains("rainbow-bracket-unmatched"));
        Ok(())
    }

    #[test]
    fn display_math_uses_paragraph_context() -> Result<()> {
        let page = render("目标为：\n$$ a+b $$\n\n$$ c+d $$\n\n$e$")?;
        assert_eq!(page.html.matches("article-math").count(), 3);
        assert_eq!(page.html.matches("math-block").count(), 1);
        let (_, display) = page.html.split_once("math-block").unwrap();
        assert!(display.contains("c+d") && !display.contains("a+b"));
        Ok(())
    }
}
