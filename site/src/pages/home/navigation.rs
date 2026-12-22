use crate::cards::{NAV_LINKS, glass};
use dioxus::prelude::*;

pub(super) fn navigation() -> Element {
    rsx! {
        div {
            id: "navCard",
            class: "order-7 desktop:order-none desktop:col-start-1 desktop:row-start-2 desktop:place-self-start desktop:self-center desktop:translate-x-64 desktop:-translate-y-0 transition-all duration-500",
            "data-home": "",
            div {
                class: "glass-card relative overflow-hidden bg-white/30 backdrop-blur-xl border border-white/60 rounded-[2rem] p-5 hover:scale-[1.02] hover:-translate-y-1 transition-all duration-500 ease-out cursor-pointer w-full max-w-[85vw] desktop:w-auto",
                "data-tilt": "true",
                style: "transform: perspective(1200px); transform-style: preserve-3d; will-change: transform; box-shadow: 0 20px 40px -15px rgba(0, 0, 0, 0.08), 0 40px 60px -20px rgba(0, 0, 0, 0.05), inset 0 1px 1px 0 rgba(255, 255, 255, 0.7), inset 0 -1px 1px 0 rgba(255, 255, 255, 0.3);",
                "data-home": "",
                div {
                    class: "absolute top-0 left-4 right-4 h-px bg-gradient-to-r from-transparent via-white/80 to-transparent pointer-events-none z-[1]",
                    "data-home": "",
                }
                div {
                    class: "absolute inset-0 rounded-[2rem] pointer-events-none z-[1]",
                    style: "background: linear-gradient( 165deg, rgba(255, 255, 255, 0.5) 0%, rgba(255, 255, 255, 0.2) 30%, rgba(255, 255, 255, 0.05) 60%, rgba(255, 255, 255, 0) 100% );",
                    "data-home": "",
                }
                div {
                    class: "absolute bottom-0 left-0 right-0 h-1/3 rounded-b-[2rem] pointer-events-none z-[1]",
                    style: "background: linear-gradient( to top, rgba(255, 255, 255, 0.15) 0%, transparent 100% );",
                    "data-home": "",
                }
                div {
                    class: "glare absolute inset-0 rounded-[2rem] pointer-events-none z-[2] opacity-0 transition-opacity duration-500",
                    style: "background: radial-gradient( circle at 50% 50%, rgba(255, 255, 255, 0.9) 0%, rgba(255, 255, 255, 0.5) 20%, rgba(255, 255, 255, 0.2) 40%, transparent 70% ); mix-blend-mode: soft-light;",
                    "data-home": "",
                }
                div {
                    class: "relative z-[999] h-full",
                    style: "pointer-events: auto;",
                    "data-home": "",
                    div {
                        class: "nav-container flex desktop:flex-row flex-col gap-4",
                        "data-home": "",
                        a {
                            href: "/about/",
                            class: "flex-shrink-0",
                            "aria-label": "About iqwqi",
                            title: "About iqwqi",
                            "data-home": "",
                            div {
                                class: "nav-avatar relative w-14 h-14 desktop:w-16 desktop:h-16 translate-x-2 translate-y-2",
                                "data-home": "",
                                img {
                                    src: "/generated/site/avatar-160.webp",
                                    "loading": "lazy",
                                    "width": "160",
                                    "height": "160",
                                    alt: "iqwqi",
                                    class: "w-full h-full object-cover rounded-[1rem] border-2 border-white/60 shadow-md",
                                    "data-home": "",
                                }
                                div {
                                    class: "absolute -bottom-0.5 -right-0.5 w-3.5 h-3.5 bg-green-400 rounded-full border-2 border-white shadow-sm",
                                    "data-home": "",
                                }
                            }
                        }
                        nav {
                            class: "nav-links flex flex-col gap-2",
                            style: "--last: {NAV_LINKS.len() - 1}",
                            "data-home": "",
                            for (index, (path,label,icon)) in NAV_LINKS.into_iter().enumerate() {
                                a {
                                    href: crate::cards::nav_url(path),
                                    class: "nav-link plain-action font-['Home_Sans']",
                                    style: "--step: {index}",
                                    "data-home": "",
                                    svg {
                                        class: "w-4 h-4 flex-shrink-0", "fill": "none", "stroke": "currentColor",
                                        "viewBox": "0 0 24 24", "data-home": "",
                                        path {
                                            "stroke-linecap": "round", "stroke-linejoin": "round",
                                            "stroke-width": if path == "poetry" { "1.8" } else { "2" },
                                            d: "{icon}", "data-home": "",
                                        }
                                    }
                                    span { "data-home": "", "{label}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn social() -> Element {
    rsx! {
        div {
            class: "home-social-slot order-5 desktop:order-none desktop:col-start-3 desktop:row-start-2 desktop:place-self-start desktop:self-center desktop:translate-x-4 desktop:translate-y-2",
            "data-home": "",
            {glass("w-auto desktop:scale-90", false, false, rsx! {
                    div {
                        class: "flex flex-col items-center gap-3",
                        "data-home": "",
                        a {
                            href: "https://github.com/QwQBiG",
                            target: "_blank",
                            rel: "noopener noreferrer",
                            class: "p-3 rounded-xl bg-white/40 hover:bg-white/60 border border-white/50 hover:border-purple-400/50 transition-all hover:-translate-y-1 hover:shadow-lg group",
                            "aria-label": "GitHub",
                            "data-home": "",
                            svg {
                                class: "w-6 h-6 text-gray-700 group-hover:text-purple-600 transition-colors",
                                "fill": "currentColor",
                                "viewBox": "0 0 24 24",
                                "data-home": "",
                                path {
                                    d: crate::cards::GITHUB_PATH,
                                    "data-home": "",
                                }
                            }
                        }
                        a {
                            href: "https://space.bilibili.com/3546921071282890?spm_id_from=333.1007.0.0",
                            target: "_blank",
                            rel: "noopener noreferrer",
                            class: "p-3 rounded-xl bg-white/40 hover:bg-white/60 border border-white/50 hover:border-pink-400/50 transition-all hover:-translate-y-1 hover:shadow-lg group",
                            "aria-label": "Bilibili",
                            "data-home": "",
                            svg {
                                class: "w-6 h-6 text-gray-700 group-hover:text-pink-500 transition-colors",
                                "fill": "currentColor",
                                "viewBox": "0 0 24 24",
                                "data-home": "",
                                path {
                                    d: crate::cards::BILIBILI_PATH,
                                    "data-home": "",
                                }
                            }
                        }
                        a {
                            href: "https://leetcode.cn/u/iqwqi/",
                            target: "_blank",
                            rel: "noopener noreferrer",
                            class: "p-3 rounded-xl bg-white/40 hover:bg-white/60 border border-white/50 hover:border-yellow-500/50 transition-all hover:-translate-y-1 hover:shadow-lg group",
                            "aria-label": "LeetCode",
                            "data-home": "",
                            svg {
                                class: "w-6 h-6 text-gray-700 group-hover:text-yellow-600 transition-colors",
                                "fill": "currentColor",
                                "viewBox": "0 0 24 24",
                                "data-home": "",
                                path {
                                    d: crate::cards::LEETCODE_DASH_PATH,
                                    "data-home": "",
                                }
                                path {
                                    d: crate::cards::LEETCODE_PATH,
                                    "data-home": "",
                                }
                            }
                        }
                    }
            })}
        }
    }
}
