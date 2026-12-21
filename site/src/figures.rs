//! Reviewed artwork is an exact-source override. New or edited diagrams
//! take the native renderer path and get URLs based on their final bytes.
mod svg;

use anyhow::{Context, Result, bail, ensure};
use hashcrew::xxhash::xxh3_128;
use mmdflux::{OutputFormat, builtins::default_registry, render_diagram};
use std::fs;

pub fn render(source: &str) -> Result<String> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("diagram");
    let source = source.trim();
    if let Some((src, width, height, alt)) = reviewed(source) {
        let file = format!("dist{src}");
        ensure!(
            fs::metadata(&file)
                .with_context(|| format!("missing reviewed diagram {src}"))?
                .len()
                > 0,
            "empty reviewed diagram {src}"
        );
        return Ok(crate::diagram::view(src, width, height, alt));
    }

    let (image, width, height, alt) = generate(source)?;
    let key = xxh3_128(image.as_bytes());
    let src = format!("/diagrams/mermaid-{key:032x}.svg");
    // Separate articles may produce the same content-addressed SVG.
    static WRITER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _writer = WRITER
        .lock()
        .map_err(|_| anyhow::anyhow!("diagram writer failed"))?;
    fs::create_dir_all("dist/diagrams")?;
    fs::write(format!("dist{src}"), image)?;
    Ok(crate::diagram::view(&src, width, height, alt))
}

fn generate(source: &str) -> Result<(String, u32, u32, &'static str)> {
    let registry = default_registry();
    let kind = registry.detect(source).context(
        "expected Mermaid flowchart, graph, sequenceDiagram, classDiagram or stateDiagram",
    )?;
    let alt = match kind {
        "flowchart" => "Flowchart",
        "sequence" => "Sequence diagram",
        "class" => "Class diagram",
        "state" => "State diagram",
        _ => bail!("unsupported Mermaid diagram type: {kind}"),
    };

    // mmdflux reports warnings per line, but statement separators can
    // hide a click or turn an unterminated subgraph into an ordinary node.
    let mut depth = 0;
    for statement in source
        .lines()
        .filter(|line| !line.trim_start().starts_with("%%"))
        .flat_map(|line| line.split(';'))
    {
        let mut words = statement.split_whitespace();
        let Some(word) = words.next() else {
            continue;
        };
        match word.to_ascii_lowercase().as_str() {
            "click" => bail!("Mermaid click actions are not supported in static images"),
            "subgraph" if kind == "flowchart" => depth += 1,
            "end" if kind == "flowchart" && words.next().is_none() => {
                ensure!(depth > 0, "unexpected Mermaid subgraph end");
                depth -= 1;
            }
            _ => {}
        }
    }
    ensure!(depth == 0, "missing Mermaid subgraph end");
    let parser = registry.create(kind).context("missing Mermaid parser")?;
    if let Some(warning) = parser.validation_warnings(source).first() {
        bail!(
            "Mermaid line {}: {}",
            warning.line.unwrap_or(1),
            warning.message
        );
    }
    let image = render_diagram(source, OutputFormat::Svg, &Default::default())?;
    let (width, height) = svg::validate(&image)?;
    Ok((image, width, height, alt))
}

fn reviewed(source: &str) -> Option<(&'static str, u32, u32, &'static str)> {
    Some(match xxh3_128(source.as_bytes()) {
        0x953d9c194ec45d4ae5c8840b69cfdda9 => (
            "/diagrams/hm01-1.svg",
            366,
            335,
            "File transfer between two computers",
        ),
        0xa07983b1020f6312487a1ddcfd0dfb9c => (
            "/diagrams/hm01-2.svg",
            436,
            694,
            "Seven OSI layers and the TCP/IP model",
        ),
        0x66b1ee3a5a19316dd79c8380114b5ca5 => (
            "/diagrams/hm01-3.svg",
            510,
            1562,
            "Data encapsulation and transmission",
        ),
        0xaa306c04e2f1cf979d7cf24d6fb2f21a => (
            "/diagrams/hm01-4.svg",
            650,
            718,
            "Fields in an Ethernet frame",
        ),
        0xa02f8e999af7c91b9c098ad1a78f9c20 => (
            "/diagrams/hm01-5.svg",
            881,
            218,
            "ARP address resolution between hosts",
        ),
        0x60df6ba1443e420bdb617831acbdcde5 => {
            ("/diagrams/hm01-6.svg", 1196, 390, "Fields in an ARP packet")
        }
        0x21ab866da6e4fab6df3b122951de7af9 => {
            ("/diagrams/hm01-7.svg", 1884, 178, "ARP request packet")
        }
        0xe6c4a5e593920cb59445b0204f77a6c0 => {
            ("/diagrams/hm01-8.svg", 1932, 178, "ARP reply packet")
        }
        0x44ff65a54a4faeef3da968fbc409a975 => (
            "/diagrams/hm02-1.svg",
            450,
            321,
            "Socket communication between sender and receiver",
        ),
        0x60da6badf5f49275ff917aa880e2a929 => (
            "/diagrams/hm02-2.svg",
            787,
            732,
            "Socket address structures",
        ),
        0x3376949012f7ec8eae5c209b8ec04e16 => (
            "/diagrams/hm02-4.svg",
            402,
            1032,
            "TCP client and server calls",
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_diagrams_render_with_labels_and_natural_dimensions() -> Result<()> {
        for (source, label) in [
            ("flowchart LR\nA[浏览器] --> B[下载]", "浏览器"),
            ("graph TD\nA --> B", "A"),
            ("sequenceDiagram\nAlice->>Bob: 你好", "你好"),
            ("classDiagram\nAnimal <|-- Cat", "Cat"),
            ("stateDiagram-v2\n[*] --> Ready", "Ready"),
        ] {
            let (image, width, height, _) = generate(source)?;
            assert!(image.contains(label));
            assert!(width > 0 && height > 0);
        }
        Ok(())
    }

    #[test]
    fn incomplete_or_ignored_mermaid_statements_are_build_errors() {
        for source in [
            "",
            "graph LR",
            "unknownChart\nA --> B",
            "graph TD\nA -->",
            "flowchart LR\nsubgraph Unclosed\nA --> B",
            "flowchart LR; subgraph Unclosed; A --> B",
            "flowchart LR\nA --> B; click A \"https://example.com/\"",
            "stateDiagram-v2\nclick Idle callback\n[*] --> Idle",
            "sequenceDiagram\nparticipant A\nunsupported directive",
        ] {
            assert!(generate(source).is_err(), "{source}");
        }
    }
}
