use dioxus::prelude::*;

// Keep the preload scanner and both picture formats on the same candidate.
// The 20rem desktop sphere is scaled to 80% between 924px and 1360px.
pub(super) const SIZES: &str =
    "(min-width: 1360px) 20rem, (min-width: 768px) 16rem, (min-width: 640px) 13rem, 11rem";
pub(super) const AVIF: &str = concat!(
    "/generated/site/portrait-smile-192.avif 192w, /generated/site/portrait-smile-352.avif 352w, ",
    "/generated/site/portrait-smile-528.avif 528w, /generated/site/portrait-smile.avif 640w"
);

pub(super) fn portrait() -> Element {
    rsx! {
        div {
            class: "home-portrait-slot order-2 desktop:order-none desktop:col-start-2 desktop:row-start-2 desktop:place-self-center flex justify-center items-center",
            "data-home": "",
            div {
                class: "relative w-[280px] h-[280px] sm:w-[320px] sm:h-[320px] md:w-[380px] md:h-[380px] desktop:w-[500px] desktop:h-[500px] flex items-center justify-center",
                "data-home": "",
                div {
                    class: "absolute w-[250px] h-[250px] sm:w-[280px] sm:h-[280px] md:w-[340px] md:h-[340px] desktop:w-[440px] desktop:h-[440px] rounded-full bg-white/30 backdrop-blur-xl border border-white/60",
                    style: "box-shadow: 0 30px 60px -20px rgba(0, 0, 0, 0.15), 0 50px 100px -30px rgba(0, 0, 0, 0.1), 0 80px 140px -40px rgba(0, 0, 0, 0.08), inset 0 1px 1px 0 rgba(255, 255, 255, 0.7);",
                    "data-home": "",
                }
                div {
                    class: "absolute w-44 h-44 sm:w-52 sm:h-52 md:w-64 md:h-64 desktop:w-80 desktop:h-80 rounded-full z-10 breathing-sphere",
                    "data-home": "",
                    character-portrait {
                        class: "portrait",
                        "data-expression": "Smile",
                        "data-portrait": "",
                        div {
                            class: "portrait-ambient",
                            "aria-hidden": "true",
                            "data-portrait": "",
                        }
                        picture {
                            "data-portrait": "",
                            source {
                                "type": "image/avif",
                                "srcset": AVIF,
                                "sizes": SIZES,
                                "data-portrait": "",
                            }
                            img {
                                class: "portrait-image is-visible",
                                src: "/generated/site/portrait-smile.webp",
                                "srcset": AVIF.replace(".avif", ".webp"),
                                "sizes": SIZES,
                                "width": "760",
                                "height": "760",
                                alt: "QwQBiG's character",
                                "decoding": "async",
                                "fetchpriority": "high",
                                "draggable": "false",
                                "data-portrait": "",
                            }
                        }
                        picture {
                            "data-portrait": "",
                            source {
                                "type": "image/avif",
                                "data-portrait": "",
                            }
                            img {
                                class: "portrait-image",
                                "width": "760",
                                "height": "760",
                                alt: "",
                                "decoding": "async",
                                "draggable": "false",
                                "data-portrait": "",
                            }
                        }
                        button {
                            "type": "button",
                            class: "portrait-expression-button",
                            title: "Change expression",
                            "aria-label": "Current expression: Smile. Change expression",
                            "aria-busy": "false",
                            "data-portrait": "",
                            span {
                                class: "portrait-expression-hint",
                                "aria-hidden": "true",
                                "data-portrait": "",
                                "Tap to change"
                            }
                        }
                        span {
                            class: "portrait-status sr-only",
                            "aria-live": "polite",
                            "aria-atomic": "true",
                            "data-portrait": "",
                            "Current expression: Smile"
                        }
                    }
                }
                div {
                    id: "interactiveRing",
                    class: "absolute w-[270px] h-[270px] sm:w-[300px] sm:h-[300px] md:w-[380px] md:h-[380px] desktop:w-[480px] desktop:h-[480px] floating-ring cursor-pointer",
                    style: "perspective: 1000px; transform-style: preserve-3d;",
                    "data-home": "",
                    // Rotating the SVG itself makes the browser reshape the text path every frame.
                    div {
                        class: "w-full h-full ring-text-rotate",
                        "data-home": "",
                        svg {
                            "viewBox": "0 0 300 300",
                            class: "w-full h-full",
                            "data-home": "",
                            defs {
                                "data-home": "",
                                path {
                                    id: "textCircle",
                                    d: "M 150, 150 m -110, 0 a 110,110 0 1,1 220,0 a 110,110 0 1,1 -220,0",
                                    "fill": "none",
                                    "data-home": "",
                                }
                                linearGradient {
                                    id: "textGradient",
                                    "x1": "0%",
                                    "y1": "0%",
                                    "x2": "100%",
                                    "y2": "100%",
                                    "data-home": "",
                                    stop {
                                        "offset": "0%",
                                        style: "stop-color:#8b5cf6;stop-opacity:1",
                                        "data-home": "",
                                    }
                                    stop {
                                        "offset": "50%",
                                        style: "stop-color:#ec4899;stop-opacity:1",
                                        "data-home": "",
                                    }
                                    stop {
                                        "offset": "100%",
                                        style: "stop-color:#8b5cf6;stop-opacity:1",
                                        "data-home": "",
                                    }
                                }
                                filter {
                                    id: "glow",
                                    "data-home": "",
                                    feGaussianBlur {
                                        "stdDeviation": "2",
                                        "result": "coloredBlur",
                                        "data-home": "",
                                    }
                                    feMerge {
                                        "data-home": "",
                                        feMergeNode {
                                            "in": "coloredBlur",
                                            "data-home": "",
                                        }
                                        feMergeNode {
                                            "in": "SourceGraphic",
                                            "data-home": "",
                                        }
                                    }
                                }
                            }
                            text {
                                class: "text-[11px] md:text-[12px] font-medium tracking-[0.12em] font-['Cormorant_Garamond'] italic",
                                "fill": "url(#textGradient)",
                                style: "filter: drop-shadow(0 1px 2px rgba(139, 92, 246, 0.3));",
                                "data-home": "",
                                textPath {
                                    href: "#textCircle",
                                    "startOffset": "15%",
                                    "data-home": "",
                                    "iqwqi • cs learner • code lover • embedded explorer • dreamer • creator • iqwqi • cs learner • code lover • embedded explorer • dreamer • creator •"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
