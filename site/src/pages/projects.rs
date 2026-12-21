//! The collection uses the reader shell. Only the artwork and demo vary by project.
mod sales;

use crate::{assets::ReaderAssets, markdown, projects::Project, publication::render, reader};
use anyhow::{Context, Result};
use dioxus::prelude::*;

const INDEX: &str = "/projects/";

pub(crate) fn publish(projects: &[Project], pkg: &ReaderAssets) -> Result<()> {
    render(INDEX, overview(projects, pkg))?;
    for project in projects {
        let body = markdown::render(&project.body).with_context(|| project.url())?;
        render(&project.url(), detail(project, body.html, pkg))?;
    }
    Ok(())
}

fn overview(projects: &[Project], pkg: &ReaderAssets) -> Element {
    let total = crate::browse::count(projects.len(), "project");
    rsx! {
        {reader::head("Projects", "Explore my apps, experiments, and coursework.", INDEX, pkg, false)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("projects")}
            main { class: "flex-1 pt-24 pb-12", "data-reader": "", tabindex: "-1",
                div { class: "series-index max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    header { class: "browse-header compact",
                        h1 { "Projects" }
                        div { class: "controls", p { class: "summary", "{total}" } }
                        img { class: "illustration", src: "/images/projects/folder.svg", alt: "", width: "244", height: "144" }
                    }
                    div { class: "grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5",
                        for project in projects {
                            article { class: "series-card group project-card", "data-project": "{project.slug}",
                                a { class: "series-overview", href: project.url(),
                                    {cover(project)}
                                    div { class: "series-meta",
                                        span { "{project.category}" }
                                        span { "aria-hidden": "true", "→" }
                                    }
                                    h2 { "{project.title}" }
                                    p { lang: "zh-CN", "{project.summary}" }
                                    {stack(project)}
                                }
                            }
                        }
                    }
                }
            }
            {reader::footer()}
        }
    }
}

fn stack(project: &Project) -> Element {
    rsx! {
        ul { class: "project-stack", "aria-label": "Built with",
            for tool in &project.stack { li { "{tool}" } }
        }
    }
}

fn cover(project: &Project) -> Element {
    let file = format!("images/projects/{}.svg", project.slug);
    let src = if std::path::Path::new("dist").join(&file).is_file() {
        format!("/{file}")
    } else {
        "/images/projects/folder.svg".into()
    };
    rsx! {
        div { class: "project-cover",
            img { src: src, alt: "", width: "320", height: "180" }
        }
    }
}

fn preview(project: &Project) -> Element {
    match project.slug.as_str() {
        "car-sales" => sales::dashboard(),
        "xiangece" => rsx! {
            div { class: "project-phone",
                {cover(project)}
                a { href: "/images/projects/android-today.webp", "aria-label": "View the Today screen at full size",
                    img { src: "/images/projects/android-today.webp", width: "720", height: "1566",
                        alt: "A class, its room number and two tasks on the Today screen" }
                }
            }
        },
        _ => cover(project),
    }
}

fn detail(project: &Project, html: String, pkg: &ReaderAssets) -> Element {
    let has_code = html.contains("<pre");
    rsx! {
        {reader::head(&project.title, &project.summary, &project.url(), pkg, has_code)}
        body { class: reader::SHELL,
            {crate::timer::floating_nav("projects")}
            main { class: "flex-1 pt-24 pb-12", "data-reader": "", tabindex: "-1",
                div { class: "max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    article { class: "project-detail glass-container", "data-project": "{project.slug}",
                        header { class: "project-hero",
                            div { class: "project-intro",
                                div { class: "project-trail",
                                    a { href: INDEX, "← Projects" }
                                    span { "{project.category}" }
                                }
                                h1 { "{project.title}" }
                                p { lang: "zh-CN", "{project.summary}" }
                                {stack(project)}
                                div { class: "project-actions",
                                    if let Some(link) = &project.launch {
                                        a { href: "{link.href}", "{link.label}" }
                                    }
                                    a { href: "https://github.com/{project.repo}", "View on GitHub" }
                                }
                            }
                            {preview(project)}
                        }
                        div { class: "prose prose-lg project-notes", lang: "zh-CN", dangerous_inner_html: html }
                    }
                }
                if has_code { {reader::code_controls()} }
            }
            {reader::footer()}
        }
    }
}
