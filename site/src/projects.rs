//! Undated projects have their own routes and never enter the writing feeds.
use crate::content;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Project {
    #[serde(skip)]
    pub slug: String,
    pub title: String,
    pub category: String,
    pub summary: String,
    pub stack: Vec<String>,
    pub repo: String,
    pub launch: Option<Launch>,
    #[serde(default)]
    weight: i32,
    #[serde(default)]
    draft: bool,
    #[serde(skip)]
    pub body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Launch {
    pub label: String,
    pub href: String,
}

pub(crate) fn valid_slug(slug: &str) -> bool {
    slug.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

impl Project {
    pub fn url(&self) -> String {
        format!("/projects/{}/", self.slug)
    }

    fn parse(slug: &str, source: &str) -> Result<Self> {
        ensure!(valid_slug(slug), "expected a lowercase project slug");
        let (mut project, body) = content::read::<Self>(source)?;
        ensure!(
            !project.title.trim().is_empty() && !project.summary.trim().is_empty(),
            "missing project title or summary"
        );
        ensure!(
            project.repo.split_once('/').is_some_and(|(owner, name)| {
                [owner, name].iter().all(|s| {
                    !matches!(*s, "" | "." | "..")
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
                })
            }),
            "expected a GitHub owner/repository"
        );
        if let Some(link) = &project.launch {
            ensure!(
                !link.label.trim().is_empty()
                    && (link.href.starts_with("https://") || link.href.starts_with('/'))
                    && !link.href.starts_with("//")
                    && !link.href.contains(['\\', '\n', '\r', '\t', ' ']),
                "expected a labeled HTTPS or site link"
            );
        }
        project.slug = slug.into();
        project.body = body.into();
        Ok(project)
    }
}

pub(crate) fn scan(root: &Path) -> Result<Vec<Project>> {
    let dir = root.join("projects");
    let mut projects = Vec::new();
    // Alternate collections may contain only the two writing sections.
    if dir.try_exists()? {
        for folder in fs::read_dir(dir)? {
            let folder = folder?;
            if !folder.file_type()?.is_dir() {
                continue;
            }
            let file = folder.path().join("index.md");
            let source = fs::read_to_string(&file)
                .with_context(|| file.display().to_string())?
                .replace("\r\n", "\n");
            let project = Project::parse(&folder.file_name().to_string_lossy(), &source)
                .with_context(|| file.display().to_string())?;
            if !project.draft {
                projects.push(project);
            }
        }
    }
    projects.sort_by(|a, b| (a.weight, &a.slug).cmp(&(b.weight, &b.slug)));
    Ok(projects)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_owns_one_route_even_if_its_repository_moves() -> Result<()> {
        let note = "---\ntitle: Test\nsummary: Demo\ncategory: App\nstack: [Rust]\nrepo: author/Renamed\n---\nBody";
        let project = Project::parse("my-app", note)?;
        assert_eq!(project.url(), "/projects/my-app/");
        assert_eq!(project.body, "Body");
        assert!(project.launch.is_none());
        for slug in ["", "../", "a/b", "My App", "-app", "app--name", "%2e"] {
            assert!(Project::parse(slug, note).is_err());
        }
        for href in ["javascript:void(0)", "//other.example", "/\\other.example"] {
            let bad = note.replace(
                "repo:",
                &format!("launch: {{label: Open, href: '{href}'}}\nrepo:"),
            );
            assert!(Project::parse("demo", &bad).is_err());
        }
        Ok(())
    }
}
