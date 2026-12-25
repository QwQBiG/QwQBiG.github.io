//! All page writes validate their destination before creating the document.
use anyhow::{Context, Result, ensure};
use dioxus::prelude::Element;
use percent_encoding::percent_decode_str;
use std::{
    fs,
    path::{Path, PathBuf},
};

// Paths are URL-encoded. Decode only after checking the directory boundary.
fn directory(root: &Path, suffix: &str) -> Result<PathBuf> {
    ensure!(!root.is_symlink(), "unexpected symlink {}", root.display());
    let mut dir = root.to_path_buf();
    if suffix.is_empty() {
        return Ok(dir);
    }
    for part in suffix
        .strip_suffix('/')
        .context("expected directory URL")?
        .split('/')
    {
        let component = percent_decode_str(part).decode_utf8()?;
        ensure!(
            !component.is_empty()
                && component
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')),
            "invalid slug in {suffix}"
        );
        dir.push(component.as_ref());
        ensure!(!dir.is_symlink(), "unexpected symlink in {suffix}");
    }
    Ok(dir)
}

// A tag occupies exactly one directory. Spaces, periods and plus signs
// occur in public labels such as "GitHub Pages", "Apache-2.0" and "C++".
fn tag_directory(key: &str) -> Result<PathBuf> {
    let mut root = PathBuf::from("dist/tags");
    ensure!(!root.is_symlink(), "unexpected tag root symlink");
    if !key.is_empty() {
        let label = percent_decode_str(key.strip_suffix('/').context("expected directory URL")?)
            .decode_utf8()?;
        ensure!(
            !label.is_empty()
                && !matches!(label.as_ref(), "." | "..")
                && !label.contains(['/', '\\'])
                && !label.chars().any(char::is_control),
            "invalid tag slug {key}"
        );
        root.push(label.as_ref());
        ensure!(!root.is_symlink(), "unexpected tag symlink");
    }
    Ok(root)
}

fn destination(path: &str) -> Result<PathBuf> {
    let dir = match path {
        "/series/" | "/archives/" | "/search/" | "/friends/" | "/about/" => {
            directory(Path::new("dist"), &path[1..])?
        }
        _ if let Some(key) = path.strip_prefix("/tags/") => tag_directory(key)?,
        _ if let Some(key) = path.strip_prefix("/projects/") => {
            // Deeper paths belong to separately deployed applications.
            ensure!(
                key.is_empty() || crate::projects::valid_slug(key.strip_suffix('/').unwrap_or("")),
                "invalid project path {path}"
            );
            directory(Path::new("dist/projects"), key)?
        }
        _ if let Some(key) = path.strip_prefix("/cs/") => directory(Path::new("dist/cs"), key)?,
        _ => directory(
            Path::new("dist/poetry"),
            path.strip_prefix("/poetry/")
                .context("unexpected reading path")?,
        )?,
    };
    let file = dir.join("index.html");
    ensure!(!file.is_symlink(), "unexpected symlink in {path}");
    Ok(file)
}

pub(crate) fn article_payload(path: &str) -> Result<PathBuf> {
    ensure!(path.starts_with("/cs/posts/"), "expected an article path");
    let file = destination(path)?.with_file_name("reader.json");
    ensure!(
        !file.is_symlink(),
        "unexpected reader payload symlink in {path}"
    );
    Ok(file)
}

pub(crate) fn render(path: &str, page: Element) -> Result<()> {
    let file = destination(path)?;
    let fonts = if path == "/friends/" {
        ""
    } else {
        r#" class="reading-fonts""#
    };
    write(file, &format!("{fonts}{LIGHT}"), page)
}

