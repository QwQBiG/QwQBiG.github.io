//! Tiny Greenhouse illustrations. Only the foliage sways, so the pot and the
//! optional moonlight stay outside the animated group, even in the album.
use crate::core::SPECIES;
use std::fmt::Write;

pub fn visitor(index: usize) -> &'static str {
    const VISITORS: [&str; 4] = [
        include_str!("art/snail.svg"),
        include_str!("art/moth.svg"),
        include_str!("art/ladybird.svg"),
        include_str!("art/cat.svg"),
    ];
    VISITORS[index].trim_end()
}

// Only these fixed names and coordinates can enter SVG markup.
pub fn plant(kind: usize, leaves: u8, moon: bool, mini: bool) -> String {
    let kind = if kind < SPECIES.len() { kind } else { 0 };
    let growth = match leaves {
        2 => "0.820",
        3 => "0.865",
        5 => "0.955",
        6 => "1.000",
        _ => "0.910", // Four leaves, including empty slots on the windowsill.
    };
    let species = SPECIES[kind];
    let variant = if moon { "Moonlit" } else { "Morning green" };
    let mut svg = String::with_capacity(if kind == 5 { 16384 } else { 8192 });
    write!(svg, r#"<svg xmlns="http://www.w3.org/2000/svg" class="plant-art" viewBox="0 0 300 320" width="300" height="320" role="img" aria-label="{species} · {variant}" data-species="{kind}">"#).unwrap();
    write!(svg, r#"<title>{species} · {variant}</title><desc>A potted plant drawn from the calendar seed for this date.</desc>"#).unwrap();
    if moon {
        svg.push_str(
            r##"<ellipse cx="150" cy="159" rx="92" ry="105" fill="#d8d0e9" opacity=".18"/>"##,
        );
    }
    let drawing = Drawing { moon, mini };
    drawing.pot(&mut svg, kind == 4 || moon);
    write!(svg, r#"<g class="plant-sway" style="transform-origin:150px 228px"><g transform="translate(150 228) scale({growth}) translate(-150 -228)">"#).unwrap();
    match kind {
        1 => drawing.clover(&mut svg),
        2 => drawing.cactus(&mut svg),
        3 => drawing.sunflower(&mut svg),
        4 => drawing.lily(&mut svg),
        5 => drawing.mimosa(&mut svg),
        _ => drawing.mint(&mut svg),
    }
    svg.push_str("</g></g>");
    if moon {
        svg.push_str(r#"<g class="plant-sparkles" aria-hidden="true">"#);
        for (x, y, radius) in [(76, 108, 5), (225, 173, 4), (209, 74, 3)] {
            let (top, right, bottom, left) = (y - radius, x + radius, y + radius, x - radius);
            write!(svg, r##"<path d="M{x} {top}Q{x} {y} {right} {y}Q{x} {y} {x} {bottom}Q{x} {y} {left} {y}Q{x} {y} {x} {top}Z" fill="#d6b56b"/>"##).unwrap();
        }
        svg.push_str("</g>");
    }
    svg.push_str("</svg>");
    svg
}

fn face(svg: &mut String, transform: &str, sleepy: bool) {
    write!(svg, r##"<g transform="{transform}" fill="none" stroke="#634b3b" stroke-width="2.4" stroke-linecap="round">"##).unwrap();
    svg.push_str(if sleepy {
        r#"<path d="M-12-1q3 4 6 0m12 0q3 4 6 0"/>"#
    } else {
        r#"<path d="M-9-2v3m18-3v3"/>"#
    });
    svg.push_str(r##"<path d="M-3 5q3 3 6 0" stroke-width="1.7"/><g fill="#df9e94" stroke="none" opacity=".7"><ellipse cx="-15" cy="5" rx="4" ry="2.2"/><ellipse cx="15" cy="5" rx="4" ry="2.2"/></g></g>"##);
}

struct Drawing {
    moon: bool,
    mini: bool,
}

impl Drawing {
    fn color(&self, green: &'static str, moonlit: &'static str) -> &'static str {
        if self.moon { moonlit } else { green }
    }

    fn dark(&self) -> &'static str {
        self.color("#3d6c48", "#638a78")
    }
    fn green(&self) -> &'static str {
        self.color("#6d9756", "#91b59c")
    }
    fn light(&self) -> &'static str {
        self.color("#acc47b", "#d8dfaa")
    }
    fn vein(&self) -> &'static str {
        self.color("#e5e8b2", "#f6f3d3")
    }
    fn center(&self) -> &'static str {
        self.color("#e8c774", "#efdfab")
    }
    fn ink(&self) -> &'static str {
        self.color("#355e40", "#527362")
    }

    fn pot(&self, svg: &mut String, sleepy: bool) {
        let base = self.color("#a76b49", "#9b8aa8");
        let saucer = self.color("#d2a078", "#c8b9cc");
        let shadow = self.color("#956342", "#89798f");
        let clay = self.color("#c68b64", "#c5b5ce");
        let edge = self.color("#9b6446", "#938099");
        let front = self.color("#dba67e", "#ddcfdf");
        let shade = self.color("#885135", "#7e6c8b");
        let shine = self.color("#ffe8bd", "#f5eaf5");
        let lip = self.color("#bd7f57", "#b3a2bc");
        let rim = self.color("#e3b68b", "#e3d5e4");
        let outline = self.color("#b37a52", "#a18ca7");
        let highlight = self.color("#fae0b8", "#f4e8f2");
        let soil = self.color("#5b4732", "#65543f");

        svg.push_str(r##"<g class="plant-pot"><ellipse cx="150" cy="291" rx="67" ry="11" fill="#203c2b" opacity=".1"/><ellipse cx="150" cy="288" rx="53" ry="5" fill="#283c2a" opacity=".15"/>"##);
        write!(svg, r#"<ellipse cx="150" cy="282" rx="58" ry="11" fill="{base}"/><ellipse cx="150" cy="279" rx="58" ry="9" fill="{saucer}"/><ellipse cx="150" cy="278" rx="45" ry="5" fill="{shadow}" opacity=".43"/>"#).unwrap();
        write!(svg, r#"<path d="M103 231H197L188 271Q186 283 173 285H127Q114 283 112 271Z" fill="{clay}" stroke="{edge}" stroke-width="1.2" stroke-linejoin="round"/>"#).unwrap();
        write!(svg, r#"<path d="M108 238H191L183 269Q180 279 168 280H131Q120 279 118 268Z" fill="{front}" opacity=".75"/>"#).unwrap();
        write!(svg, r#"<path d="M179 237H195L187 271Q184 282 171 284H165Q177 271 179 237Z" fill="{shade}" opacity=".25"/>"#).unwrap();
        write!(svg, r#"<path d="M114 240 121 266Q123 273 130 275" fill="none" stroke="{shine}" stroke-width="6" stroke-linecap="round" opacity=".56"/>"#).unwrap();
        write!(svg, r#"<path d="M128 278Q151 284 174 277" fill="none" stroke="{lip}" stroke-width="1.6" opacity=".7"/>"#).unwrap();
        if !self.mini {
            svg.push_str(r##"<g fill="#fff0c9" opacity=".23"><circle cx="136" cy="242" r=".8"/><circle cx="165" cy="248" r=".7"/><circle cx="176" cy="256" r=".9"/><circle cx="132" cy="267" r=".9"/><circle cx="160" cy="272" r=".7"/></g>"##);
        }
        write!(svg, r#"<ellipse cx="150" cy="231" rx="52" ry="13" fill="{rim}" stroke="{outline}" stroke-width="1.2"/>"#).unwrap();
        write!(svg, r#"<path d="M101 231Q150 213 199 231" fill="none" stroke="{highlight}" stroke-width="2.2" stroke-linecap="round"/>"#).unwrap();
        write!(
            svg,
            r#"<ellipse cx="150" cy="229" rx="44" ry="8" fill="{soil}"/>"#
        )
        .unwrap();
        svg.push_str(r##"<path d="M108 230Q150 214 192 230Q154 220 108 230Z" fill="#30291d" opacity=".38"/><g fill="#a0875b" opacity=".6"><circle cx="124" cy="229" r="1.2"/><circle cx="171" cy="228" r="1.1"/><circle cx="140" cy="225" r=".8"/><circle cx="160" cy="233" r="1"/></g>"##);
        face(svg, "translate(150 256) scale(0.72)", sleepy);
        write!(svg, r#"<path d="M101 233Q150 249 199 233" fill="none" stroke="{rim}" stroke-width="4" stroke-linecap="round"/></g>"#).unwrap();
    }

    fn stem(&self, svg: &mut String, d: &str, width: &str) {
        let stroke = self.color("#486b41", "#648a7a");
        write!(svg, r#"<path d="{d}" fill="none" stroke="{stroke}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>"#).unwrap();
    }

    fn leaf(&self, svg: &mut String, transform: &str, fill: &str) {
        let (ink, light, vein) = (self.ink(), self.light(), self.vein());
        write!(svg, r#"<g transform="{transform}"><path d="M0 0C-8-19-26-23-37-12C-36 3-17 10 0 0Z" fill="{fill}" stroke="{ink}" stroke-width=".9"/>"#).unwrap();
        write!(
            svg,
            r#"<path d="M-2-2C-13-17-25-20-34-12C-24-14-12-5-2-2Z" fill="{light}" opacity=".46"/>"#
        )
        .unwrap();
        svg.push_str(
            r##"<path d="M-1 0C-12 6-27 5-34-5C-21 0-11-1-1 0Z" fill="#1d4936" opacity=".2"/>"##,
        );
        write!(svg, r#"<path d="M-3-1Q-18-9-32-11" fill="none" stroke="{vein}" stroke-opacity=".58" stroke-width=".85" stroke-linecap="round"/>"#).unwrap();
        if !self.mini {
            write!(svg, r#"<path d="M-15-6L-19-15M-23-9L-30-4" fill="none" stroke="{vein}" stroke-opacity=".28" stroke-width=".65" stroke-linecap="round"/>"#).unwrap();
        }
        svg.push_str("</g>");
    }

    fn mint(&self, svg: &mut String) {
        self.stem(svg, "M150 229C144 190 156 147 151 95", "3");
        for (transform, fill) in [
            (
                "translate(149 204) rotate(-8) scale(1.08 1.08)",
                self.dark(),
            ),
            (
                "translate(150 186) rotate(4) scale(-1.05 1.05)",
                self.green(),
            ),
            (
                "translate(151 167) rotate(3) scale(0.96 0.96)",
                self.green(),
            ),
            (
                "translate(152 147) rotate(-8) scale(-0.96 0.96)",
                self.light(),
            ),
            (
                "translate(152 128) rotate(12) scale(0.75 0.75)",
                self.light(),
            ),
            (
                "translate(151 108) rotate(-15) scale(-0.63 0.63)",
                self.green(),
            ),
            (
                "translate(151 97) rotate(52) scale(0.49 0.49)",
                self.light(),
            ),
        ] {
            self.leaf(svg, transform, fill);
        }
    }

    fn clover(&self, svg: &mut String) {
        let (ink, vein) = (self.ink(), self.vein());
        self.stem(
            svg,
            "M149 229Q144 190 110 151M150 229Q159 166 160 111M151 229Q178 189 200 159",
            "2.7",
        );
        for (transform, fill) in [
            ("translate(110 151) scale(0.83)", self.dark()),
            ("translate(160 111) scale(1)", self.light()),
            ("translate(200 159) scale(0.8)", self.green()),
        ] {
            write!(svg, r#"<g transform="{transform}">"#).unwrap();
            for angle in [0, 120, 240] {
                write!(svg, r#"<g transform="rotate({angle})"><path d="M0 2C-19-1-27-20-15-27C-7-32-1-26 0-21C4-31 14-30 20-23C30-10 16 1 0 2Z" fill="{fill}" stroke="{ink}" stroke-width="1.5"/>"#).unwrap();
                if !self.mini {
                    write!(svg, r#"<path d="M0-2 0-19" stroke="{vein}" stroke-width="1" stroke-opacity=".42"/>"#).unwrap();
                }
                svg.push_str("</g>");
            }
            svg.push_str("</g>");
        }
    }

    fn cactus(&self, svg: &mut String) {
        let (dark, leaf, ink, light) = (self.dark(), self.green(), self.ink(), self.light());
        write!(svg, r#"<path d="M134 191H108Q78 191 78 161V145Q78 132 91 132Q104 132 104 145V159Q104 169 115 169H134Z" fill="{dark}" stroke="{ink}" stroke-width="1.8"/>"#).unwrap();
        write!(svg, r#"<path d="M170 164H187Q217 164 217 134V119Q217 106 204 106Q191 106 191 119V132Q191 141 180 141H170Z" fill="{leaf}" stroke="{ink}" stroke-width="1.8"/>"#).unwrap();
        write!(svg, r#"<rect x="127" y="80" width="47" height="151" rx="23.5" fill="{leaf}" stroke="{ink}" stroke-width="1.2"/>"#).unwrap();
        svg.push_str(r##"<path d="M153 81Q175 83 174 108V224H162Q166 148 153 81Z" fill="#2e5942" opacity=".28"/>"##);
        write!(svg, r#"<path d="M143 89Q132 107 136 181" fill="none" stroke="{light}" stroke-width="7" stroke-opacity=".53" stroke-linecap="round"/>"#).unwrap();
        write!(svg, r#"<path d="M143 91Q138 142 140 218M158 91Q165 146 160 220" fill="none" stroke="{light}" stroke-width="1.5" stroke-opacity=".62"/>"#).unwrap();
        if !self.mini {
            let vein = self.vein();
            for y in (112..216).step_by(22) {
                let right = y + 5;
                write!(svg, r#"<path d="M128 {y}l-4-3m5 6-5 2M173 {right}l5-2m-5 5 4 3" fill="none" stroke="{vein}" stroke-width="1" stroke-linecap="round"/>"#).unwrap();
            }
            write!(svg, r#"<path d="M86 147h9m-4-4v8M199 120h9m-4-4v8" stroke="{vein}" stroke-width="1" stroke-opacity=".7"/>"#).unwrap();
        }
        face(svg, "translate(151 136) scale(0.7)", false);
        let top = self.color("#e8acb6", "#ddd5eb");
        let side = self.color("#f3c7cc", "#eee6f2");
        let center = self.center();
        write!(svg, r#"<g transform="translate(151 81)"><ellipse cy="-7" rx="5" ry="8" fill="{top}"/><ellipse cx="-6" cy="-2" rx="7" ry="4" fill="{side}"/><ellipse cx="6" cy="-2" rx="7" ry="4" fill="{side}"/><circle r="3" fill="{center}"/></g>"#).unwrap();
    }

    fn sunflower(&self, svg: &mut String) {
        self.stem(svg, "M151 229C153 188 145 145 150 102", "4");
        self.leaf(
            svg,
            "translate(150 190) rotate(-12) scale(1.37 1.37)",
            self.dark(),
        );
        self.leaf(
            svg,
            "translate(150 165) rotate(-2) scale(-1.24 1.24)",
            self.green(),
        );
        let petals = [
            self.color("#e4c579", "#e5e4bb"),
            self.color("#d9a249", "#e0d6a2"),
        ];
        for i in 0..12 {
            let fill = petals[i % 2];
            let angle = i * 30;
            write!(svg, r#"<ellipse cx="150" cy="69" rx="9.5" ry="20" fill="{fill}" transform="rotate({angle} 150 100)"/>"#).unwrap();
        }
        let center = self.center();
        write!(svg, r##"<circle cx="150" cy="100" r="24" fill="{center}" stroke="#b89049" stroke-width="1.2"/>"##).unwrap();
        svg.push_str(r##"<path d="M130 91a22 22 0 0 1 30-11" fill="none" stroke="#f8e5ac" stroke-width="4" stroke-linecap="round"/><path d="M169 88a22 22 0 0 1-5 29" fill="none" stroke="#b48c48" stroke-width="3" stroke-linecap="round" opacity=".28"/>"##);
        face(svg, "translate(150 99) scale(0.8)", false);
    }

    fn lily(&self, svg: &mut String) {
        let (dark, leaf, vein) = (self.dark(), self.green(), self.vein());
        write!(
            svg,
            r#"<path d="M151 230C94 211 93 152 126 114C142 151 157 193 151 230Z" fill="{dark}"/>"#
        )
        .unwrap();
        write!(
            svg,
            r#"<path d="M150 230C190 215 214 166 195 122C170 152 151 194 150 230Z" fill="{leaf}"/>"#
        )
        .unwrap();
        if !self.mini {
            write!(svg, r#"<path d="M149 225Q119 175 126 126M153 225Q184 175 193 135" fill="none" stroke="{vein}" stroke-width="1.1" stroke-opacity=".4"/>"#).unwrap();
        }
        self.stem(
            svg,
            "M151 229C144 179 145 107 174 100C193 96 209 113 207 138",
            "2.8",
        );
        self.stem(svg, "M170 102Q164 108 168 123M184 102Q182 112 185 128M198 111Q195 122 199 139M206 126Q204 135 208 151", "1.8");
        let bell = self.color("#fff4de", "#f2eaf7");
        let center = self.center();
        for transform in [
            "translate(168 138) scale(0.85)",
            "translate(185 143) scale(0.9)",
            "translate(199 154) scale(0.84)",
            "translate(208 167) scale(0.74)",
        ] {
            write!(svg, r#"<g transform="{transform}"><path d="M-10 1C-11-11-5-18 0-18C6-18 11-10 10 1Q6-1 3 3Q0 0-3 3Q-6-1-10 1Z" fill="{bell}"/>"#).unwrap();
            write!(svg, r##"<path d="M-3-12Q-5-7-5-3" fill="none" stroke="#fff9df" stroke-opacity=".65" stroke-width="1.2" stroke-linecap="round"/><circle cy="4" r="1.6" fill="{center}"/></g>"##).unwrap();
        }
    }

    fn mimosa(&self, svg: &mut String) {
        self.stem(svg, "M149 230Q145 180 158 118", "2.5");
        // Angles and petal rays are fixed artwork. Keep them at the original
        // precision without shipping trigonometry or float formatting in WASM.
        for (from, to, angle, fill) in [
            ((150, 195), (91, 163), "-151.53", self.dark()),
            ((151, 182), (209, 157), "-23.32", self.green()),
            ((154, 160), (112, 126), "-141.01", self.green()),
            ((157, 145), (200, 114), "-35.79", self.light()),
            ((158, 126), (151, 89), "-100.71", self.light()),
        ] {
            self.frond(svg, from, to, angle, fill);
        }

        const RAYS: [&str; 16] = [
            "10.00 0.00",
            "9.24 3.83",
            "7.07 7.07",
            "3.83 9.24",
            "0.00 10.00",
            "-3.83 9.24",
            "-7.07 7.07",
            "-9.24 3.83",
            "-10.00 0.00",
            "-9.24 -3.83",
            "-7.07 -7.07",
            "-3.83 -9.24",
            "-0.00 -10.00",
            "3.83 -9.24",
            "7.07 -7.07",
            "9.24 -3.83",
        ];
        let puff = self.color("#deaab8", "#ccc3df");
        for (x, y) in [(130, 112), (172, 96)] {
            self.stem(svg, &format!("M157 145Q{x} 124 {x} {y}"), "1.2");
            for ray in RAYS.iter().step_by(if self.mini { 2 } else { 1 }) {
                write!(svg, r#"<path d="M{x} {y}l{ray}" stroke="{puff}" stroke-width="1" stroke-linecap="round"/>"#).unwrap();
            }
            write!(svg, r#"<circle cx="{x}" cy="{y}" r="4" fill="{puff}"/>"#).unwrap();
        }
    }

    fn frond(
        &self,
        svg: &mut String,
        (x, y): (i32, i32),
        (u, v): (i32, i32),
        angle: &str,
        fill: &str,
    ) {
        self.stem(svg, &format!("M{x} {y}L{u} {v}"), "1.8");
        let (dx, dy) = (u - x, v - y);
        let length = f64::from(dx * dx + dy * dy).sqrt();
        for i in 0..5 {
            // Keep all positions in hundredths of an SVG unit.
            let percent = 22 + i * 16;
            let cx = 100 * x + dx * percent;
            let cy = 100 * y + dy * percent;
            let size = (length * 0.135 * (1.0 - f64::from(i) * 0.07)).max(5.7);
            let ry = (size * 100.).round() as i32;
            let offset = (size * 0.65 * 100.).round() as i32;
            write!(
                svg,
                r#"<g transform="translate({}.{:02} {}.{:02}) rotate({angle})">"#,
                cx / 100,
                cx % 100,
                cy / 100,
                cy % 100
            )
            .unwrap();
            for (sign, tilt) in [("-", -24), ("", 24)] {
                write!(svg, r#"<ellipse cy="{sign}{}.{:02}" rx="3.8" ry="{}.{:02}" fill="{fill}" transform="rotate({tilt})"/>"#, offset / 100, offset % 100, ry / 100, ry % 100).unwrap();
            }
            svg.push_str("</g>");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plant_keeps_the_pot_still_and_the_foliage_animated() {
        for (kind, name) in SPECIES.iter().enumerate() {
            for moon in [false, true] {
                let image = plant(kind, 2, moon, false);
                let small = plant(kind, 6, moon, true);
                for svg in [&image, &small] {
                    let (base, leaves) = svg.split_once("class=\"plant-sway\"").unwrap();
                    assert!(base.contains(&format!("<title>{name} · ")));
                    assert!(base.contains("class=\"plant-pot\""));
                    assert_eq!(leaves.contains("plant-sparkles"), moon);
                    assert!(svg.ends_with("</svg>"));
                }
                assert!(image.contains("translate(150 228) scale(0.820)"));
                assert!(small.contains("translate(150 228) scale(1.000)"));
                assert!(small.len() < image.len());
            }
        }
    }

    #[test]
    fn sensitive_plant_keeps_its_fronds_but_simplifies_small_flowers() {
        for (mini, rays) in [(false, 32), (true, 16)] {
            let svg = plant(5, 4, false, mini);
            assert_eq!(svg.matches("rotate(-24)").count(), 25);
            assert_eq!(svg.matches("rotate(24)").count(), 25);
            assert_eq!(svg.matches("stroke=\"#deaab8\"").count(), rays);
        }
    }

    #[test]
    fn stamps_use_the_same_order_and_selectors_as_the_scene() {
        for (index, name) in ["snail", "moth", "ladybird", "cat"].iter().enumerate() {
            let svg = visitor(index);
            assert!(svg.contains(&format!("data-visitor=\"{name}\"")));
            assert!(svg.contains("class=\"visitor-art\""));
            assert!(svg.contains("<title>"));
        }
    }
}
