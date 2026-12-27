//! Exercise the actual publisher in isolation with an alternate collection.
use anyhow::Result;
use std::{fs, process::Command};

#[test]
fn standalone_build_keeps_hidden_routes_out_of_discovery_and_renders_new_diagrams() -> Result<()> {
    let root = std::env::current_exe()?.with_extension("library-test");
    let content = root.join("content");
    let output = root.join("dist");
    let source = content.join("cs/posts/First.md");
    // ./build.sh check provides the real bindings. Native-only test runs
    // need just the export and binary names recognized by the publisher.
    let pkg = if let Some(pkg) = std::env::var_os("SITE_PKG") {
        std::path::PathBuf::from(pkg)
    } else {
        let dir = root.join("bindings");
        fs::create_dir_all(&dir)?;
        for name in [
            "wall_layout",
            "home",
            "calendar",
            "timer",
            "diagnostics",
            "gallery",
            "reading",
            "comments",
            "search",
            "garden",
            "profile",
        ] {
            fs::write(
                dir.join(format!("{name}.js")),
                format!("'{name}_bg.wasm'\nexport {{ initSync, __wbg_init as default }};"),
            )?;
            fs::write(dir.join(format!("{name}_bg.wasm")), [0])?;
        }
        dir
    };
    let publish = || {
        Command::new(env!("CARGO_BIN_EXE_site"))
            .current_dir(&root)
            .arg(&content)
            .env("SITE_PKG", &pkg)
            .env_remove("SITE_PREVIOUS_PKG")
            .output()
    };
    for section in ["cs", "poetry"] {
        let dir = content.join(section).join("posts");
        fs::create_dir_all(&dir)?;
        for (name, flag) in [("Unlisted", "hidden"), ("Draft", "draft")] {
            fs::write(
                dir.join(format!("{name}.md")),
                format!(
                    "---\ntitle: {name}\ndate: 2026-02-02\n{flag}: true\ntags: [private-tag]\n---\n{name} text"
                ),
            )?;
        }
    }
    for (slug, draft) in [("demo", false), ("private-app", true)] {
        let dir = content.join("projects").join(slug);
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("index.md"),
            format!(
                "---\ntitle: {slug}\nsummary: Try it\nstack: [Rust]\ncategory: App\nrepo: owner/demo\ndraft: {draft}\n---\n**Hello**"
            ),
        )?;
    }
    let note = |body: &str| format!("---\ntitle: First\ndate: 2026-01-01\n---\n{body}\n");
    let diagram = "```mermaid\nflowchart LR\nA[本地] --> B[构建]\n```\n";
    fs::write(&source, note(&diagram.repeat(2)))?;
    let build = publish()?;
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let check = fs::read_to_string(output.join("diagnostics/index.html"))?;
    let home = fs::read_to_string(output.join("index.html"))?;
    assert!(!home.contains("data-first-post"));
    assert!(!home.contains("reader.json"));
    let posts = fs::read_to_string(output.join("cs/index.html"))?;
    assert!(
        posts.contains(r#"id="reader-first" type="application/json" data-path="/cs/posts/first/""#)
    );
    assert!(!posts.contains("Unlisted text"));
    for key in ["noindex", "/diagnostics.js", "/diagnostics_bg.wasm"] {
        assert!(check.contains(key), "{key}");
    }
    for file in [
        "index.html",
        "cs/posts/first/index.html",
        "404.html",
        "sitemap-0.xml",
    ] {
        assert!(
            !fs::read_to_string(output.join(file))?.contains("/diagnostics"),
            "{file}"
        );
    }
    let project = fs::read_to_string(output.join("projects/demo/index.html"))?;
    assert!(project.contains("<strong>Hello</strong>"));
    assert!(project.contains("https://github.com/owner/demo"));
    assert!(!output.join("projects/private-app").exists());
    for file in ["projects/index.html", "search/index.html", "sitemap-0.xml"] {
        let html = fs::read_to_string(output.join(file))?;
        assert!(
            html.contains("demo") && !html.contains("private-app"),
            "{file}"
        );
    }
    for file in ["posts.json", "rss.xml", "calendar/index.html"] {
        assert!(
            !fs::read_to_string(output.join(file))?.contains("demo"),
            "{file}"
        );
    }
    let page = fs::read_to_string(output.join("cs/posts/first/index.html"))?;
    assert_eq!(page.matches("class=\"mermaid-wrapper\"").count(), 2);
    let files = fs::read_dir(output.join("diagrams"))?.collect::<Result<Vec<_>, _>>()?;
    assert_eq!(files.len(), 1);
    assert!(fs::read_to_string(files[0].path())?.contains("本地"));
    assert!(page.contains(files[0].file_name().to_str().unwrap()));
    for section in ["cs", "poetry"] {
        let dir = output.join(section).join("posts");
        assert!(!dir.join("draft").exists());
        let hidden = fs::read_to_string(dir.join("unlisted/index.html"))?;
        assert!(hidden.contains("noindex, nofollow"));
        assert!(hidden.contains("Unlisted text"));
    }
    assert!(!output.join("tags/private-tag").exists());
    for file in [
        "index.html",
        "posts.json",
        "rss.xml",
        "sitemap-0.xml",
        "archives/index.html",
        "poetry/index.html",
        "calendar/index.html",
        "about/index.html",
        "404.html",
    ] {
        let body = fs::read_to_string(output.join(file))?.to_lowercase();
        assert!(
            !body.contains("unlisted") && !body.contains("private-tag"),
            "{file}"
        );
    }
    fs::write(
        &source,
        note(&format!("{diagram}\n```mermaid\ngraph LR\nA -->\n```")),
    )?;
    let broken = publish()?;
    let message = String::from_utf8_lossy(&broken.stderr);
    assert!(!broken.status.success());
    assert!(
        message.contains("/cs/posts/first/") && message.contains("Mermaid block 2"),
        "{message}"
    );
    fs::remove_dir_all(root)?;
    Ok(())
}