/// Only fixed standalone routes may select a different document shell.
pub(crate) fn standalone(path: &str, page: Element) -> Result<()> {
    let attrs = match path {
        "/" => r#" data-theme="light" data-home style="color-scheme:only light""#,
        "/gallery/" => {
            r#" data-theme="light" data-gallery-pending style="color-scheme:only light""#
        }
        "/timer/" | "/calendar/" | crate::pages::diagnostics::PATH => LIGHT,
        "/garden/" => "",
        _ => anyhow::bail!("unknown standalone route {path}"),
    };
    let file = directory(Path::new("dist"), &path[1..])?.join("index.html");
    ensure!(!file.is_symlink(), "unexpected symlink in {path}");
    write(file, attrs, page)
}

const LIGHT: &str = r#" data-theme="light" style="color-scheme:only light""#;

/// GitHub Pages serves static files. Only bridge existing browser bookmarks,
/// leaving assets, API requests and the Vue application on the sales host.
pub(super) fn sales_bookmarks(pkg: &str) -> Result<()> {
    use dioxus::prelude::*;

    const BASE: &str = "projects/java/car-sales-management-system/";
    for route in [
        "",
        "login",
        "dashboard",
        "sales",
        "brands",
        "import",
        "users",
    ] {
        let target = format!("https://cars.iqwqi.win/{BASE}{route}");
        let dir = if route.is_empty() {
            BASE.into()
        } else {
            format!("{BASE}{route}/")
        };
        let file = directory(Path::new("dist"), &dir)?.join("index.html");
        ensure!(
            !file.is_symlink() && !file.exists(),
            "unexpected sales page at {dir}"
        );
        let page = rsx! {
            head {
                meta { charset: "utf-8" }
                meta { name: "viewport", content: "width=device-width, initial-scale=1" }
                meta { name: "robots", content: "noindex" }
                link { rel: "canonical", href: "{target}" }
                title { "Car sales dashboard" }
                noscript { meta { "http-equiv": "refresh", content: "0;url={target}" } }
                script { "type": "module", src: "{pkg}/reading.js" }
            }
            body { "data-sales-target": "{target}",
                a { href: "{target}", "Open the car sales dashboard" }
            }
        };
        write(file, "", page)?;
    }
    Ok(())
}

fn write(file: PathBuf, attrs: &str, page: Element) -> Result<()> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("render");
    fs::create_dir_all(file.parent().unwrap())?;
    let html = dioxus_ssr::render_element(page);
    fs::write(
        file,
        format!("<!DOCTYPE html>\n<html lang=\"en\"{attrs}>{html}</html>\n"),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_output_rejects_unknown_paths_before_writing() {
        for path in ["/cs/", "/unlisted/", "/../", "", "/calendar/extra/"] {
            assert!(standalone(path, dioxus::prelude::VNode::empty()).is_err());
        }
    }
    #[test]
    fn urls_stay_in_the_reading_tree() {
        for bad in [
            "/timer/",
            "/tags/../",
            "/tags/./",
            "/tags/%2E%2E/",
            "/tags/%2fabc/",
            "/tags/a/b/",
            "/tags//",
            "/tags/%5c/",
            "/series/other/",
            "/projects/../",
            "/projects/java/car-sales-management-system/",
            "/projects/%2f/",
            "/poetry/posts/%2e%2e/",
            "/poetry/genres/a%2Fb/",
            "/poetry//",
            "/cs/../",
            "/cs/posts/%2Ftmp/",
            "/cs/posts/%2E%2E/",
        ] {
            assert!(destination(bad).is_err());
        }
        assert_eq!(
            destination("/projects/car-sales/").unwrap(),
            Path::new("dist/projects/car-sales/index.html")
        );
        assert_eq!(
            destination("/tags/c%2B%2B/").unwrap(),
            Path::new("dist/tags/c++/index.html")
        );
        assert_eq!(
            destination("/tags/github%20pages/").unwrap(),
            Path::new("dist/tags/github pages/index.html")
        );
        assert_eq!(
            destination("/cs/posts/%E6%B5%8B/").unwrap(),
            Path::new("dist/cs/posts/测/index.html")
        );
    }
}
