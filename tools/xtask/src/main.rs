//! The launcher supplies a fresh target and owns cleanup, including on signals.
//! Keep this binary std-only so bootstrapping it needs no persistent Cargo target.
mod publish;

use std::{env, error::Error, ffi::OsString, fs, path::Path, process::Command, time::Instant};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
const WASM: &str = "wasm32-unknown-unknown";
const ENTRIES: &[&str] = &[
    "startup", "home", "timer", "reading", "search", "comments", "gallery", "calendar", "profile",
    "garden",
];

fn run(cmd: &mut Command) -> Result {
    let start = Instant::now();
    let status = cmd.status()?;
    if !status.success() {
        return Err(format!("{cmd:?} exited with {status}").into());
    }
    if cmd.get_program() == "cargo" {
        let args = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!("  cargo {args} ({:.2?})", start.elapsed());
    }
    Ok(())
}

fn browser(action: &str) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.args([action, "--locked", "--target", WASM]);
    for name in ENTRIES {
        cmd.arg("-p").arg(if *name == "startup" {
            name.to_string()
        } else {
            format!("{name}-browser")
        });
    }
    cmd
}

fn check() -> Result {
    run(Command::new("cargo").args(["fmt", "--all", "--", "--check"]))?;
    run(Command::new("cargo").args([
        "clippy",
        "--locked",
        "--workspace",
        "--all-targets",
        "--all-features",
        "--",
        "-D",
        "warnings",
    ]))?;
    run(browser("clippy").args(["-p", "ui", "--", "-D", "warnings"]))
}

// Remap local paths in panic messages without splitting paths containing spaces.
fn flags() -> Result<OsString> {
    let mut flags = env::var_os("CARGO_ENCODED_RUSTFLAGS").unwrap_or_else(|| {
        env::var("RUSTFLAGS")
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("\x1f")
            .into()
    });
    let registry = env::var_os("CARGO_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".cargo")))
        .ok_or("Missing Cargo home")?;
    for (dir, alias) in [
        (env::current_dir()?, "/site"),
        (registry.join("registry/src"), "/cargo/registry/src"),
    ] {
        if !flags.is_empty() {
            flags.push("\x1f");
        }
        flags.push("--remap-path-prefix=");
        flags.push(dir);
        flags.push("=");
        flags.push(alias);
    }
    Ok(flags)
}

fn bindings(target: &Path, pkg: &Path) -> Result {
    let optimize = Command::new("wasm-opt")
        .arg("--version")
        .output()
        .is_ok_and(|result| result.status.success());
    for name in ENTRIES.iter().copied().chain(["wall_layout"]) {
        let file = match name {
            "startup" => "startup.wasm".to_owned(),
            // Cargo keeps the hyphen on the gallery binary target.
            "wall_layout" => "gallery-browser.wasm".to_owned(),
            _ => format!("{name}_browser.wasm"),
        };
        let mut bind = Command::new("wasm-bindgen");
        if name == "home" {
            bind.args(["--target", "no-modules", "--no-modules-global", "startHome"]);
        } else {
            bind.args(["--target", "web"]);
        }
        run(bind
            .args([
                "--remove-name-section",
                "--remove-producers-section",
                "--no-typescript",
                "--out-name",
                name,
                "--out-dir",
            ])
            .arg(pkg)
            .arg(target.join(WASM).join("web").join(file)))?;
        if optimize {
            let wasm = pkg.join(format!("{name}_bg.wasm"));
            run(Command::new("wasm-opt")
                .arg("-Oz")
                .arg(&wasm)
                .arg("-o")
                .arg(&wasm))?;
        }
    }
    Ok(())
}

fn main() -> Result {
    let target = std::path::PathBuf::from(env::var_os("CARGO_TARGET_DIR").ok_or("Use ./build.sh")?);
    let work = target.parent().ok_or("Missing workspace")?;
    if work.parent() != Some(&env::current_dir()?.join("target"))
        || !work
            .file_name()
            .unwrap()
            .as_encoded_bytes()
            .starts_with(b"run.")
    {
        return Err("Use ./build.sh with a private target".into());
    }
    let args: Vec<_> = env::args().skip(1).collect();
    let mode = args.first().map_or("build", String::as_str);
    if args.len() > 1 || !matches!(mode, "build" | "check" | "preview" | "clean" | "bench") {
        return Err("Usage: ./build.sh [build|check|preview|clean|bench]".into());
    }
    if mode == "clean" {
        // Other jobs may be using these directories. Only clean our own job.
        for entry in fs::read_dir(work.parent().unwrap())? {
            let dir = entry?.path();
            if dir != work
                && dir
                    .file_name()
                    .unwrap()
                    .as_encoded_bytes()
                    .starts_with(b"run.")
            {
                eprintln!("Preserving {}", dir.display());
            }
        }
        return Ok(());
    }
    let content =
        fs::canonicalize(env::var_os("CONTENT_DIR").unwrap_or_else(|| "src/content".into()))?;
    for section in ["cs", "poetry"] {
        if !content.join(section).is_dir() {
            return Err(format!("Missing {section} in {}", content.display()).into());
        }
    }
    if mode == "check" {
        check()?;
    }
    run(browser("build")
        .args(["--profile", "web"])
        .env("CARGO_ENCODED_RUSTFLAGS", flags()?))?;
    bindings(&target, &work.join("pkg"))?;
    let mut native = Command::new("cargo");
    native.args(["build", "--locked", "-p", "homepage"]);
    if mode == "bench" {
        native.args(["--features", "diagnostics"]);
    }
    run(&mut native)?;
    if mode == "check" {
        run(Command::new("cargo").args(["test", "--locked", "--workspace"]))?;
    }
    publish::render(
        work,
        &target.join("debug/homepage"),
        &content,
        mode == "bench",
    )
}
