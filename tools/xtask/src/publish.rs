use super::{Command, Instant, Path, Result, fs, run};

fn validate(dir: &Path) -> Result {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(format!("Refusing symlink {}", entry.path().display()).into());
        }
        if kind.is_dir() {
            validate(&entry.path())?;
        }
    }
    Ok(())
}

fn replace(work: &Path, live: &Path) -> Result {
    let old = work.join("previous");
    if live.exists() {
        fs::rename(live, &old)?;
    }
    if let Err(err) = fs::rename(work.join("dist"), live) {
        if old.exists() {
            fs::rename(&old, live)?;
        }
        return Err(err.into());
    }
    if old.exists() {
        fs::rename(old, work.join("retired"))?;
    }
    Ok(())
}

pub fn render(work: &Path, binary: &Path, content: &Path, bench: bool) -> Result {
    // Only one publisher can read and advance the previous revision at a time.
    // The checkout directory is stable even when dist is replaced.
    let lock = fs::File::open(".")?;
    lock.try_lock()
        .map_err(|err| format!("Cannot lock preview for publication: {err}"))?;
    let live = Path::new("dist");
    if live.is_symlink() {
        return Err("Refusing a symlinked preview".into());
    }
    if live.exists() {
        if !live.join("pkg/reading.versions").is_file() && live.read_dir()?.next().is_some() {
            return Err("Refusing to replace unrecognised files in dist".into());
        }
        validate(live)?;
    }
    let staged = work.join("dist");
    let variants = if bench { 3 } else { 1 };
    let mut elapsed = Vec::with_capacity(variants);
    for index in 1..=variants {
        let copy = Instant::now();
        fs::create_dir(&staged)?;
        fs::copy("static/CNAME", staged.join("CNAME"))?;
        for dir in [
            "fonts",
            "generated",
            "music",
            "diagrams",
            "images",
            "licenses",
        ] {
            let source = Path::new("static").join(dir);
            if dir != "images" || source.exists() {
                run(Command::new("cp").arg("-R").arg(source).arg(&staged))?;
            }
        }
        fs::copy("LICENSE", staged.join("licenses/Apache-2.0.txt"))?;
        fs::copy("NOTICE", staged.join("licenses/NOTICE.txt"))?;
        if bench {
            eprintln!("Copied static files in {:.2?}", copy.elapsed());
        }
        let start = Instant::now();
        run(Command::new(binary)
            .current_dir(work)
            .arg(content)
            .env("SITE_PKG", work.join("pkg"))
            .env(
                "SITE_PREVIOUS_PKG",
                std::env::current_dir()?.join("dist/pkg"),
            ))?;
        let duration = start.elapsed();
        elapsed.push(duration);
        eprintln!("Rendered {index}/{variants} in {duration:.2?}");
        if bench {
            if index == variants {
                elapsed.sort_unstable();
                eprintln!("Median render time: {:.2?}", elapsed[variants / 2]);
                // Whole-document recompression is a separate, untimed pass.
                run(Command::new(binary).current_dir(work).arg("--report-sizes"))?;
            }
            fs::remove_dir_all(&staged)?;
        }
    }
    if !bench {
        replace(work, live)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_swap_restores_last_preview() -> Result {
        let root = std::env::current_exe()?.with_extension("swap-test");
        let live = root.join("live");
        fs::create_dir_all(&live)?;
        fs::write(live.join("index.html"), "previous")?;
        assert!(replace(&root, &live).is_err());
        assert_eq!(fs::read_to_string(live.join("index.html"))?, "previous");
        fs::create_dir(root.join("dist"))?;
        replace(&root, &live)?;
        assert!(live.is_dir() && !live.join("index.html").exists());
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
