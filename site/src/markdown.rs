//! Turn published Markdown into a self-contained reading fragment at build time.
mod code;
mod markup;

use markup::{InlineTags, Markup, TABLE};

use anyhow::{Context, Result, bail};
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
    /// The original Markdown anchor when the article header carries the first H1.
    pub title_id: Option<String>,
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
    // Keep existing anchors, including the single trailing hyphen rule.
    // Check the final id so "chapter-" and "chapter" cannot collide.
    let first = base.strip_suffix('-').unwrap_or(&base);
    let mut slug = if first.is_empty() { "section" } else { first }.to_owned();
    let mut serial = 0;
    while !used.insert(slug.clone()) {
        serial += 1;
        slug = format!("{base}-{serial}");
    }
    slug
}

fn destination(url: &mut CowStr<'_>) {
    let scheme = url.split(['/', '?', '#']).next().unwrap_or_default();
    if let Some((name, _)) = scheme.split_once(':')
        && !matches!(
            name.to_ascii_lowercase().as_str(),
            "http" | "https" | "mailto"
        )
    {
        *url = "#".into();
    } else if let Some(local) = url.strip_prefix("https://iqwqi.win/")
        && !local.starts_with(['/', '\\'])
    {
        *url = format!("/{local}").into();
    }
}

// Spaces next to Han characters are optional in mixed titles such as
// "C++ 基础". Keep word boundaries elsewhere, along with case and punctuation.
fn title_key(text: &str) -> String {
    let han = |ch| matches!(ch, '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{323af}');
    let mut key = String::new();
    for word in text.split_whitespace() {
        if !key.is_empty() && !key.ends_with(han) && !word.starts_with(han) {
            key.push(' ');
        }
        key.push_str(word);
    }
    key
}

pub fn render(body: &str) -> Result<Rendered> {
    render_with_title(body, None)
}

pub fn render_with_title(body: &str, title: Option<&str>) -> Result<Rendered> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("markdown");
    let mut diagram = 0;
    let mut headings = Vec::new();
    let mut title_id = None;
    let mut used = [
        "waline",
        "back-to-top",
        "series-navigation-title",
        "reader-module",
    ]
    .map(String::from)
    .into_iter()
    .collect();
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
                let depth = *level as u8;
                let promote = start == 0
                    && depth == 1
                    && title_id.is_none()
                    && !text.trim().is_empty()
                    && events[1..].iter().all(|e| matches!(e, Event::Text(_)))
                    && title.is_some_and(|name| title_key(name) == title_key(&text));
                if depth <= 3 {
                    headings.push(Heading {
                        depth,
                        slug: slug.clone(),
                        text,
                    });
                }
                // Reserve the original slug and retain its contents entry even
                // when the header takes over rendering this one heading.
                if promote {
                    title_id = Some(slug);
                    events.clear();
                    continue;
                }
                if let Event::Start(Tag::Heading { id, .. }) = &mut events[start] {
                    *id = Some(slug.into());
                }
                // Wrap plain headings at the slash in e.g. unordered_map/unordered_set.
                // Work after slug assignment, leaving rich markup and code alone.
                if matches!(&events[start + 1..], [Event::Text(t)] if t.contains('/'))
                    && let Some(Event::Text(label)) = events.pop()
                {
                    for (i, part) in label.split_inclusive('/').enumerate() {
                        if i > 0 {
                            events.push(Event::InlineHtml("<wbr>".into()));
                        }
                        events.push(Event::Text(part.to_owned().into()));
                    }
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = language(kind);
                let source = fence(&mut parser)?;
                let html = if lang == "mermaid" {
                    diagram += 1;
                    crate::figures::render(&source)
                        .with_context(|| format!("Mermaid block {diagram}"))?
                } else {
                    code::render(&source, &lang)?
                };
                event = Event::Html(html.into());
            }
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                destination(dest_url)
            }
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
                    // Published heading links include both visual copies and the TeX annotation.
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
    Ok(Rendered {
        html,
        title_id,
        headings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn article_header_keeps_the_first_anchor_and_later_slug_numbers() -> Result<()> {
        let body = "# C++ 基础\n\n# C++ 基础\n\n## 例子\n\n正文";
        let original = render(body)?;
        for title in ["C++基础", "C++ 基础"] {
            let page = render_with_title(body, Some(title))?;
            assert_eq!(page.title_id.as_deref(), Some("c-基础"));
            assert_eq!(page.headings, original.headings);
            assert_eq!(page.html.matches("<h1 ").count(), 1);
            assert!(page.html.starts_with(r#"<h1 id="c-基础-1">"#));
            assert!(page.html.contains("<p>正文</p>"));
        }
        Ok(())
    }

    #[test]
    fn soft_breaks_leave_heading_text_anchors_and_code_intact() -> Result<()> {
        let page = render("## map/set\n\n## `a/b`\n\na/b")?;
        assert_eq!(page.headings[0].text, "map/set");
        assert_eq!(page.headings[0].slug, "mapset");
        assert!(page.html.contains("map/<wbr>set"));
        assert_eq!(page.html.matches("<wbr>").count(), 1);
        Ok(())
    }

    #[test]
    fn distinct_or_formatted_headings_remain_in_the_body() -> Result<()> {
        for (title, body) in [
            ("AB CD", "# A BCD"),
            ("C++", "# C"),
            ("Rust", "# rust"),
            ("Rust", "前言\n\n# Rust"),
            ("Rust", "## Rust"),
            ("Rust", "# `Rust`"),
            ("Rust", "# [Rust](/)"),
            ("Rust", "# **Rust**"),
        ] {
            assert_eq!(
                render_with_title(body, Some(title))?,
                render(body)?,
                "{body}"
            );
        }
        Ok(())
    }

    #[test]
    fn headings_cannot_shadow_the_comment_host_or_each_other() -> Result<()> {
        let page = render("## Waline\n## Rust-\n## Rust\n## !!!")?;
        assert_eq!(
            page.headings
                .iter()
                .map(|h| h.slug.as_str())
                .collect::<Vec<_>>(),
            ["waline-1", "rust", "rust-1", "section"]
        );
        Ok(())
    }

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
        let page = render(
            "[Local](/cs/posts/a/#toc) [Local](https://iqwqi.win/tags/rust/?q=a&from=b) [Anchor](#toc) [Home](/) [External](https://iqwqi.win.example.org/test)",
        )?;
        for url in [
            "/cs/posts/a/#toc",
            "/tags/rust/?q=a&amp;from=b",
            "https://iqwqi.win.example.org/test",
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
        assert!(page.html.contains("src=\"/assets/example.jpg\""));
        Ok(())
    }

    #[test]
    fn special_renderers_are_detected_only_in_context() {
        let mut used = HashSet::new();
        assert_eq!(heading_slug("O(N²) 陷阱", &mut used), "on-陷阱");
        assert_eq!(heading_slug("果酱哈^-^", &mut used), "果酱哈");
        assert!(render("Inline $O(1)$ and display $$a+b$$").is_ok());
        assert!(render("```mermaid\ngraph LR\n```").is_err());
        assert!(render("`$N$`\n\n```bash\necho $USER $HOME\n```").is_ok());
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
