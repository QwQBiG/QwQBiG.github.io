use crate::content::HomeData;
use dioxus::prelude::*;

pub fn glass(extra: &str, spacious: bool, timer: bool, children: Element) -> Element {
    let pad = if spacious { "p-6 md:p-8" } else { "p-4 md:p-5" };
    let class = format!(
        "glass-card relative overflow-hidden bg-white/30 backdrop-blur-xl border border-white/60 rounded-[2rem] {pad} hover:scale-[1.02] hover:-translate-y-1 transition-all duration-500 ease-out cursor-pointer {extra}"
    );
    let layers = rsx! {
        div { class: "absolute top-0 left-4 right-4 h-px bg-gradient-to-r from-transparent via-white/80 to-transparent pointer-events-none z-[1]", "data-glass": "" }
        div { class: "glass-sheen absolute inset-0 rounded-[2rem] pointer-events-none z-[1]", "data-glass": "" }
        div { class: "glass-base-glow absolute bottom-0 left-0 right-0 h-1/3 rounded-b-[2rem] pointer-events-none z-[1]", "data-glass": "" }
        div { class: "glare absolute inset-0 rounded-[2rem] pointer-events-none z-[2] opacity-0 transition-opacity duration-500", "data-glass": "" }
        div { class:"relative z-[999] h-full pointer-events-auto", "data-glass":"", {children} }
    };
    if timer {
        rsx! { a { href:"https://iqwqi.win/timer/", "aria-label":"Open timer", title:"Open timer", "data-tilt":"true", "data-glass":"", style:"transform:perspective(1200px)", class, {layers} } }
    } else {
        rsx! { div { "data-tilt":"true", "data-glass":"", style:"transform:perspective(1200px)", class, {layers} } }
    }
}

pub fn stat_links(data: &HomeData) -> Element {
    let stats = [
        ("posts", "cs", data.posts, "Published posts"),
        ("series", "series", data.series, "Post series"),
        ("tags", "tags", data.tags, "Tags across posts and poems"),
        ("poems", "poetry", data.poems, "Published poems"),
    ];
    rsx! {
        for (name, path, n, title) in stats {
            {
                let key=if path=="poetry" {path} else {name};
                let label=if n==1 && name!="series" {name.trim_end_matches('s')} else {name};
                rsx! {
                    a { href:"https://iqwqi.win/{path}/", title:"{title}", "aria-label":"{n} {label}", "data-stat":"{key}",
                        class:"plain-action text-center flex flex-col items-center rounded-xl", "data-home":"",
                        span { class:"stat-number font-['Cormorant_Garamond'] font-semibold", "data-home":"", "{n}" }
                        span { class:"text-xs text-gray-500 mt-0.5 font-['Home_Sans']", "data-home":"", "{label}" }
                    }
                }
            }
        }
    }
}

pub fn tag_links(data: &HomeData) -> Element {
    rsx! {
        for tag in &data.popular {
            {
                let summary=format!("{} {}",tag.count, if tag.count==1 {"post"} else {"posts"});
                rsx! {a { href:"{tag.href}",title:"{summary}","aria-label":"{tag.label}, {summary}",class:"tag", "data-home":"", "{tag.label}" }}
            }
        }
    }
}

pub fn latest_link(data: &HomeData) -> Element {
    let Some(post) = &data.latest else {
        return rsx! {p {"No posts yet."}};
    };
    rsx! {
        a { href:"{post.href}",class:"post-item block group flex-1 min-w-0","data-latest-posts":"", "data-home":"",
            div {class:"flex flex-col h-full min-w-0","data-home":"",
                h4 {class:"text-base font-semibold text-gray-800 group-hover:text-purple-600 transition-colors leading-snug mb-2 truncate",title:"{post.title}", "data-home":"", "{post.title}"}
                p {class:"text-xs text-gray-500 truncate mb-3 flex-1",title:"{post.summary}", "data-home":"", "{post.summary}"}
                div {class:"flex items-center justify-between pt-2 border-t border-gray-200/50","data-home":"",
                    time {"datetime":"{post.datetime}", class:"text-[10px] text-gray-400","data-home":"", "{post.displayed}"}
                    span {class:"text-[10px] text-purple-500 group-hover:translate-x-1 transition-transform font-['Home_Sans']","data-home":"", "Read →"}
                }
            }
        }
    }
}
