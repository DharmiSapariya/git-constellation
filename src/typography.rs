//! Shape once in font units, then use those positions for measurement and artwork.
//! A shaper applies kerning and substitutions. The font parser supplies the curves.
use crate::{
    SkyError,
    svg::{escape, fmt},
};
use rustybuzz::{
    Face, Feature, UnicodeBuffer,
    ttf_parser::{GlyphId, OutlineBuilder},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, OnceLock},
};
use usvg::roxmltree::Document;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Font {
    Spectral,
    Inter,
    InterBold,
}
impl Font {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Spectral => include_bytes!("../assets/fonts/Spectral-MediumItalic.ttf"),
            Self::Inter => include_bytes!("../assets/fonts/Inter-500.ttf"),
            Self::InterBold => include_bytes!("../assets/fonts/Inter-600.ttf"),
        }
    }
    fn face(self) -> Face<'static> {
        Face::from_slice(self.bytes(), 0).expect("bundled font is valid")
    }
    fn id(self) -> u8 {
        match self {
            Self::Spectral => 0,
            Self::Inter => 1,
            Self::InterBold => 2,
        }
    }
}
#[derive(Debug, Clone)]
struct Glyph {
    id: u16,
    x: f64,
    y: f64,
}
#[derive(Debug, Clone)]
struct Run {
    glyphs: Vec<Glyph>,
    advance: f64,
    units: f64,
}
type Cache = BTreeMap<(Font, String), Run>;
static RUNS: OnceLock<Mutex<Cache>> = OnceLock::new();

fn shape(text: &str, font: Font) -> Run {
    let key = (font, text.to_owned());
    let cache = RUNS.get_or_init(Default::default);
    if let Some(run) = cache.lock().expect("font cache").get(&key) {
        return run.clone();
    }
    let face = font.face();
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let features = if font == Font::Spectral {
        vec![]
    } else {
        vec!["tnum=1".parse::<Feature>().expect("valid feature")]
    };
    let buffer = rustybuzz::shape(&face, &features, buffer);
    let mut x = 0.;
    let mut y = 0.;
    let mut glyphs = Vec::new();
    for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
        glyphs.push(Glyph {
            id: info.glyph_id as u16,
            x: x + f64::from(pos.x_offset),
            y: y + f64::from(pos.y_offset),
        });
        x += f64::from(pos.x_advance);
        y += f64::from(pos.y_advance);
    }
    let run = Run {
        glyphs,
        advance: x,
        units: f64::from(face.units_per_em()),
    };
    let mut cache = cache.lock().expect("font cache");
    // A long-running preview must not retain every edit forever.
    if cache.len() >= 4096 {
        cache.clear()
    }
    cache.insert(key, run.clone());
    run
}

/// Advance width and conservative ink bounds, in pixels, relative to the baseline.
pub fn metrics(text: &str, font: Font, size: f64, spacing: f64) -> (f64, [f64; 4]) {
    let run = shape(text, font);
    let face = font.face();
    let scale = size / run.units;
    let mut bounds = [0., 0., 0., 0.];
    for (i, g) in run.glyphs.iter().enumerate() {
        let b = face.glyph_bounding_box(GlyphId(g.id));
        let box_units = if g.id == 0 {
            [0., 0., run.units * 0.55, run.units * 0.75]
        } else {
            b.map_or([0.; 4], |b| {
                [
                    b.x_min.into(),
                    b.y_min.into(),
                    b.x_max.into(),
                    b.y_max.into(),
                ]
            })
        };
        // A space has an advance but no ink.
        if b.is_none() && g.id != 0 {
            continue;
        }
        let x = g.x * scale + i as f64 * spacing;
        let y = g.y * scale;
        bounds[0] = f64::min(bounds[0], x + box_units[0] * scale);
        bounds[1] = f64::min(bounds[1], y + box_units[1] * scale);
        bounds[2] = f64::max(bounds[2], x + box_units[2] * scale);
        bounds[3] = f64::max(bounds[3], y + box_units[3] * scale);
    }
    (
        run.advance * scale + run.glyphs.len().saturating_sub(1) as f64 * spacing,
        bounds,
    )
}

