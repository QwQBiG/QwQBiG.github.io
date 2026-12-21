//! Keep all reading directories in sync with the articles and poetry build.
mod archives;
mod series;
mod tags;
use crate::{
    articles::{Post, render},
    content::Poem,
};
use anyhow::Result;
use std::collections::BTreeSet;

fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

pub fn publish(catalog: &[Post], poems: &[Poem], pkg: &str) -> Result<BTreeSet<String>> {
    let css = format!("{pkg}/reading.css");
    render("/series/", series::page(catalog, pkg, &css))?;
    render("/archives/", archives::page(catalog, pkg, &css))?;
    tags::publish(catalog, poems, pkg, &css)
}
