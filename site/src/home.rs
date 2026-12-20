mod navigation;
use navigation::{navigation, social};
mod portrait;
use portrait::portrait;
mod widgets;
use crate::cards::{glass, latest_link, stat_links, tag_links};
use crate::content::HomeData;
use dioxus::prelude::*;
use widgets::{calendar, clock, music};

pub fn home(data: &HomeData) -> Element {
    rsx! {
        div {
            class: "min-h-screen w-full flex items-center justify-center overflow-hidden py-6 desktop:py-8 px-4 sm:px-6 desktop:px-12 xl:px-12",
            "data-home": "",
            div {
                id: "home-cards",
                class: "flex flex-col desktop:grid desktop:grid-cols-3 gap-6 desktop:gap-10 relative",
                "data-home": "",
                {welcome()}
                {statistics(data)}
                {clock()}
                {gallery()}
                {navigation()}
                {portrait()}
                {social()}
                {calendar()}
                {tags(data)}
                {music()}
                {latest(data)}
            }
        }
    }
}

fn welcome() -> Element {
    rsx! {
        div {
            class: "order-1 desktop:order-none desktop:col-start-1 desktop:row-start-1 desktop:place-self-start desktop:translate-y-4 welcome-card-offset",
            "data-home": "",
            {glass("w-full max-w-[92vw] desktop:max-w-sm", true, false, rsx! {
                    div {
                        class: "flex flex-col",
                        "data-home": "",
                        span {
                            class: "inline-block px-3 py-1.5 bg-gradient-to-r from-purple-100/80 to-pink-100/80 rounded-full text-xs font-medium text-purple-700 mb-3 w-fit border border-purple-200/50 font-['Home_Sans']",
                            "data-home": "",
                            "welcome to my world"
                        }
                        h2 {
                            class: "text-3xl font-semibold bg-gradient-to-r from-purple-700 to-pink-600 bg-clip-text text-transparent mb-2 font-['Cormorant_Garamond'] italic",
                            "data-home": "",
                            "iqwqi's world"
                        }
                        p {
                            class: "text-sm text-gray-500 mb-4 font-['Home_Sans'] font-light",
                            "data-home": "",
                            "explore · create · share"
                        }
                        div {
                            class: "flex flex-wrap gap-3",
                            "data-home": "",
                            a {
                                href: "https://iqwqi.win/cs/",
                                class: "group inline-flex items-center gap-2 px-5 py-2.5 bg-gradient-to-br from-purple-500/90 to-pink-500/90 text-white rounded-2xl font-medium text-sm tracking-wide hover:shadow-xl hover:shadow-purple-300/30 transition-all duration-300 hover:-translate-y-0.5 font-['Home_Sans'] backdrop-blur-sm border border-white/20",
                                "data-home": "",
                                span {
                                    "data-home": "",
                                    "Posts"
                                }
                                svg {
                                    class: "w-4 h-4 group-hover:translate-x-0.5 transition-transform",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "1.5",
                                        d: "M13 7l5 5m0 0l-5 5m5-5H6",
                                        "data-home": "",
                                    }
                                }
                            }
                            a {
                                href: "https://iqwqi.win/series/",
                                class: "group inline-flex items-center px-5 py-2.5 bg-white/40 text-purple-700 rounded-2xl font-medium text-sm tracking-wide hover:bg-white/60 hover:shadow-lg transition-all duration-300 border border-purple-200/50 font-['Home_Sans']",
                                "data-home": "",
                                span {
                                    "data-home": "",
                                    "Series"
                                }
                                svg {
                                    class: "w-3.5 h-3.5 ml-1.5 text-purple-400 group-hover:text-purple-600 group-hover:translate-x-0.5 transition-all",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M9 5l7 7-7 7",
                                        "data-home": "",
                                    }
                                }
                            }
                        }
                    }
            })}
        }
    }
}

fn statistics(data: &HomeData) -> Element {
    rsx! {
        div {
            class: "home-stats-slot order-4 desktop:order-none desktop:col-start-1 desktop:row-start-2 desktop:place-self-start desktop:self-center desktop:translate-x-16 desktop:-translate-y-4",
            "data-home": "",
            {glass("w-full max-w-[85vw] desktop:w-[130px] desktop:scale-95", false, false, rsx! {
                    div {
                        class: "grid grid-cols-2 gap-x-6 gap-y-3",
                        "data-home": "",
                        {stat_links(data)}
                    }
            })}
        }
    }
}

