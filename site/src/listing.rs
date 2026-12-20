use crate::{articles::Post, reader};
use dioxus::prelude::*;

const ART: &str = include_str!("../posts.svg");
pub fn page(catalog: &[Post], pkg: &str, css: &str) -> Element {
    let member = |p: &Post| {
        p.record.series.iter().any(|name| {
            catalog
                .iter()
                .any(|entry| entry.record.collection && entry.record.title == *name)
        })
    };
    let posts: Vec<_> = catalog.iter().filter(|p| !p.record.collection).collect();
    let series = posts.iter().filter(|p| member(p)).count();
    let filters = [
        ("all", "All posts", posts.len()),
        ("single", "Standalone", posts.len() - series),
        ("series", "In series", series),
    ];
    rsx! {
        {reader::head("Computer Science","Notes on algorithms, programming languages, and systems administration.","/cs/",pkg,css,false)}
        body{ class: reader::SHELL,
            {crate::timer::floating_nav("cs")}
            main{class:"flex-1 pt-24 pb-12","data-reader":"",tabindex:"-1",
                div{class:"post-index max-w-6xl mx-auto px-4 sm:px-6 lg:px-8",
                    header{class:"browse-header",
                        h1{"Computer Science"}
                        div{class:"controls",
                            fieldset{"aria-label":"Filter posts",
                                for (value,label,count) in filters{
                                    label{
                                        input{class:"sr-only",r#type:"radio",name:"post-filter",value,checked:value=="all"}
                                        span{"{label} " small{"{count}"}}
                                    }
                                }
                            }
                        }
                        svg{class:"illustration","viewBox":"0 0 244 144", "fill":"none", "aria-hidden":"true","focusable":"false",dangerous_inner_html:ART}
                    }
                    div{class:"grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5",
                        for post in posts { {card(post,member(post))} }
                    }
                }
            }
            {reader::footer()}
        }
    }
}
fn card(post: &Post, series: bool) -> Element {
    let r = &post.record;
    let more = r.tags.len().saturating_sub(3);
    let summary = r.description.trim();
    rsx! {
        a{href:"{post.href}","aria-label":"{r.title}",draggable:"false","data-kind":if series {"series"} else {"single"},class:"post-preview",
            article{class:"group",
                div{class:"post-byline",
                    time{datetime:post.datetime(),"{post.displayed()}"}
                    if let Some(name)=r.series.first(){span{"{name}"}}
                }
                h2{"{r.title}"}
                if !summary.is_empty() && summary!=r.title.trim(){p{"{summary}"}}
                if !r.tags.is_empty(){
                    div{class:"post-topics",
                        for label in r.tags.iter().take(3){span{"{label}"}}
                        if more>0{small{"+{more}"}}
                    }
                }
            }
        }
    }
}
