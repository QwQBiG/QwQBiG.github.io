//! Keep a generated binding and its exact binary together, even across refreshes.
use anyhow::{Context, Result, ensure};
use bases::Base64;
use hashcrew::xxhash::Xxh3_128;
use std::{fs, path::Path};

// wasm-bindgen's web target exports its initializer for a bundler. Make it
// the module entry instead. Fail the build if the pinned CLI changes format.
fn automatic(glue: &str) -> Result<String> {
    let (body, exports) = glue
        .trim_end()
        .rsplit_once('\n')
        .context("Missing module exports")?;
    let init = exports
        .strip_prefix("export { initSync, ")
        .and_then(|s| s.strip_suffix(" as default };"))
        .filter(|s| *s == "__wbg_init")
        .context("Unexpected wasm-bindgen web entry")?;
    Ok(format!("{body}\nawait {init}();\n"))
}

pub fn startup(input: &Path, entry: &str) -> Result<String> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("inline module");
    let glue = automatic(&fs::read_to_string(input.join(format!("{entry}.js")))?)?;
    let wasm = fs::read(input.join(format!("{entry}_bg.wasm")))?;
    let filename = format!("'{entry}_bg.wasm'");
    ensure!(
        glue.matches(&filename).count() == 1 && !glue.to_lowercase().contains("</script"),
        "Unexpected inline module"
    );
    let (prefix, suffix) = glue
        .split_once(&filename)
        .context("Missing inline WASM URL")?;
    let mut script = String::with_capacity(glue.len() + wasm.len().div_ceil(3) * 4 + 32);
    script.push_str(prefix);
    script.push_str("'data:application/wasm;base64,");
    Base64::encode_append(&wasm, &mut script);
    script.push('\'');
    script.push_str(suffix);
    #[cfg(feature = "diagnostics")]
    crate::diagnostics::size(&format!("{entry} inline"), script.len());
    Ok(script)
}

fn version(files: &[(&str, &[u8])]) -> String {
    let mut hash = Xxh3_128::new();
    for (name, body) in files {
        for bytes in [name.as_bytes(), *body] {
            hash.update(&(bytes.len() as u64).to_le_bytes());
            hash.update(bytes);
        }
    }
    format!("{:032x}", hash.digest())
}

/// All pages sharing a live reader must agree on the optional entry points.
/// The compatibility key is metadata only, never part of an asset URL.
pub struct ReaderAssets {
    pub reading: String,
    pub comments: String,
    pub search: String,
    pub revision: String,
}

impl ReaderAssets {
    pub fn new(reading: String, comments: String, search: String) -> Self {
        let revision = version(&[
            ("reading", reading.as_bytes()),
            ("comments", comments.as_bytes()),
            ("search", search.as_bytes()),
        ]);
        Self {
            reading,
            comments,
            search,
            revision,
        }
    }

    #[cfg(test)]
    pub fn fixture() -> Self {
        Self::new(
            "/pkg/test".into(),
            "/pkg/discussion".into(),
            "/pkg/lookup".into(),
        )
    }
}

