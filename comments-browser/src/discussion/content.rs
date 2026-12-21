//! Guests get Waline's rendered message. Rebuild a limited inline vocabulary
//! via text nodes and known elements. Never insert or parse live HTML.
use super::{append, display_text};
use web_sys::Element;

fn decode(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn attribute<'a>(mut attrs: &'a str, key: &str) -> Option<&'a str> {
    while let Some((name, value)) = attrs.trim_start().split_once('=') {
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
        let (value, rest) = value[1..].split_once(quote)?;
        if name.trim_end() == key {
            return Some(value);
        }
        attrs = rest;
    }
    None
}

fn link(attrs: &str) -> Option<String> {
    let url = decode(attribute(attrs, "href")?);
    let tail = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = tail.split(['/', '?', '#']).next()?;
    (url.len() <= 2048
        && !host.is_empty()
        && !host.contains('@')
        && !url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\'))
    .then_some(url)
}

fn raster(attrs: &str) -> Option<&str> {
    let src = attribute(attrs, "src")?;
    let (kind, payload) = src.split_once(";base64,")?;
    (matches!(
        kind,
        "data:image/png" | "data:image/jpeg" | "data:image/webp"
    ) && payload.len() <= 1_500_000
        && payload
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)))
    .then_some(src)
}

enum Part<'a> {
    Text(&'a str),
    Start(&'a str, Option<String>),
    End(&'a str),
    Attachment(&'a str),
}

// Accept only the simple tags emitted by Waline. Unknown tags never become
// nodes. The same stream produces a plain-text reference on another page.
fn parts<'a>(html: &'a str, mut emit: impl FnMut(Part<'a>)) {
    use Part::*;
    let mut image = false;
    let mut chunks = html.trim().split('<').peekable();
    emit(Text(chunks.next().unwrap_or_default()));
    while let Some(chunk) = chunks.next() {
        let Some((tag, rest)) = chunk.split_once('>') else {
            continue;
        };
        let (name, attrs) = tag.split_once(' ').unwrap_or((tag, ""));
        // Waline also writes a source newline between paragraphs. Keep one
        // break between successive lines and none after the final paragraph.
        let rest = if matches!(name, "/p" | "/li" | "br" | "br/") {
            let rest = rest.trim_start_matches(['\r', '\n']);
            if !rest.is_empty() || chunks.peek().is_some() {
                emit(Text("\n"));
            }
            rest
        } else {
            rest
        };
        match name {
            "strong" | "b" | "em" | "i" | "code" => emit(Start(name, None)),
            "a" => {
                if let Some(url) = link(attrs) {
                    emit(Start(name, Some(url)));
                }
            }
            "/a" | "/strong" | "/b" | "/em" | "/i" | "/code" => emit(End(&name[1..])),
            "img" if !attrs.contains("wl-emoji") => {
                if !image && let Some(src) = raster(attrs) {
                    image = true;
                    emit(Attachment(src));
                } else {
                    emit(Text("[Image]"));
                }
            }
            _ => {}
        }
        if !rest.is_empty() {
            emit(Text(rest));
        }
    }
}

pub(super) fn excerpt(html: &str) -> String {
    let mut message = String::new();
    parts(html, |part| {
        if let Part::Text(value) = part {
            message.push_str(value);
        }
    });
    decode(message.trim()).chars().take(96).collect()
}

pub(super) fn render(body: &Element, html: &str, original: &str) {
    let mut stack = vec![("", body.clone())];
    let mut empty = true;
    parts(html, |part| {
        let (name, parent) = stack.last().unwrap();
        match part {
            Part::Text(value) => {
                empty &= value.trim().is_empty();
                if !value.is_empty() {
                    let _ = parent.append_with_str_1(&display_text(&decode(value)));
                }
            }
            Part::Start(tag, href) if stack.len() < 10 => {
                let node = append(parent, tag, "", "");
                if let Some(url) = href {
                    let _ = node.set_attribute("href", &url);
                    let _ = node.set_attribute("target", "_blank");
                    let _ = node.set_attribute("rel", "noopener noreferrer nofollow ugc");
                }
                stack.push((tag, node));
            }
            Part::End(tag) if tag == *name => {
                stack.pop();
            }
            Part::Attachment(src) => {
                empty = false;
                let img = append(body, "img", "wl-image", "");
                let _ = img.set_attribute("alt", "Comment attachment");
                let _ = img.set_attribute("loading", "lazy");
                let _ = img.set_attribute("src", src);
            }
            _ => {}
        }
    });
    if empty {
        body.set_text_content(Some(&display_text(original)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waline_block_boundaries_do_not_add_blank_lines() {
        let mut output = String::new();
        parts(
            "<p>One</p>\n<p>Two<br />\n<strong>Three</strong></p>\n",
            |part| {
                if let Part::Text(value) = part {
                    output.push_str(value);
                }
            },
        );
        assert_eq!(output, "One\nTwo\nThree");
    }

    #[test]
    fn permitted_links_preserve_text_and_reject_other_schemes() {
        assert_eq!(
            link("class='link' href=\"https://example.org/?a=1&amp;b=2\"").as_deref(),
            Some("https://example.org/?a=1&b=2")
        );
        for url in [
            "javascript:alert(1)",
            "data:text/html,",
            "//example.org",
            "https://user@example.org",
            "http://",
            "https://x.com\n",
        ] {
            assert!(link(&format!("href='{url}'")).is_none());
        }
        assert!(link("data-href='https://example.org/'").is_none());
        assert_eq!(
            excerpt("<p><strong>1 &lt; 2</strong><br><a href='javascript:a'>line</a></p>"),
            "1 < 2\nline"
        );
    }

    #[test]
    fn only_inline_raster_attachments_are_displayed() {
        assert_eq!(
            excerpt(
                r#"<img class="wl-emoji" src="https://example.org/icon"><img src="https://example.org/photo">"#
            ),
            "[Image]"
        );
        assert_eq!(
            raster("src='data:image/jpeg;base64,AA=='"),
            Some("data:image/jpeg;base64,AA==")
        );
        assert!(raster("src='data:image/svg+xml;base64,AA=='").is_none());
        assert!(raster("src='data:image/png;base64,a;b'").is_none());
    }
}
