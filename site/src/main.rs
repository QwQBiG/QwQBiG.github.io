mod components;
use components::{cards, diagram, profile};
mod pages;
use pages::{
    about, browse, calendar, calendar_index, friends, gallery, garden, home, listing, poetry,
    reader, search, timer,
};
mod articles;
mod assets;
mod content;
#[cfg(feature = "diagnostics")]
mod diagnostics;
mod figures;
mod markdown;
mod math;
mod projects;
mod publication;
mod styles;

use anyhow::{Context, Result, bail};
use publication::{render, standalone};
use std::{env, path::Path};

fn main() -> Result<()> {
    #[cfg(feature = "diagnostics")]
    {
        if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--report-sizes")) {
            return diagnostics::report_sizes(Path::new("dist"));
        }
        diagnostics::measure(build)
    }
    #[cfg(not(feature = "diagnostics"))]
    {
        build()
    }
}

fn build() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let root = match args.as_slice() {
        [] => Path::new(content::DEFAULT),
        [dir] => Path::new(dir),
        _ => bail!("usage: site [CONTENT_DIR]"),
    };
    let content::Content {
        home: data,
        public,
        hidden,
    } = content::scan(root)?;
    let mut hidden_paths = hidden.paths();
    let posts = articles::catalog(public.articles)?;
    let poems = public.poems;
    let unlisted = articles::catalog(hidden.articles)?;
    let input = std::path::PathBuf::from(env::var_os("SITE_PKG").context("Build with ./build.sh")?);
    let output = Path::new("dist/pkg");
    let startup = assets::startup(&input, "home")?;
    let wall_layout = assets::startup(&input, "wall_layout")?;
    let previous = env::var_os("SITE_PREVIOUS_PKG").map(std::path::PathBuf::from);
    let publish = |name| assets::publish(&input, output, previous.as_deref(), name);
    let gallery_pkg = publish("gallery")?;
    for entry in ["home", "timer"] {
        assets::retire(previous.as_deref(), output, entry, None)?;
    }
    assets::retire(
        previous.as_deref(),
        output,
        "calendar",
        Some("calendar.css"),
    )?;
    let reading_pkg = assets::ReaderAssets::new(
        publish("reading")?,
        publish("comments")?,
        publish("search")?,
    );
    let profile_pkg = publish("profile")?;
    let garden_pkg = publish("garden")?;
    standalone("/garden/", garden::page(&garden_pkg))?;
    render("/about/", about::page(&profile_pkg, &posts, &poems))?;
    render("/friends/", friends::page(&profile_pkg))?;
    let projects = projects::scan(root)?;
    pages::projects::publish(&projects, &reading_pkg)?;
    search::publish(&posts, &poems, &projects, &reading_pkg)?;
    let tag_pages = browse::publish(&posts, &poems, &reading_pkg)?;
    let reader_runtime = reader::Runtime {
        css: &std::fs::read_to_string(format!("dist{}/reading.css", reading_pkg.reading))?,
        module: &assets::startup(&input, "reading")?,
    };
    let first_post =
        articles::publish(&posts, &unlisted, &reading_pkg, &tag_pages, &reader_runtime)?;
    poetry::publish(&poems, &hidden.poems, &reading_pkg)?;
    let index = calendar_index::encode(&posts, &poems)?;
    standalone(
        "/calendar/",
        calendar::page(
            &assets::startup(&input, "calendar")?,
            &styles::compact("calendar.css", calendar::CSS)?,
            &index,
        ),
    )?;
    standalone("/gallery/", gallery::page(&gallery_pkg, &wall_layout))?;
    standalone(
        "/timer/",
        timer::page(
            &assets::startup(&input, "timer")?,
            &styles::compact("timer.css", timer::TIMER_CSS)?,
        ),
    )?;
    let css = styles::compact("home.css", home::HOME_CSS)?;
    let passive = styles::compact(
        "passive.css",
        include_str!("../../static/styles/pages/home/passive.css"),
    )?;
    let destinations = home::Destinations {
        gallery: &gallery_pkg,
        reader: &reading_pkg,
        profile: &profile_pkg,
        first_post: first_post.as_deref(),
    };
    standalone(
        "/",
        home::page(&data, &destinations, &startup, &css, &passive),
    )?;
    let diagnostics_pkg = publish("diagnostics")?;
    let check = pages::diagnostics::PATH;
    standalone(check, pages::diagnostics::page(&diagnostics_pkg)?)?;
    hidden_paths.insert(check.into());
    publication::publish(&posts, &poems, &hidden_paths, &reading_pkg.reading)?;
    println!(
        "{} posts, {} series, {} tags, {} poems",
        data.posts, data.series, data.tags, data.poems
    );
    Ok(())
}
