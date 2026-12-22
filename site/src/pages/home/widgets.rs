use crate::cards::glass;
use dioxus::prelude::*;

pub(super) fn clock() -> Element {
    rsx! {
        div {
            class: "home-clock-slot order-6 desktop:order-none desktop:col-start-3 desktop:row-start-1 desktop:place-self-end desktop:self-start desktop:-translate-x-64 desktop:translate-y-20",
            "data-home": "",
            {glass("w-full max-w-[70vw] desktop:w-auto desktop:scale-90", false, true, rsx! {
                    home-clock {
                        class: "clock-widget w-full h-full flex flex-col items-center justify-center relative",
                        "data-clock": "",
                        div {
                            class: "absolute inset-0 flex items-center justify-center pointer-events-none",
                            "data-clock": "",
                            div {
                                class: "w-24 h-24 md:w-28 md:h-28 rounded-full border border-white/20 opacity-50",
                                "data-clock": "",
                            }
                            div {
                                class: "absolute w-20 h-20 md:w-24 md:h-24 rounded-full border border-white/10 opacity-30",
                                "data-clock": "",
                            }
                        }
                        div {
                            class: "time-display relative flex items-baseline gap-1 z-10",
                            "data-clock": "",
                            span {
                                id: "clock-time",
                                class: "clock-digits",
                                "data-clock": "",
                                "00:00"
                            }
                            span {
                                id: "clock-seconds",
                                class: "clock-seconds",
                                "data-clock": "",
                                ":00"
                            }
                        }
                        div {
                            id: "clock-date",
                            class: "clock-date mt-2 md:mt-3 text-center px-2 z-10",
                            "data-clock": "",
                            "Loading…"
                        }
                        div {
                            class: "flex gap-1.5 mt-3 z-10",
                            "data-clock": "",
                            span {
                                class: "w-1.5 h-1.5 rounded-full bg-gradient-to-br from-purple-400 to-pink-400 opacity-80",
                                "data-clock": "",
                            }
                            span {
                                class: "w-1.5 h-1.5 rounded-full bg-gradient-to-br from-blue-400 to-cyan-400 opacity-60",
                                "data-clock": "",
                            }
                            span {
                                class: "w-1.5 h-1.5 rounded-full bg-gradient-to-br from-amber-400 to-orange-400 opacity-40",
                                "data-clock": "",
                            }
                        }
                    }
            })}
        }
    }
}

pub(super) fn calendar() -> Element {
    rsx! {
        div {
            class: "home-calendar-slot order-10 desktop:order-none desktop:col-start-3 desktop:row-start-2 desktop:place-self-end desktop:self-center desktop:-translate-x-24 desktop:translate-y-0",
            "data-home": "",
            {glass("w-full max-w-[90vw] desktop:w-auto desktop:scale-95", false, false, rsx! {
                    home-calendar {
                        class: "calendar-widget w-full h-full flex flex-col",
                        style: "position: relative; z-index: 50;",
                        div {
                            class: "calendar-header flex items-center justify-between mb-2 md:mb-3",
                            button {
                                id: "prev-month",
                                "type": "button",
                                "aria-label": "Previous month",
                                class: "plain-action p-1.5 rounded-lg flex-shrink-0",
                                style: "position: relative; z-index: 100; pointer-events: auto; cursor: pointer;",
                                svg {
                                    class: "w-3 h-3 md:w-4 md:h-4 text-gray-500 pointer-events-none",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M15 19l-7-7 7-7",
                                    }
                                }
                            }
                            a {
                                href: "/calendar/",
                                id: "calendar-month-year",
                                "aria-live": "polite",
                                class: "calendar-title text-xs md:text-sm font-semibold tracking-wide text-center flex-1 px-1", "Calendar"
                            }
                            button {
                                id: "next-month",
                                "type": "button",
                                "aria-label": "Next month",
                                class: "plain-action p-1.5 rounded-lg flex-shrink-0",
                                style: "position: relative; z-index: 100; pointer-events: auto; cursor: pointer;",
                                svg {
                                    class: "w-3 h-3 md:w-4 md:h-4 text-gray-500 pointer-events-none",
                                    "fill": "none",
                                    "stroke": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    path {
                                        "stroke-linecap": "round",
                                        "stroke-linejoin": "round",
                                        "stroke-width": "2",
                                        d: "M9 5l7 7-7 7",
                                    }
                                }
                            }
                        }
                        div {
                            class: "calendar-weekdays grid grid-cols-7 gap-0.5 md:gap-1 mb-1 md:mb-2",
                            div {
                                class: "calendar-weekday text-center text-[10px] md:text-xs font-medium py-0.5 font-['Cormorant_Garamond']", "M"
                            }
                            div {
                                class: "calendar-weekday text-center text-[10px] md:text-xs font-medium py-0.5 font-['Cormorant_Garamond']", "T"
                            }
                            div {
                                class: "calendar-weekday text-center text-[10px] md:text-xs font-medium py-0.5 font-['Cormorant_Garamond']", "W"
                            }
                            div {
                                class: "calendar-weekday text-center text-[10px] md:text-xs font-medium py-0.5 font-['Cormorant_Garamond']", "T"
                            }
                            div {
                                class: "calendar-weekday text-center text-[10px] md:text-xs font-medium py-0.5 font-['Cormorant_Garamond']", "F"
                            }
                            div {
                                class: "calendar-weekday text-center text-[10px] md:text-xs font-medium py-0.5 font-['Cormorant_Garamond']", "S"
                            }
                            div {
                                class: "calendar-weekday text-center text-[10px] md:text-xs font-medium py-0.5 font-['Cormorant_Garamond']", "S"
                            }
                        }
                        div {
                            id: "calendar-days",
                            class: "calendar-days grid grid-cols-7 gap-0.5 md:gap-1 flex-1",
                            "data-pending": "",
                            style: "--calendar-weeks:5",
                        }
                    }
            })}
        }
    }
}

