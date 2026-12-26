//! Native diagnostics contain only fixed stage names, counts and sizes.
use bsize::BSize;
use fastrace::{
    collector::{Config, Reporter, SpanRecord},
    prelude::*,
};
use std::{collections::BTreeMap, time::Duration};

struct Summary;

impl Reporter for Summary {
    fn report(&mut self, spans: Vec<SpanRecord>) {
        let mut totals = BTreeMap::new();
        for span in spans {
            let (count, duration) = totals.entry(span.name).or_insert((0, Duration::ZERO));
            *count += 1;
            *duration += Duration::from_nanos(span.duration_ns);
        }
        for (name, (count, duration)) in totals {
            eprintln!("  {name:<18} {count:>5} calls   {duration:>10.2?}");
        }
    }
}

pub fn measure<T>(work: impl FnOnce() -> T) -> T {
    eprintln!("  Inclusive span totals (nested and parallel calls overlap)");
    fastrace::set_reporter(Summary, Config::default());
    let result = {
        let root = Span::root("site", SpanContext::random());
        let _guard = root.set_local_parent();
        work()
    };
    fastrace::flush();
    result
}

pub fn size(name: &str, bytes: usize) {
    let size = BSize::b(bytes);
    eprintln!(
        "  {name:<18} {size} ({:.1} KiB)",
        size.bytes() as f64 / BSize::kib(1).bytes() as f64
    );
}

/// Compare complete gzip streams so the estimate includes surrounding markup
/// and dictionary effects. Do not charge this pass to the renderer.
pub fn report_sizes(root: &std::path::Path) -> anyhow::Result<()> {
    use std::fs;
    let home = fs::read(root.join("index.html"))?;
    size("home HTML", home.len());
    size("home gzip", gzip_size(&home)?);
    let mut pages = 0;
    let mut bundled = 0;
    let mut full = 0;
    let mut plain = 0;
    let mut fragments = 0;
    for entry in walkdir::WalkDir::new(root.join("cs")) {
        let entry = entry?;
        if entry.file_name() != "reader.json" {
            continue;
        }
        pages += 1;
        fragments += gzip_size(&fs::read(entry.path())?)?;
        let html = fs::read_to_string(entry.path().with_file_name("index.html"))?;
        if let Some(without) = without_successor(&html)? {
            bundled += 1;
            full += gzip_size(html.as_bytes())?;
            plain += gzip_size(without.as_bytes())?;
        }
    }
    eprintln!("  {bundled} of {pages} article documents include a successor");
    size("fragments gzip", fragments);
    size("bundled HTML gzip", full);
    size("same HTML without", plain);
    eprintln!(
        "  successor delta: {:+} gzip bytes (estimate)",
        full as i64 - plain as i64
    );
    Ok(())
}

fn gzip_size(bytes: &[u8]) -> std::io::Result<usize> {
    let mut gzip = flate2::read::GzEncoder::new(bytes, flate2::Compression::default());
    Ok(std::io::copy(&mut gzip, &mut std::io::sink())? as usize)
}

fn without_successor(html: &str) -> anyhow::Result<Option<String>> {
    use anyhow::Context;
    // The generator escapes all '<' in this inert JSON element.
    let Some((before, tail)) =
        html.split_once(r#"<script id="reader-next" type="application/json""#)
    else {
        return Ok(None);
    };
    let (_, after) = tail
        .split_once("</script>")
        .context("Unclosed reader-next")?;
    Ok(Some([before, after].concat()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_only_the_successor_and_keep_the_reader_module() {
        let html = r#"<main>next</main><script id="reader-next" type="application/json" data-path="/b/">"\u003c/script>"</script><script id="reader-module">start()</script>"#;
        let rest = without_successor(html).unwrap().unwrap();
        assert_eq!(
            rest,
            r#"<main>next</main><script id="reader-module">start()</script>"#
        );
        assert!(without_successor(&rest).unwrap().is_none());
        assert!(without_successor(r#"<script id="reader-next" type="application/json">"#).is_err());
    }
}