pub fn publish(input: &Path, output: &Path, previous: Option<&Path>, name: &str) -> Result<String> {
    #[cfg(feature = "diagnostics")]
    let _span = fastrace::local::LocalSpan::enter_with_local_parent("assets");
    let js = format!("{name}.js");
    let wasm = format!("{name}_bg.wasm");
    let glue = automatic(&fs::read_to_string(input.join(&js))?)?;
    let binary = fs::read(input.join(&wasm))?;
    let mut pair = vec![
        (js.as_str(), glue.as_bytes()),
        (wasm.as_str(), binary.as_slice()),
    ];
    let mut sheets = Vec::new();

    if name == "garden" {
        sheets.push((
            "garden.css",
            crate::styles::compact("garden.css", crate::garden::CSS)?,
        ));
    } else if name == "profile" {
        sheets.push((
            "about.css",
            crate::styles::compact("about.css", crate::profile::ABOUT_CSS)?,
        ));
        sheets.push((
            "friends.css",
            crate::styles::compact("friends.css", crate::profile::FRIENDS_CSS)?,
        ));
    } else if name == "gallery" {
        sheets.push((
            "gallery.css",
            crate::styles::compact("gallery.css", crate::gallery::CSS)?,
        ));
    } else if name == "reading" {
        let css = [
            crate::reader::CSS,
            include_str!("../../static/styles/pages/reading/listing.css"),
            include_str!("../../static/styles/pages/reading/series.css"),
            include_str!("../../static/styles/pages/reading/projects.css"),
            include_str!("../../static/styles/pages/reading/project-sales.css"),
            include_str!("../../static/styles/pages/reading/archives.css"),
            include_str!("../../static/styles/pages/reading/tags.css"),
            include_str!("../../static/styles/pages/reading/search.css"),
            include_str!("../../static/styles/pages/reading/poetry-list.css"),
            include_str!("../../static/styles/pages/reading/poetry.css"),
            include_str!("../../static/styles/pages/reading/diagram.css"),
        ]
        .join("\n");
        sheets.push(("reading.css", crate::styles::compact("reading.css", &css)?));
    } else if name == "comments" {
        let style = concat!(
            include_str!("../../static/styles/components/comments/discussion.css"),
            "\n",
            include_str!("../../static/styles/components/comments/composer.css")
        );
        sheets.push((
            "comments.css",
            crate::styles::compact("comments.css", style)?,
        ));
    }
    pair.extend(sheets.iter().map(|(name, css)| (*name, css.as_bytes())));
    #[cfg(feature = "diagnostics")]
    crate::diagnostics::size(name, pair.iter().map(|(_, bytes)| bytes.len()).sum());
    let id = version(&pair);
    let dir = output.join(&id);
    fs::create_dir_all(&dir)?;
    for (file, bytes) in &pair {
        fs::write(dir.join(file), bytes)?;
    }

    // The staging directory starts empty. Carry over one complete, known
    // revision for older tabs, never arbitrary files left in the old build.
    let manifest = format!("{name}.versions");
    let mut versions = id.clone();
    let files = pair.iter().map(|&(file, _)| file).collect::<Vec<_>>();
    if let Some(key) = retain_previous(previous, output, name, &id, &files)? {
        versions.push('\n');
        versions.push_str(&key);
    }
    fs::write(output.join(manifest), versions)?;
    Ok(format!("/pkg/{id}"))
}

fn retain_previous(
    previous: Option<&Path>,
    output: &Path,
    name: &str,
    current: &str,
    files: &[&str],
) -> Result<Option<String>> {
    let Some(previous) = previous else {
        return Ok(None);
    };
    let old = fs::read_to_string(previous.join(format!("{name}.versions"))).unwrap_or_default();
    for key in old.lines().filter(|key| {
        *key != current && key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit())
    }) {
        let from = previous.join(key);
        if !files.iter().all(|file| from.join(file).is_file()) {
            continue;
        }
        let to = output.join(key);
        fs::create_dir_all(&to)?;
        for file in files {
            fs::copy(from.join(file), to.join(file))?;
        }
        return Ok(Some(key.to_owned()));
    }
    Ok(None)
}