fn gallery() -> Element {
    rsx! {
        div {
            class: "order-8 desktop:order-none desktop:col-start-2 desktop:row-start-1 desktop:place-self-center desktop:self-start desktop:translate-y-4",
            "data-home": "",
            a {
                href: "https://iqwqi.win/gallery/",
                class: "block",
                "data-home": "",
                {glass("w-full max-w-[60vw] desktop:w-64 rounded-2xl", false, false, rsx! {
                        div {
                            class: "relative overflow-hidden rounded-2xl",
                            "data-home": "",
                            picture {
                                class: "block",
                                "data-home": "",
                                source {
                                    "type": "image/avif",
                                    "srcset": "/generated/site/gallery-cover-256.avif 256w, /generated/site/gallery-cover-480.avif 480w, /generated/site/gallery-cover-640.avif 640w",
                                    "sizes": "(min-width: 924px) 228px, (min-width: 768px) max(228px, calc(60vw - 42px)), max(228px, calc(60vw - 34px))",
                                    "data-home": "",
                                }
                                img {
                                    src: "/generated/site/gallery-cover-640.webp",
                                    "srcset": "/generated/site/gallery-cover-256.webp 256w, /generated/site/gallery-cover-480.webp 480w, /generated/site/gallery-cover-640.webp 640w",
                                    "sizes": "(min-width: 924px) 228px, (min-width: 768px) max(228px, calc(60vw - 42px)), max(228px, calc(60vw - 34px))",
                                    alt: "Photo gallery",
                                    class: "w-full h-32 object-cover rounded-2xl hover:scale-105 transition-transform duration-500",
                                    "loading": "lazy",
                                    "decoding": "async",
                                    "fetchpriority": "low",
                                    "data-home": "",
                                }
                            }
                            div {
                                class: "absolute inset-0 bg-gradient-to-t from-black/20 to-transparent rounded-2xl",
                                "data-home": "",
                            }
                        }
                })}
            }
        }
    }
}

fn tags(data: &HomeData) -> Element {
    rsx! {
        div {
            class: "home-tags-slot order-8 desktop:order-none desktop:col-start-1 desktop:row-start-3 desktop:place-self-start desktop:self-end desktop:translate-x-32 desktop:-translate-y-32",
            "data-home": "",
            {glass("w-full max-w-[92vw] desktop:max-w-xs desktop:scale-90", false, false, rsx! {
                    div {
                        class: "flex flex-col",
                        "data-home": "",
                        h3 {
                            class: "text-sm font-semibold text-gray-700 mb-3 flex items-center gap-2 font-['Cormorant_Garamond'] italic",
                            "data-home": "",
                            svg {
                                class: "w-4 h-4 text-blue-500 flex-shrink-0",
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
                            "Popular tags"
                        }
                        div {
                            class: "flex flex-wrap gap-1.5",
                            "data-home": "",
                            {tag_links(data)}
                        }
                    }
            })}
        }
    }
}

fn latest(data: &HomeData) -> Element {
    rsx! {
        div {
            class: "home-latest-slot order-9 desktop:order-none desktop:col-start-3 desktop:row-start-3 desktop:place-self-start desktop:self-start desktop:-translate-x-8 desktop:-translate-y-32",
            "data-home": "",
            {glass("w-full max-w-[92vw] desktop:w-56 desktop:max-w-xs desktop:scale-95", true, false, rsx! {
                    div {
                        class: "flex flex-col h-full",
                        "data-home": "",
                        div {
                            class: "flex items-center justify-between mb-4",
                            "data-home": "",
                            h3 {
                                class: "text-sm font-semibold text-gray-700 flex items-center gap-2 font-['Cormorant_Garamond'] italic",
                                "data-home": "",
                                svg {
                                    class: "w-4 h-4 text-purple-500 flex-shrink-0",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-home": "",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z",
                                        "data-home": "",
                                    }
                                }
                                "Latest post"
                            }
                            a {
                                href: "https://iqwqi.win/archives/",
                                class: "plain-action text-xs text-purple-600 font-['Home_Sans']",
                                "data-home": "",
                                span {
                                    class: "inline-block",
                                    "data-home": "",
                                    "Archives →"
                                }
                            }
                        }
                        {latest_link(data)}
                    }
            })}
        }
    }
}
