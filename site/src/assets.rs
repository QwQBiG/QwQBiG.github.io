//! Keep a generated binding and its exact binary together, even across refreshes.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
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
    let glue = automatic(&fs::read_to_string(input.join(format!("{entry}.js")))?)?;
    let wasm = fs::read(input.join(format!("{entry}_bg.wasm")))?;
    let filename = format!("'{entry}_bg.wasm'");
    ensure!(
        glue.matches(&filename).count() == 1 && !glue.to_lowercase().contains("</script"),
        "Unexpected inline module"
    );
    let uri = format!("'data:application/wasm;base64,{}'", STANDARD.encode(wasm));
    Ok(glue.replace(&filename, &uri))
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

pub fn publish(input: &Path, output: &Path, previous: Option<&Path>, name: &str) -> Result<String> {
    let js = format!("{name}.js");
    let wasm = format!("{name}_bg.wasm");
    let mut glue = fs::read_to_string(input.join(&js))?;
    if matches!(
        name,
        "timer" | "reading" | "gallery" | "calendar" | "profile" | "garden"
    ) {
        glue = automatic(&glue)?;
    }
    let binary = fs::read(input.join(&wasm))?;
    let mut pair = vec![
        (js.as_str(), glue.as_bytes()),
        (wasm.as_str(), binary.as_slice()),
    ];
    let mut sheets = Vec::new();
    let (css, comments, binary_comments, search, binary_search);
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
    } else if name == "calendar" {
        sheets.push((
            "calendar.css",
            crate::styles::compact("calendar.css", crate::calendar::CSS)?,
        ));
    } else if name == "gallery" {
        sheets.push((
            "gallery.css",
            crate::styles::compact("gallery.css", crate::gallery::CSS)?,
        ));
    } else if name == "reading" {
        css = [
            crate::reader::CSS,
            include_str!("../../static/styles/pages/reading/listing.css"),
            include_str!("../../static/styles/pages/reading/series.css"),
            include_str!("../../static/styles/pages/reading/archives.css"),
            include_str!("../../static/styles/pages/reading/tags.css"),
            include_str!("../../static/styles/pages/reading/search.css"),
            include_str!("../../static/styles/pages/reading/poetry-list.css"),
            include_str!("../../static/styles/pages/reading/poetry.css"),
            include_str!("../../static/styles/pages/reading/diagram.css"),
        ]
        .join("\n");
        sheets.push(("reading.css", crate::styles::compact("reading.css", &css)?));
        // Navigation checks reading.css to decide whether it can reuse this
        // document. Keep both optional modules under that same key.
        search = automatic(&fs::read_to_string(input.join("search.js"))?)?;
        binary_search = fs::read(input.join("search_bg.wasm"))?;
        pair.push(("search.js", search.as_bytes()));
        pair.push(("search_bg.wasm", &binary_search));
        comments = automatic(&fs::read_to_string(input.join("comments.js"))?)?;
        binary_comments = fs::read(input.join("comments_bg.wasm"))?;
        let style = concat!(
            include_str!("../../static/styles/components/comments/discussion.css"),
            "\n",
            include_str!("../../static/styles/components/comments/composer.css")
        );
        pair.push(("comments.js", comments.as_bytes()));
        pair.push(("comments_bg.wasm", &binary_comments));
        sheets.push((
            "comments.css",
            crate::styles::compact("comments.css", style)?,
        ));
    }
    pair.extend(sheets.iter().map(|(name, css)| (*name, css.as_bytes())));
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
    if let Some(previous) = previous {
        let old = fs::read_to_string(previous.join(&manifest)).unwrap_or_default();
        for key in old.lines().filter(|key| {
            *key != id && key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit())
        }) {
            let from = previous.join(key);
            if !pair.iter().all(|(file, _)| from.join(file).is_file()) {
                continue;
            }
            let to = output.join(key);
            fs::create_dir_all(&to)?;
            for (file, _) in &pair {
                fs::copy(from.join(file), to.join(file))?;
            }
            versions.push('\n');
            versions.push_str(key);
            break;
        }
    }
    fs::write(output.join(manifest), versions)?;
    Ok(format!("/pkg/{id}"))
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
    fn optional_modules_share_the_reader_revision() -> Result<()> {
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
        let first = publish(&root, &output, None, "reading")?;
        fs::write(root.join("comments_bg.wasm"), [1])?;
        let second = publish(&root, &output, None, "reading")?;
        assert_ne!(first, second);
        for (index, url) in [first, second].iter().enumerate() {
            let dir = root.join(url.trim_start_matches('/'));
            assert_eq!(fs::read(dir.join("comments_bg.wasm"))?, [index as u8]);
            assert_eq!(fs::read(dir.join("search_bg.wasm"))?, [0]);
            assert!(fs::read_to_string(dir.join("search.js"))?.ends_with("await __wbg_init();\n"));
            assert!(
                fs::read_to_string(dir.join("comments.js"))?.ends_with("await __wbg_init();\n")
            );
            assert!(fs::read_to_string(dir.join("comments.css"))?.contains(".wl-card"));
            assert!(!fs::read_to_string(dir.join("reading.css"))?.contains(".wl-card"));
        }
        Ok(())
    }

    #[test]
    fn rebuild_keeps_exactly_one_previous_pair_and_leaves_unrelated_files() -> Result<()> {
        // Stay inside the checked build's disposable Cargo output directory.
        let root = std::env::current_exe()?.with_extension("asset-test");
        fs::create_dir_all(&root)?;
        let binding = root.join("home.js");
        let wasm = root.join("home_bg.wasm");
        fs::write(&binding, b"binding")?;
        fs::write(&wasm, [0])?;
        let initial = root.join("initial");
        let first = publish(&root, &initial, None, "home")?;
        let old = initial.join(first.strip_prefix("/pkg/").unwrap());
        fs::write(old.join("index.html"), b"unrelated")?;
        fs::write(&binding, b"new binding")?;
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
