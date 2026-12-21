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
