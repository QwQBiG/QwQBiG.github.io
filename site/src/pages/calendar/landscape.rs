//! Seasonal colors live on the SVG in calendar.css. The drawing is shared
//! across all twelve months, including the single reusable pine silhouette.
use dioxus::prelude::*;

const TREES: [(u16, u16, f64); 17] = [
    (1, 215, 1.05),
    (12, 211, 0.63),
    (22, 217, 0.92),
    (33, 208, 0.56),
    (44, 209, 0.69),
    (50, 205, 0.37),
    (59, 207, 0.45),
    (72, 210, 0.33),
    (83, 211, 0.25),
    (281, 198, 0.27),
    (295, 195, 0.43),
    (307, 196, 0.61),
    (317, 191, 0.38),
    (326, 189, 0.75),
    (338, 188, 0.64),
    (349, 186, 1.0),
    (360, 189, 0.84),
];

pub(super) fn scene() -> Element {
    rsx! {
        svg { "viewBox": "0 0 360 230", "width": "360", "height": "230", "aria-hidden": "true",
            defs {
                radialGradient { id: "cal-halo",
                    stop { "stop-color": "#fffdf0", "stop-opacity": ".99" }
                    stop { offset: ".45", "stop-color": "var(--glow)", "stop-opacity": ".75" }
                    stop { offset: "1", "stop-color": "var(--glow)", "stop-opacity": "0" }
                }
                linearGradient { id: "cal-far", "x2": "0", "y2": "1",
                    stop { "stop-color": "var(--peak)" }
                    stop { offset: "1", "stop-color": "var(--haze)" }
                }
                linearGradient { id: "cal-water", "x1": ".5", "y1": "0", "x2": ".5", "y2": "1",
                    stop { "stop-color": "var(--haze)" }
                    stop { offset: "1", "stop-color": "var(--lake)" }
                }
                linearGradient { id: "cal-near", "x1": ".1", "y1": "1", "x2": ".86", "y2": ".1",
                    stop { "stop-color": "var(--shore)" }
                    stop { offset: "1", "stop-color": "var(--peak)" }
                }
                path { id: "cal-tree", d: "M0 0v-10l-13 3 7-8-5 1 7-9-5 1 6-9-4 1 5-8-3 1 5-17 5 17-3-1 5 9-4-2 7 10-5-1 6 8-4-1 6 8-11-3V0Z" }
            }
            ellipse { "cx": "225", "cy": "96", "rx": "134", "ry": "98", "fill": "url(#cal-halo)" }
            circle { "cx": "225", "cy": "90", "r": "29", "fill": "#fffbed" }
            g { "fill": "none", "stroke": "#fff", "stroke-linecap": "round", "opacity": ".72",
                path { d: "M150 80h52m5 0h16m26 8h37m-13 4h35M58 67h40m6 0h11" }
                path { d: "M15 86h61m156 12h44", "stroke-width": "2.5" }
            }
            path { d: "M0 99 25 85 56 104 82 90 112 106 136 104 160 115 187 111 206 116 229 105 251 111 282 83 293 88 323 70 360 84V168H0Z", "fill": "url(#cal-far)", "opacity": ".55" }
            path { d: "M0 81 22 91 40 82 55 87 88 64 111 87 125 88 148 106 161 104 177 116 203 123 234 114 247 118 275 102 301 107 334 87 360 72V169H0Z", "fill": "url(#cal-far)" }
            path { d: "m55 87 33-23 23 23 14 1 23 18-32-13-8 2-21-18 3 10-11-7-11 9-1-5-16 10Z", "fill": "#fff", "opacity": "var(--snow)" }
            path { d: "M0 94q19 0 53 15t81 20q22 0 64 13H0zm360-8q-20 4-51 22t-56 20q-12 1-48 15h155Z", "fill": "var(--ridge)", "opacity": ".58" }
            path { d: "M0 138q56-11 129-3t136-2q39-6 95-5v102H0Z", "fill": "url(#cal-water)" }
            path { d: "M0 105q22 5 50 17c23 10 80 11 108 24H0zm360-5c-50 9-45 22-116 34l-18 4h134Z", "fill": "var(--ridge)" }
            path { d: "M0 131c40 1 47 11 115 21H0zm360-4q-31 1-85 22h85Z", "fill": "var(--shore)", "opacity": ".68" }
            path { d: "m193 137 61-1-25 4 13 2-35 1 23 2-29 2 24 2 21 1-35 2 15 2-6 2-17 1 33 2-9 3-17 2 32 3-12 2-10 2 30 3-44-1 12-5-21-2 17-5-18-1 13-7-23-2 21-5-18-2 31-4Z", "fill": "#fffaeb", "opacity": ".75" }
            g { "fill": "none", "stroke": "#fff", "stroke-linecap": "round", "opacity": ".82",
                path { d: "M42 154h77m9-7h32m94-5h34m-2 9h30M94 178h36m-8 6h73m8 0h9m-51 9h64m9 0h16m-152 7h41m9 0h15m59 10h29M170 154h14m46 3h48m-145 6h13m-54-3h16" }
                path { d: "M194 141h32m-18 9h33m-32 10h17m-11 8h20m-20 9h34", "stroke-width": "2" }
            }
            g { "transform": "translate(155 166)",
                path { d: "m-13 1 26-1-5 4H-9Z", "fill": "var(--pine)" }
                path { d: "M0-30-11-1 0-3Z", "fill": "#fff" }
                path { d: "M2-24 11-3 2-2Z", "fill": "#fff3dd" }
                path { d: "M-12 7h27m-21 3H7m-12 3h7", "stroke": "#fff", "opacity": ".8" }
            }
            path { d: "M360 160c-33 10-69 9-91 24-26 18-47 14-71 28l162 18Z", "fill": "url(#cal-near)" }
            path { d: "M0 169q49 8 80 24t73 17l66 20H0Z", "fill": "var(--shore)", "opacity": ".72" }
            g { "fill": "var(--pine)",
                for (x, y, scale) in TREES {
                    r#use { href: "#cal-tree", "transform": "translate({x} {y}) scale({scale})" }
                }
                path { d: "M0 194q52 0 95 14c58 18 123 2 157-8 61-18 73-9 108-24v54H0Z" }
            }
            path { d: "M0 205q43-8 126 11t198-15l36-8v37H0Z", "fill": "var(--ridge)", "opacity": ".48" }
            path { d: "M0 213q63-11 124 7c42 13 78 0 127-7s71-3 109-18v35H0Z", "fill": "#fff", "opacity": "var(--snow)" }
            g { "stroke": "var(--pine)", "stroke-width": "1.45", "stroke-linecap": "round", "fill": "none",
                path { d: "M116 50q5-1 8 3 2-5 8-6m3-9q4 0 7 3 2-4 6-5m-3 20q4 0 6 3 1-4 5-5" }
            }
        }
    }
}
