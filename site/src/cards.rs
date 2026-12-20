use crate::content::HomeData;
use dioxus::prelude::*;

pub(crate) const NAV_LINKS: [(&str, &str, &str); 7] = [
    (
        "cs",
        "Posts",
        "M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10",
    ),
    (
        "series",
        "Series",
        "m12 3 9 5-9 5-9-5 9-5Zm-9 9 9 5 9-5m-18 4 9 5 9-5",
    ),
    (
        "tags",
        "Tags",
        "M7 7h.01M7 3h5c.512 0 1.024.195 1.414.586l7 7a2 2 0 010 2.828l-7 7a2 2 0 01-2.828 0l-7-7A1.994 1.994 0 013 12V7a4 4 0 014-4z",
    ),
    (
        "archives",
        "Archives",
        "M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z",
    ),
    (
        "poetry",
        "Poetry",
        "M4 4h5a3 3 0 0 1 3 3v13a3 3 0 0 0-3-3H4a2 2 0 0 0-2 2V6a2 2 0 0 1 2-2ZM20 4h-5a3 3 0 0 0-3 3v13a3 3 0 0 1 3-3h5a2 2 0 0 1 2 2V6a2 2 0 0 0-2-2Z",
    ),
    (
        "friends",
        "Friends",
        "M10 13a5 5 0 007.07 0l3-3a5 5 0 00-7.07-7.07l-1.72 1.71m2.72 6.36a5 5 0 00-7.07 0l-3 3A5 5 0 0011 21.07l1.71-1.71",
    ),
    (
        "search",
        "Search",
        "M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z",
    ),
];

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
        rsx! { a { href:"/timer/", "aria-label":"Open timer", title:"Open timer", "data-tilt":"true", "data-glass":"", style:"transform:perspective(1200px)", class, {layers} } }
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