#[derive(Default)]
struct Path(String);
impl OutlineBuilder for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0
            .push_str(&format!("M{} {}", fmt(x.into()), fmt(y.into())))
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0
            .push_str(&format!("L{} {}", fmt(x.into()), fmt(y.into())))
    }
    fn quad_to(&mut self, x: f32, y: f32, ex: f32, ey: f32) {
        self.0.push_str(&format!(
            "Q{} {} {} {}",
            fmt(x.into()),
            fmt(y.into()),
            fmt(ex.into()),
            fmt(ey.into())
        ))
    }
    fn curve_to(&mut self, x: f32, y: f32, bx: f32, by: f32, ex: f32, ey: f32) {
        self.0.push_str(&format!(
            "C{} {} {} {} {} {}",
            fmt(x.into()),
            fmt(y.into()),
            fmt(bx.into()),
            fmt(by.into()),
            fmt(ex.into()),
            fmt(ey.into())
        ))
    }
    fn close(&mut self) {
        self.0.push('Z')
    }
}
fn glyph_path(font: Font, id: u16) -> String {
    let mut path = Path::default();
    if id == 0 {
        // The hollow box is a visible fallback, even without installed fonts.
        let u = f64::from(font.face().units_per_em());
        return format!(
            "M0 0H{}V{}H0ZM{} {}V{}H{}V{}Z",
            fmt(u * 0.55),
            fmt(u * 0.75),
            fmt(u * 0.05),
            fmt(u * 0.05),
            fmt(u * 0.70),
            fmt(u * 0.50),
            fmt(u * 0.05)
        );
    }
    font.face().outline_glyph(GlyphId(id), &mut path);
    path.0
}

/// Replace generated text with shared glyphs. Each original string remains searchable
/// in an accessible title. The surrounding artwork and animation IDs are preserved.
pub fn outline(svg: &str) -> Result<String, SkyError> {
    if !svg.contains("<text") {
        return Ok(svg.to_owned());
    }
    let doc = Document::parse(svg).map_err(|e| SkyError::Render(e.to_string()))?;
    let mut definitions: BTreeMap<(Font, u16), String> = BTreeMap::new();
    let existing = doc
        .descendants()
        .filter_map(|n| n.attribute("id"))
        .collect::<BTreeSet<_>>();
    let mut replacements = Vec::new();
    let mut missing = BTreeSet::new();
    for node in doc.descendants().filter(|n| n.has_tag_name("text")) {
        let text = node.text().unwrap_or("");
        let font = if node.attribute("font-style") == Some("italic") {
            Font::Spectral
        } else if node
            .attribute("font-weight")
            .is_some_and(|s| s == "600" || s == "700")
        {
            Font::InterBold
        } else {
            Font::Inter
        };
        let number = |key, default| {
            node.attribute(key)
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(default)
        };
        let size = number("font-size", 11.);
        let spacing = number("letter-spacing", 0.);
        let run = shape(text, font);
        let face = font.face();
        for c in text.chars() {
            if face.glyph_index(c).is_none() {
                missing.insert(c);
            }
        }
        let width = metrics(text, font, size, spacing).0;
        let x = number("x", 0.)
            - match node.attribute("text-anchor") {
                Some("middle") => width / 2.,
                Some("end") => width,
                _ => 0.,
            };
        let y = number("y", 0.);
        let mut attrs = String::new();
        for a in node.attributes().filter(|a| {
            ![
                "x",
                "y",
                "font-family",
                "font-size",
                "font-style",
                "font-weight",
                "letter-spacing",
                "text-anchor",
            ]
            .contains(&a.name())
        }) {
            attrs.push_str(&format!(" {}=\"{}\"", a.name(), escape(a.value())));
        }
        let mut uses = String::new();
        for (i, g) in run.glyphs.iter().enumerate() {
            definitions
                .entry((font, g.id))
                .or_insert_with(|| glyph_path(font, g.id));
            let x = g.x + i as f64 * spacing * run.units / size;
            uses.push_str(&format!(
                "<use href=\"#gc-g{}-{}\" x=\"{}\" y=\"{}\"/>",
                font.id(),
                g.id,
                fmt(x),
                fmt(g.y)
            ));
        }
        // viewBox performs the exact units-per-em conversion. Rounding a tiny
        // scale factor with fmt would noticeably distort 10.5px lettering.
        let group = format!(
            "<g{attrs} data-font-size=\"{}\" aria-label=\"{}\"><title>{}</title><svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"0 -{} {} {}\" overflow=\"visible\"><g transform=\"scale(1 -1)\">{uses}</g></svg></g>",
            fmt(size),
            escape(text),
            escape(text),
            fmt(x),
            fmt(y - size),
            fmt(size),
            fmt(size),
            fmt(run.units),
            fmt(run.units),
            fmt(run.units)
        );
        replacements.push((node.range(), group));
    }
    for c in missing {
        eprintln!(
            "warning: unsupported glyph U+{:04X} displayed as a boxed placeholder; original text retained in accessible title",
            c as u32
        );
    }
    let mut out = svg.to_owned();
    for (range, group) in replacements.into_iter().rev() {
        out.replace_range(range, &group);
    }
    let defs = definitions
        .into_iter()
        .filter(|((font, id), _)| !existing.contains(format!("gc-g{}-{id}", font.id()).as_str()))
        .map(|((font, id), path)| format!("<path id=\"gc-g{}-{id}\" d=\"{path}\"/>", font.id()))
        .collect::<String>();
    if let Some(at) = out.find("<defs>") {
        out.insert_str(at + 6, &defs);
    } else if let Some(at) = out.find('>') {
        out.insert_str(at + 1, &format!("<defs>{defs}</defs>"));
    }
    Ok(out)
}