pub(super) fn music() -> Element {
    // Reserve the player's readout and allow seeking without fetching the track.
    let seconds = 223;
    let length = format!("{}:{:02}", seconds / 60, seconds % 60);
    rsx! {
        div {
            class: "home-player-slot order-3 desktop:order-none desktop:col-start-2 desktop:row-start-3 desktop:place-self-start desktop:self-center desktop:translate-x-0 desktop:-translate-y-8",
            style: "position: relative; z-index: 50;",
            "data-home": "",
            {glass("w-full max-w-[95vw] desktop:max-w-md desktop:scale-95", false, false, rsx! {
                    div {
                        class: "music-bar w-full h-full flex items-center gap-2 md:gap-3 px-1",
                        style: "position: relative; z-index: 200; pointer-events: auto;",
                        "data-music": "",
                        button {
                            id: "play-btn",
                            "type": "button",
                            "aria-label": "Play music",
                            title: "Play music",
                            "aria-pressed": "false",
                            "aria-busy": "false",
                            class: "play-btn flex-shrink-0 w-10 h-10 md:w-11 md:h-11 rounded-full flex items-center justify-center",
                            style: "position: relative; z-index: 9999; pointer-events: auto; cursor: pointer;",
                            "data-music": "",
                            svg {
                                id: "play-icon",
                                class: "w-5 h-5 text-white ml-0.5",
                                "fill": "currentColor",
                                "viewBox": "0 0 24 24",
                                "data-music": "",
                                path {
                                    d: "M8 5v14l11-7z",
                                    "data-music": "",
                                }
                            }
                            svg {
                                id: "pause-icon",
                                class: "w-5 h-5 text-white hidden",
                                "fill": "currentColor",
                                "viewBox": "0 0 24 24",
                                "data-music": "",
                                path {
                                    d: "M6 19h4V5H6v14zm8-14v14h4V5h-4z",
                                    "data-music": "",
                                }
                            }
                        }
                        div {
                            class: "flex-[5] min-w-0 flex flex-col justify-center gap-1.5 md:gap-2",
                            "data-music": "",
                            div {
                                class: "flex items-center justify-between min-w-0 gap-1 md:gap-2",
                                "data-music": "",
                                div {
                                    class: "flex items-center gap-2 min-w-0 overflow-hidden flex-1",
                                    "data-music": "",
                                    div {
                                        id: "playing-indicator",
                                        class: "flex gap-0.5 items-end h-3 opacity-0 transition-opacity flex-shrink-0",
                                        "data-music": "",
                                        span {
                                            class: "w-0.5 bg-gradient-to-t from-purple-500 to-pink-400 rounded-full animate-bar-1",
                                            "data-music": "",
                                        }
                                        span {
                                            class: "w-0.5 bg-gradient-to-t from-purple-500 to-pink-400 rounded-full animate-bar-2",
                                            "data-music": "",
                                        }
                                        span {
                                            class: "w-0.5 bg-gradient-to-t from-purple-500 to-pink-400 rounded-full animate-bar-3",
                                            "data-music": "",
                                        }
                                    }
                                    div {
                                        class: "track-scroll-container overflow-hidden flex-1",
                                        "data-music": "",
                                        div {
                                            class: "track-scroll-content",
                                            "data-music": "",
                                            span {
                                                class: "track-label",
                                                "data-music": "",
                                                span {
                                                    class: "track-name text-xs md:text-base font-semibold",
                                                    "data-music": "",
                                                    "world.execute(me)"
                                                }
                                                span {
                                                    class: "text-gray-400/50 mx-1",
                                                    "data-music": "",
                                                    "·"
                                                }
                                                span {
                                                    class: "artist-name text-[10px] md:text-sm",
                                                    "data-music": "",
                                                    "Neuro"
                                                }
                                            }
                                            span {
                                                class: "track-label",
                                                "aria-hidden": "true",
                                                "data-music": "",
                                                span {
                                                    class: "track-name text-xs md:text-base font-semibold",
                                                    "data-music": "",
                                                    "world.execute(me)"
                                                }
                                                span {
                                                    class: "text-gray-400/50 mx-1",
                                                    "data-music": "",
                                                    "·"
                                                }
                                                span {
                                                    class: "artist-name text-[10px] md:text-sm",
                                                    "data-music": "",
                                                    "Neuro"
                                                }
                                            }
                                        }
                                    }
                                }
                                span {
                                    id: "time-display",
                                    class: "time-display text-[10px] md:text-sm font-mono flex-shrink-0",
                                    "data-music": "",
                                    "0:00 / {length}"
                                }
                            }
                            div {
                                class: "progress-wrapper relative h-5 flex items-center cursor-pointer",
                                id: "progress-container",
                                style: "pointer-events: auto; z-index: 101;",
                                "data-music": "",
                                div {
                                    class: "progress-track w-full h-1.5 md:h-2 rounded-full overflow-hidden",
                                    "data-music": "",
                                    div {
                                        id: "progress-fill",
                                        class: "progress-fill h-full rounded-full",
                                        style: "width: 0%",
                                        "data-music": "",
                                    }
                                }
                                div {
                                    id: "progress-thumb",
                                    class: "progress-thumb absolute w-3 h-3 md:w-3.5 md:h-3.5 rounded-full shadow-md",
                                    style: "left: 0%",
                                    "data-music": "",
                                }
                                input {
                                    id: "track-position",
                                    "type": "range",
                                    "min": "0",
                                    "max": "{seconds}",
                                    "value": "0",
                                    "step": "1",
                                    "disabled": "true",
                                    "aria-label": "Track position",
                                    "data-music": "",
                                }
                            }
                        }
                        div {
                            class: "flex items-center gap-1 flex-shrink-0",
                            "data-music": "",
                            button {
                                id: "volume-btn",
                                "type": "button",
                                class: "plain-action p-1 rounded-full",
                                title: "Mute",
                                "data-music": "",
                                svg {
                                    id: "volume-on-icon",
                                    class: "w-4 h-4 text-gray-500",
                                    "fill": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-music": "",
                                    path {
                                        d: "M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM14 3.23v2.06c2.89.86 5 3.54 5 6.71s-2.11 5.85-5 6.71v2.06c4.01-.91 7-4.49 7-8.77s-2.99-7.86-7-8.77z",
                                        "data-music": "",
                                    }
                                }
                                svg {
                                    id: "volume-off-icon",
                                    class: "w-4 h-4 text-gray-500 hidden",
                                    "fill": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-music": "",
                                    path {
                                        d: "M16.5 12c0-1.77-1.02-3.29-2.5-4.03v2.21l2.45 2.45c.03-.2.05-.41.05-.63zm2.5 0c0 .94-.2 1.82-.54 2.64l1.51 1.51C20.63 14.91 21 13.5 21 12c0-4.28-2.99-7.86-7-8.77v2.06c2.89.86 5 3.54 5 6.71zM4.27 3L3 4.27 7.73 9H3v6h4l5 5v-6.73l4.25 4.25c-.67.52-1.42.93-2.25 1.18v2.06c1.38-.31 2.63-.95 3.69-1.81L19.73 21 21 19.73 4.27 3zM12 4L9.91 6.09 12 8.18V4z",
                                        "data-music": "",
                                    }
                                }
                            }
                            button {
                                id: "prev-btn",
                                "type": "button",
                                "aria-label": "Restart track",
                                class: "plain-action p-1 rounded-full",
                                "data-music": "",
                                svg {
                                    class: "w-4 h-4 text-gray-500",
                                    "fill": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-music": "",
                                    path {
                                        d: "M6 6h2v12H6zm3.5 6l8.5 6V6z",
                                        "data-music": "",
                                    }
                                }
                            }
                            button {
                                id: "next-btn",
                                "type": "button",
                                "aria-label": "Restart track",
                                class: "plain-action p-1 rounded-full",
                                "data-music": "",
                                svg {
                                    class: "w-4 h-4 text-gray-500",
                                    "fill": "currentColor",
                                    "viewBox": "0 0 24 24",
                                    "data-music": "",
                                    path {
                                        d: "M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z",
                                        "data-music": "",
                                    }
                                }
                            }
                        }
                    }
                    audio {
                        id: "audio-player",
                        controls: true,
                        "preload": "none",
                        "data-music-cache": "idle",
                        class: "hidden",
                        "crossorigin": "anonymous",
                        "playsinline": "true",
                        "data-music": "",
                        source {
                            src: "/music/world.execute(me);[Neuro].mp3?v=e2b3de65066e",
                            "type": "audio/mpeg",
                            "data-music": "",
                        }
                        source {
                            src: "/music/world.execute(me);[Neuro].aac?v=c1872a1531e4",
                            "type": "audio/aac",
                            "data-music": "",
                        }
                        "Your browser does not support the audio element."
                    }
            })}
        }
    }
}
