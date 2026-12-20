use crate::cards::glass;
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
                            href: "https://iqwqi.win/about/",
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
                            "data-home": "",
                            a {
                                href: "https://iqwqi.win/cs/",
                                class: "nav-link plain-action font-['Home_Sans']",
                                "data-home": "",
                                svg {
                                    class: "w-4 h-4 flex-shrink-0",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10",
                                        "data-home": "",
                                    }
                                }
                                span {
                                    "data-home": "",
                                    "Posts"
                                }
                            }
                            a {
                                href: "https://iqwqi.win/series/",
                                class: "nav-link plain-action font-['Home_Sans']",
                                "data-home": "",
                                svg {
                                    class: "w-4 h-4 flex-shrink-0",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "m12 3 9 5-9 5-9-5 9-5Zm-9 9 9 5 9-5m-18 4 9 5 9-5",
                                        "data-home": "",
                                    }
                                }
                                span {
                                    "data-home": "",
                                    "Series"
                                }
                            }
                            a {
                                href: "https://iqwqi.win/tags/",
                                class: "nav-link plain-action font-['Home_Sans']",
                                "data-home": "",
                                svg {
                                    class: "w-4 h-4 flex-shrink-0",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M7 7h.01M7 3h5c.512 0 1.024.195 1.414.586l7 7a2 2 0 010 2.828l-7 7a2 2 0 01-2.828 0l-7-7A1.994 1.994 0 013 12V7a4 4 0 014-4z",
                                        "data-home": "",
                                    }
                                }
                                span {
                                    "data-home": "",
                                    "Tags"
                                }
                            }
                            a {
                                href: "https://iqwqi.win/archives/",
                                class: "nav-link plain-action font-['Home_Sans']",
                                "data-home": "",
                                svg {
                                    class: "w-4 h-4 flex-shrink-0",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z",
                                        "data-home": "",
                                    }
                                }
                                span {
                                    "data-home": "",
                                    "Archives"
                                }
                            }
                            a {
                                href: "https://iqwqi.win/poetry/",
                                class: "nav-link plain-action font-['Home_Sans']",
                                "data-home": "",
                                svg {
                                    class: "w-4 h-4 flex-shrink-0",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "1.8",
                                        d: "M4 4h5a3 3 0 0 1 3 3v13a3 3 0 0 0-3-3H4a2 2 0 0 0-2 2V6a2 2 0 0 1 2-2Z",
                                        "data-home": "",
                                    }
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "1.8",
                                        d: "M20 4h-5a3 3 0 0 0-3 3v13a3 3 0 0 1 3-3h5a2 2 0 0 1 2 2V6a2 2 0 0 0-2-2Z",
                                        "data-home": "",
                                    }
                                }
                                span {
                                    "data-home": "",
                                    "Poetry"
                                }
                            }
                            a {
                                href: "https://iqwqi.win/friends/",
                                class: "nav-link plain-action font-['Home_Sans']",
                                "aria-label": "Friends",
                                "data-home": "",
                                svg {
                                    class: "w-4 h-4 flex-shrink-0",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M10 13a5 5 0 007.07 0l3-3a5 5 0 00-7.07-7.07l-1.72 1.71m2.72 6.36a5 5 0 00-7.07 0l-3 3A5 5 0 0011 21.07l1.71-1.71",
                                        "data-home": "",
                                    }
                                }
                                span {
                                    "data-home": "",
                                    "Friends"
                                }
                            }
                            a {
                                href: "https://iqwqi.win/search/",
                                class: "nav-link plain-action font-['Home_Sans']",
                                "data-home": "",
                                svg {
                                    class: "w-4 h-4 flex-shrink-0",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z",
                                        "data-home": "",
                                    }
                                }
                                span {
                                    "data-home": "",
                                    "Search"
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
                                    d: "M12 0c-6.626 0-12 5.373-12 12 0 5.302 3.438 9.8 8.207 11.387.599.111.793-.261.793-.577v-2.234c-3.338.726-4.033-1.416-4.033-1.416-.546-1.387-1.333-1.756-1.333-1.756-1.089-.745.083-.729.083-.729 1.205.084 1.839 1.237 1.839 1.237 1.07 1.834 2.807 1.304 3.492.997.107-.775.418-1.305.762-1.604-2.665-.305-5.467-1.334-5.467-5.931 0-1.311.469-2.381 1.236-3.221-.124-.303-.535-1.524.117-3.176 0 0 1.008-.322 3.301 1.23.957-.266 1.983-.399 3.003-.404 1.02.005 2.047.138 3.006.404 2.291-1.552 3.297-1.23 3.297-1.23.653 1.653.242 2.874.118 3.176.77.84 1.235 1.911 1.235 3.221 0 4.609-2.807 5.624-5.479 5.921.43.372.823 1.102.823 2.222v3.293c0 .319.192.694.801.576 4.765-1.589 8.199-6.086 8.199-11.386 0-6.627-5.373-12-12-12z",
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
                                    d: "M17.813 4.653h.854c1.51.054 2.769.578 3.773 1.574 1.004.995 1.524 2.249 1.56 3.76v7.36c-.036 1.51-.556 2.769-1.56 3.773s-2.262 1.524-3.773 1.56H5.333c-1.51-.036-2.769-.556-3.773-1.56S.036 18.858 0 17.347v-7.36c.036-1.511.556-2.765 1.56-3.76 1.004-.996 2.262-1.52 3.773-1.574h.774l-1.174-1.12a1.234 1.234 0 0 1-.373-.906c0-.356.124-.658.373-.907l.027-.027c.267-.249.573-.373.92-.373.347 0 .653.124.92.373L9.653 4.44c.071.071.134.142.187.213h4.267a.836.836 0 0 1 .16-.213l2.853-2.747c.267-.249.573-.373.92-.373.347 0 .662.151.929.4.267.249.391.551.391.907 0 .355-.124.657-.373.906l-1.174 1.12zM5.333 7.24c-.746.018-1.373.276-1.88.773-.506.498-.769 1.13-.786 1.894v7.52c.017.764.28 1.395.786 1.893.507.498 1.134.756 1.88.773h13.334c.746-.017 1.373-.275 1.88-.773.506-.498.769-1.129.786-1.893v-7.52c-.017-.765-.28-1.396-.786-1.894-.507-.497-1.134-.755-1.88-.773H5.333zM8 11.107c.373 0 .684.124.933.373.25.249.383.569.4.96v1.173c-.017.391-.15.711-.4.96-.249.25-.56.374-.933.374s-.684-.125-.933-.374c-.25-.249-.383-.569-.4-.96V12.44c0-.373.129-.689.386-.947.258-.257.574-.386.947-.386zm8 0c.373 0 .684.124.933.373.25.249.383.569.4.96v1.173c-.017.391-.15.711-.4.96-.249.25-.56.374-.933.374s-.684-.125-.933-.374c-.25-.249-.383-.569-.4-.96V12.44c.017-.391.15-.711.4-.96.249-.249.56-.373.933-.373z",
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
                                    d: "M22,14.355c0-0.742-0.564-1.346-1.26-1.346H10.676c-0.696,0-1.26,0.604-1.26,1.346s0.563,1.346,1.26,1.346H20.74C21.436,15.702,22,15.098,22,14.355z",
                                    "data-home": "",
                                }
                                path {
                                    d: "M3.482,18.187l4.313,4.361C8.768,23.527,10.113,24,11.598,24c1.485,0,2.83-0.512,3.805-1.494l2.588-2.637c0.51-0.514,0.492-1.365-0.039-1.9c-0.531-0.535-1.375-0.553-1.884-0.039l-2.676,2.607c-0.462,0.467-1.102,0.662-1.809,0.662s-1.346-0.195-1.81-0.662l-4.298-4.363c-0.463-0.467-0.696-1.15-0.696-1.863c0-0.713,0.233-1.357,0.696-1.824l4.285-4.38c0.463-0.467,1.116-0.645,1.822-0.645s1.346,0.195,1.809,0.662l2.676,2.606c0.51,0.515,1.354,0.497,1.885-0.038c0.531-0.536,0.549-1.387,0.039-1.901l-2.588-2.636c-0.649-0.646-1.471-1.116-2.392-1.33l-0.034-0.007l2.447-2.503c0.512-0.514,0.494-1.366-0.037-1.901c-0.531-0.535-1.376-0.552-1.887-0.038L3.482,10.476C2.509,11.458,2,12.813,2,14.311C2,15.809,2.509,17.207,3.482,18.187z",
                                    "data-home": "",
                                }
                            }
                        }
                    }
            })}
        }
    }
}