/// Keep working links for cached HTML for one publication after an entry
/// moves inline. No new manifest is emitted, so it expires by itself.
pub fn retire(previous: Option<&Path>, output: &Path, name: &str, css: Option<&str>) -> Result<()> {
    let js = format!("{name}.js");
    let wasm = format!("{name}_bg.wasm");
    let mut files = vec![js.as_str(), wasm.as_str()];
    files.extend(css);
    retain_previous(previous, output, name, "", &files)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_covers_both_files_and_their_boundaries() {
        let key = |a: &[u8], b: &[u8]| version(&[("home.js", a), ("home_bg.wasm", b)]);
        assert_eq!(key(b"a", b"bc"), key(b"a", b"bc"));
        assert_ne!(key(b"a", b"bc"), key(b"z", b"bc"));
        assert_ne!(key(b"a", b"bc"), key(b"a", b"b"));
        assert_ne!(key(b"a", b"bc"), key(b"ab", b"c"));
    }

    #[test]
    fn optional_modules_change_only_their_own_urls() -> Result<()> {
        let root = std::env::current_exe()?.with_extension("reader-test");
        let output = root.join("pkg");
        fs::create_dir_all(&root)?;
        for entry in ["reading", "comments", "search"] {
            fs::write(
                root.join(format!("{entry}.js")),
                "binding\nexport { initSync, __wbg_init as default };",
            )?;
            fs::write(root.join(format!("{entry}_bg.wasm")), [0])?;
        }
        let build = || -> Result<ReaderAssets> {
            let module = |name| publish(&root, &output, None, name);
            Ok(ReaderAssets::new(
                module("reading")?,
                module("comments")?,
                module("search")?,
            ))
        };
        let first = build()?;
        fs::write(root.join("comments_bg.wasm"), [1])?;
        let second = build()?;
        assert_ne!(first.revision, second.revision);
        assert_ne!(first.comments, second.comments);
        assert_eq!(first.search, second.search);
        assert_eq!(first.reading, second.reading);
        fs::write(root.join("reading_bg.wasm"), [2])?;
        let third = build()?;
        assert_ne!(second.revision, third.revision);
        assert_ne!(second.reading, third.reading);
        assert_eq!(second.search, third.search);
        assert_eq!(second.comments, third.comments);
        let dir = |key: &str| root.join(key.trim_start_matches('/'));
        assert!(!dir(&third.reading).join("comments.js").exists());
        assert!(
            fs::read_to_string(dir(&third.comments).join("comments.css"))?.contains(".wl-card")
        );
        assert!(!fs::read_to_string(dir(&third.reading).join("reading.css"))?.contains(".wl-card"));
        assert!(
            fs::read_to_string(dir(&third.search).join("search.js"))?
                .ends_with("await __wbg_init();\n")
        );

        // A missing manifest must not borrow another module's revision.
        let next = root.join("next");
        for file in ["comments.js", "comments.css", "comments_bg.wasm"] {
            fs::write(dir(&third.reading).join(file), "unrelated")?;
        }
        fs::remove_file(output.join("comments.versions"))?;
        publish(&root, &next, Some(&output), "comments")?;
        let versions = fs::read_to_string(next.join("comments.versions"))?;
        assert_eq!(versions, third.comments.trim_start_matches("/pkg/"));
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn rebuild_keeps_exactly_one_previous_pair_and_leaves_unrelated_files() -> Result<()> {
        // Stay inside the checked build's disposable Cargo output directory.
        let root = std::env::current_exe()?.with_extension("asset-test");
        fs::create_dir_all(&root)?;
        let binding = root.join("home.js");
        let wasm = root.join("home_bg.wasm");
        fs::write(
            &binding,
            "binding\nexport { initSync, __wbg_init as default };",
        )?;
        fs::write(&wasm, [0])?;
        let initial = root.join("initial");
        let first = publish(&root, &initial, None, "home")?;
        let old = initial.join(first.strip_prefix("/pkg/").unwrap());
        fs::write(old.join("index.html"), b"unrelated")?;
        fs::write(
            &binding,
            "new binding\nexport { initSync, __wbg_init as default };",
        )?;
        let next = root.join("next");
        let second = publish(&root, &next, Some(&initial), "home")?;
        assert_ne!(first, second);
        let same = root.join("same");
        assert_eq!(publish(&root, &same, Some(&next), "home")?, second);
        let kept = same.join(first.strip_prefix("/pkg/").unwrap());
        assert!(kept.join("home.js").is_file());
        assert!(!kept.join("index.html").exists());
        assert_eq!(fs::read(old.join("index.html"))?, b"unrelated");
        fs::write(&wasm, [1])?;
        let last = root.join("last");
        let third = publish(&root, &last, Some(&same), "home")?;
        assert_ne!(second, third);
        assert!(!last.join(first.strip_prefix("/pkg/").unwrap()).exists());
        let inline = root.join("inline");
        retire(Some(&last), &inline, "home", None)?;
        assert!(
            inline
                .join(third.strip_prefix("/pkg/").unwrap())
                .join("home.js")
                .is_file()
        );
        assert!(!inline.join("home.versions").exists());
        assert!(!inline.join(second.strip_prefix("/pkg/").unwrap()).exists());
        for url in [second, third] {
            let dir = last.join(url.strip_prefix("/pkg/").unwrap());
            assert!(dir.join("home.js").is_file() && dir.join("home_bg.wasm").is_file());
        }
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn unexpected_bindgen_output_stops_the_build() {
        assert!(automatic("other exports").is_err());
        assert!(automatic("\nexport { initSync, __wbg_init as default };\n").is_ok());
    }
}
