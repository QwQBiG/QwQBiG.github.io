//! Keep all reading directories in sync with the articles and poetry build.
mod archives;
mod series;
mod tags;
use crate::{articles::Post, content::Poem, publication::render};
use anyhow::Result;
use std::collections::BTreeSet;

pub(super) fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

pub fn publish(
    catalog: &[Post],
    poems: &[Poem],
    pkg: &crate::assets::ReaderAssets,
) -> Result<BTreeSet<String>> {
    render("/series/", series::page(catalog, pkg))?;
    render("/archives/", archives::page(catalog, pkg))?;
    tags::publish(catalog, poems, pkg)
}
