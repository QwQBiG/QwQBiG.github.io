//! The browser gets the original reader's toolbar, line and color classes.
//! No grammar data or Markdown parser is shipped with article pages.
use anyhow::Result;
use pulldown_cmark_escape::escape_html_body_text;
use std::{collections::HashMap, fmt::Write, sync::LazyLock};
use syntect::{
    easy::ScopeRangeIterator,
    parsing::{ParseState, Scope, ScopeStack, SyntaxSet},
};

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

fn display_name(lang: &str) -> String {
    match lang {
        "c++" | "cpp" => "C++",
        "text" | "plain" | "txt" => "Text",
        "sh" => "Shell",
        "powershell" => "PowerShell",
        "javascript" => "JavaScript",
        "typescript" => "TypeScript",
        "rs" => "Rust",
        "xml" | "yaml" | "toml" | "js" | "ts" | "html" | "json" | "css" | "sql" => {
            return lang.to_ascii_uppercase();
        }
        _ => {
            let mut name = lang.to_owned();
            name[..1].make_ascii_uppercase();
            return name;
        }
    }
    .into()
}

// Render the toolbar disabled until its delegated event listeners are installed.
// Consequently loading the reader cannot push the article down.
fn toolbar(out: &mut String, lang: &str, fold: bool) {
    let name = display_name(lang);
    write!(out, r#"<div class="code-header" lang="en"><button disabled type="button" class="code-lang-btn" title="Toggle line numbers" aria-label="{name} line numbers" aria-pressed="true"><span>{name}</span></button><div class="code-header-buttons">"#).unwrap();
    out.push_str(r#"<button disabled class="code-search-btn" title="Find in this block" aria-label="Find in this block"><svg aria-hidden="true" viewBox="0 0 24 24" width="14" height="14"><path fill="currentColor" d="M15.5 14h-.79l-.28-.27A6.471 6.471 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"/></svg></button>"#);
    if fold {
        out.push_str(r#"<button disabled class="code-fold-toggle" title="Collapse code" aria-label="Collapse code" aria-expanded="true"><svg aria-hidden="true" viewBox="0 0 24 24"><path d="M7.41 8.59L12 13.17l4.59-4.58L18 10l-6 6-6-6 1.41-1.41z"/></svg></button>"#);
    }
    out.push_str(r#"<button disabled class="custom-copy-code">Copy</button></div></div>"#);
}

pub fn render(source: &str, lang: &str) -> Result<String> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("highlight");
    // A trailing LF counts for the legacy fold threshold but draws no extra row.
    let lines = source.split_inclusive('\n');
    let rows = lines.clone().count();
    let count = rows + usize::from(source.is_empty() || source.ends_with('\n'));
    let mut out = format!(r#"<pre class="language-{lang}">"#);
    toolbar(&mut out, lang, count > 15);
    // Tutorials often have many medium-sized examples. Keep tiny snippets
    // in normal flow and reserve the unwrapped height of the rest.
    if rows >= 6 {
        write!(
            out,
            r#"<div class="code-content long-code" style="--code-rows:{rows}">"#
        )
        .unwrap();
    } else {
        out.push_str(r#"<div class="code-content">"#);
    }
    write!(
        out,
        r#"<code class="language-{lang}" data-code-lines="{count}">"#
    )
    .unwrap();
    let syntax = SYNTAXES
        .find_syntax_by_token(lang)
        .unwrap_or_else(|| SYNTAXES.find_syntax_plain_text());
    let mut parser = ParseState::new(syntax);
    let mut scopes = ScopeStack::new();
    let mut classes = HashMap::new();
    let mut block = Block::default();
    for line in lines {
        let ops = parser.parse_line(line, &SYNTAXES)?;
        for (range, op) in ScopeRangeIterator::new(&ops, line) {
            scopes.apply(op)?;
            let tail = &line[range.end..];
            let text = line[range].trim_end_matches('\n');
            if text.is_empty() {
                continue;
            }
            let class = scopes
                .as_slice()
                .iter()
                .rev()
                .map(|scope| *classes.entry(*scope).or_insert_with(|| scope_class(*scope)))
                .find(|name| !name.is_empty())
                .unwrap_or("");
            let value = text.trim();
            let class = match (lang, class, value) {
                (_, "comment" | "string", _) => class,
                ("toml", _, "=") => "punctuation",
                ("toml", "tag", _) => "key property",
                ("bash" | "sh", "function call", "cd" | "echo" | "export" | "read") => {
                    "builtin class-name"
                }
                ("c" | "cpp", _, "#include" | "#define") if text == value => {
                    block.push("#", "macro property");
                    block.push(
                        &text[1..],
                        if value == "#include" {
                            "keyword module"
                        } else {
                            "keyword"
                        },
                    );
                    continue;
                }
                ("c" | "cpp", "class-name", _) if line.trim_start().starts_with("#define ") => {
                    "macro property"
                }
                ("cpp", _, "nullptr") => "keyword",
                ("cpp", _, "->") => "operator arrow",
                ("cpp", "property", _) => "",
                ("rust" | "rs", _, "=>") => "operator arrow",
                (
                    "rust" | "rs",
                    "" | "class-name" | "keyword",
                    "Result" | "Option" | "Vec" | "String" | "Box" | "Rc" | "Arc" | "RefCell",
                ) => "class-name rust-generic",
                ("rust" | "rs", _, name) if name.starts_with('\'') => "symbol",
                ("rust" | "rs", "", word)
                    if !word.is_empty()
                        && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') =>
                {
                    if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                        "class-name"
                    } else if tail.starts_with("::") {
                        "namespace"
                    } else if tail.starts_with('(') {
                        "function call"
                    } else {
                        theme(class, value)
                    }
                }
                ("text" | "plaintext", _, _) => "",
                _ => theme(class, value),
            };
            block.push(text, class);
        }
        block.finish_line(line.ends_with('\n'));
    }
    block.write(&mut out);
    out.push_str("</code></div>");
    if count > 15 {
        out.push_str(r#"<div class="code-fold-hint" lang="en">Code collapsed</div>"#);
    }
    out.push_str("</pre>");
    Ok(out)
}

// Resolve each distinct grammar scope only once per fence.
fn scope_class(scope: Scope) -> &'static str {
    let name = scope.build_string();
    let starts = |prefix: &str| {
        name == prefix
            || name
                .strip_prefix(prefix)
                .is_some_and(|s| s.starts_with('.'))
    };
    if starts("comment") || starts("punctuation.definition.comment") {
        "comment"
    } else if starts("string")
        || starts("punctuation.definition.string")
        || starts("constant.character.escape")
    {
        "string"
    } else if starts("support.macro.rust") || starts("entity.name.macro.rust") {
        "macro property"
    } else if starts("variable.annotation.rust") || starts("meta.annotation.rust") {
        "attribute attr-name"
    } else if starts("constant.numeric") {
        "number"
    } else if starts("constant.language.boolean") {
        "boolean"
    } else if starts("keyword.operator") {
        "operator"
    } else if starts("keyword") || starts("storage") {
        "keyword"
    } else if starts("entity.name.function")
        || starts("support.function")
        || starts("variable.function")
    {
        "function call"
    } else if starts("entity.name.tag") {
        "tag"
    } else if starts("entity.other.attribute-name") || starts("meta.attribute") {
        "attr-name"
    } else if starts("entity.name.namespace") {
        "namespace"
    } else if starts("entity.name") || starts("support.type") || starts("support.class") {
        "class-name"
    } else if starts("punctuation") {
        "punctuation"
    } else if starts("variable.other.readwrite") || starts("meta.mapping.key") {
        "property"
    } else {
        ""
    }
}

fn theme(class: &'static str, value: &str) -> &'static str {
    if matches!(class, "string" | "comment") || value.trim().is_empty() {
        return class;
    }
    match value {
        "public" | "private" | "protected" | "internal" => "keyword access",
        "static" | "const" | "final" | "virtual" | "override" | "inline" | "extern" => {
            "keyword modifier"
        }
        "async" | "await" | "yield" => "keyword async",
        "var" | "let" | "function" | "class" | "struct" | "fn" | "enum" | "type" | "impl"
        | "use" | "pub" | "mod" | "crate" | "namespace" | "template" | "typename" => {
            "keyword declaration"
        }
        "import" | "export" | "include" | "using" | "as" => "keyword module",
        "if" | "else" | "switch" | "case" | "default" | "break" | "continue" | "for" | "while"
        | "do" | "loop" | "match" | "return" => "keyword control",
        "try" | "catch" | "finally" | "throw" | "throws" => "keyword exception",
        "in" | "this" | "self" | "Self" | "where" | "dyn" => "keyword type-check",
        "mut" | "ref" | "move" | "unsafe" | "trait" => "keyword rust-specific",
        "auto" | "constexpr" | "decltype" | "noexcept" => "keyword cpp-specific",
        "true" | "false" => "boolean",
        "->" | "::" => "punctuation",
        "+" | "-" | "*" | "/" | "%" => "operator arithmetic",
        "<" | ">" | "<=" | ">=" | "==" | "!=" => "operator comparison",
        "&&" | "||" | "!" => "operator logical",
        "&" | "|" | "^" | "~" | "<<" | ">>" => "operator bitwise",
        "=" | "+=" | "-=" | "*=" | "/=" => "operator assignment",
        _ => class,
    }
}

#[derive(Default)]
struct Block<'a> {
    tokens: Vec<Token<'a>>,
    pairs: usize,
    // Independent stacks preserve mixed or unfinished examples.
    open: [Vec<usize>; 3],
}

enum Token<'a> {
    Text(&'a str, &'static str),
    Bracket {
        ch: char,
        level: usize,
        pair: Option<usize>,
    },
    EndLine(bool),
}

impl<'a> Block<'a> {
    fn push(&mut self, text: &'a str, class: &'static str) {
        if matches!(class, "string" | "comment") {
            self.tokens.push(Token::Text(text, class));
            return;
        }
        let mut start = 0;
        const BRACKETS: &str = "([{}])";
        for (offset, ch) in text.match_indices(['(', '[', '{', '}', ']', ')']) {
            if offset > start {
                self.tokens.push(Token::Text(&text[start..offset], class));
            }
            let index = BRACKETS.find(ch).unwrap();
            let (level, pair) = if index < 3 {
                let level = self.open.iter().map(Vec::len).sum::<usize>() % 6 + 1;
                self.open[index].push(self.tokens.len());
                (level, None)
            } else if let Some(opening) = self.open[5 - index].pop() {
                let Token::Bracket { level, pair, .. } = &mut self.tokens[opening] else {
                    unreachable!()
                };
                // Keep the two emitted attributes independent of token offsets.
                *pair = Some(self.pairs);
                self.pairs += 1;
                (*level, *pair)
            } else {
                (0, None)
            };
            self.tokens.push(Token::Bracket {
                ch: ch.as_bytes()[0] as char,
                level,
                pair,
            });
            start = offset + 1;
        }
        if start < text.len() {
            self.tokens.push(Token::Text(&text[start..], class));
        }
    }

    fn finish_line(&mut self, lf: bool) {
        self.tokens.push(Token::EndLine(lf));
    }

    fn write(self, out: &mut String) {
        let mut start = true;
        let mut tokens = self.tokens.into_iter().peekable();
        while let Some(token) = tokens.next() {
            if start {
                out.push_str(r#"<span class="line">"#);
                start = false;
            }
            match token {
                Token::Text(text, class) => {
                    if class.is_empty() || text.trim().is_empty() {
                        escape_html_body_text(&mut *out, text).unwrap();
                        continue;
                    }
                    // A grammar may split a single comment or string several
                    // times. Emit one span per run, stopping at brackets and LF.
                    write!(out, r#"<span class="token {class}">"#).unwrap();
                    escape_html_body_text(&mut *out, text).unwrap();
                    while let Some(Token::Text(next, _)) =
                        tokens.next_if(|t| matches!(t, Token::Text(_, name) if *name == class))
                    {
                        escape_html_body_text(&mut *out, next).unwrap();
                    }
                    out.push_str("</span>");
                }
                Token::Bracket {
                    ch,
                    level,
                    pair: Some(id),
                } => {
                    write!(out, r#"<span class="rainbow-bracket level-{level}" data-bracket-pair="{id}">{ch}</span>"#).unwrap();
                }
                Token::Bracket { ch, pair: None, .. } => {
                    write!(
                        out,
                        r#"<span class="rainbow-bracket rainbow-bracket-unmatched">{ch}</span>"#
                    )
                    .unwrap();
                }
                Token::EndLine(lf) => {
                    if lf {
                        out.push('\n');
                    }
                    out.push_str("</span>");
                    start = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_theme_preserves_macros_and_types_outside_literals() -> Result<()> {
        let code = r#"let values: Vec<String> = vec![];
println!("Vec and vec!");
// String and println!
"#;
        let html = render(code, "rust")?;
        assert_eq!(html.matches("token macro property").count(), 2, "{html}");
        assert_eq!(
            html.matches("token class-name rust-generic").count(),
            2,
            "{html}"
        );
        Ok(())
    }

    #[test]
    fn intrinsic_size_counts_only_rendered_rows() -> Result<()> {
        let short = render(&"x\n".repeat(5), "text")?;
        assert!(!short.contains("long-code"));
        for last in ["x\n", "x", "\n"] {
            let html = render(&("x\n".repeat(5) + last), "text")?;
            assert!(html.contains(r#"long-code" style="--code-rows:6""#));
            assert_eq!(html.matches(r#"class="line""#).count(), 6);
        }
        Ok(())
    }

    #[test]
    fn line_numbers_start_visible_and_bracket_pairs_stay_local() -> Result<()> {
        let html = render("(\n[]\n)}", "text")?;
        assert!(html.contains(r#"aria-label="Text line numbers" aria-pressed="true""#));
        assert_eq!(html.matches(r#"data-bracket-pair="0""#).count(), 2);
        assert_eq!(html.matches(r#"data-bracket-pair="1""#).count(), 2);
        assert_eq!(html.matches("data-bracket-pair=").count(), 4);
        assert_eq!(html.matches("rainbow-bracket-unmatched").count(), 1);
        assert!(!html.contains("bracket-match-highlight"));
        Ok(())
    }

    #[test]
    fn merge_same_style_without_crossing_lines_or_brackets() {
        let mut block = Block::default();
        block.push("//", "comment");
        block.push(" <tag>", "comment");
        block.finish_line(true);
        block.push("// next", "comment");
        block.push("()", "punctuation");
        block.finish_line(false);
        let mut html = String::new();
        block.write(&mut html);
        assert_eq!(html.matches("token comment").count(), 2);
        assert!(html.contains("// &lt;tag&gt;</span>\n</span>"));
        assert_eq!(html.matches("data-bracket-pair=").count(), 2);
    }
}
