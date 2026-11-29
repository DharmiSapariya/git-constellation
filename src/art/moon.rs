//! The moon mascot: a moon in the top-right corner whose phase follows the streak and whose
//! face follows the mood of the week. Static here; every part has a stable id for later.

use crate::layout::MOON_CENTER;
use crate::model::{Mood, Moon, Phase, Point};
use crate::svg::{self, Stop, SvgBuilder, Units, fmt};
use crate::theme::Theme;

use super::moon_face::{face_markup, z_markup};
use super::stars::sparkle_path;

// ---- Size and look: the moon, its halo and its unlit disc ----
/// The moon's radius, its halo (in radii) and the halo's opacity at the middle.
pub const MOON_RADIUS: f64 = 34.0;
pub const MOON_HALO_MULT: f64 = 2.6;
pub const MOON_HALO_OPACITY: f64 = 0.14;
/// The halo fades in two steps, like the star halos: at this share of its radius it has this
/// share of its middle opacity.
pub const MOON_HALO_MID: (f64, f64) = (0.5, 0.4);
/// The faint full disc behind the lit part, so the whole circle is always suggested.
pub const MOON_UNLIT_OPACITY: f64 = 0.10;
/// On paper the unlit disc and the outline are inked instead.
pub const MOON_UNLIT_OPACITY_PAPER: f64 = 0.06;
pub const MOON_OUTLINE_WIDTH: f64 = 1.0;
pub const MOON_OUTLINE_OPACITY: f64 = 0.7;

// ---- The lit shape: half-width of the inner arc, in radii ----
pub const NEW_INNER_X: f64 = 0.90;
pub const CRESCENT_INNER_X: f64 = 0.60;
pub const GIBBOUS_INNER_X: f64 = 0.50;

// ---- Extras ----
/// A full moon has a little sparkle at this offset (in radii, up and left); its size and halo.
pub const FULL_SPARKLE_OFFSET: f64 = 0.72;
pub const FULL_SPARKLE_R: f64 = 3.0;
pub const FULL_SPARKLE_HALO_R: f64 = 9.0;
/// On paper the sparkle is inked at this opacity.
pub const FULL_SPARKLE_PAPER_OPACITY: f64 = 0.55;
/// Dust and Milky Way dots stay away from the moon: this is the radius passed as an "avoid
/// circle" (the keep-out is four times it, so dots stay about 48 px from the center).
pub const MOON_DUST_AVOID_RADIUS: f64 = 12.0;

fn phase_name(phase: Phase) -> &'static str {
    match phase {
        Phase::New => "new",
        Phase::Crescent => "crescent",
        Phase::Half => "half",
        Phase::Gibbous => "gibbous",
        Phase::Full => "full",
    }
}

fn mood_name(mood: Mood) -> &'static str {
    match mood {
        Mood::Sleepy => "sleepy",
        Mood::Content => "content",
        Mood::Happy => "happy",
        Mood::Delighted => "delighted",
    }
}

/// The path of the lit part of the moon (it is on the left), or `None` for a full moon, which
/// is a plain circle. Two arcs: the outer one down the left edge, the inner one back up.
pub fn lit_path(phase: Phase, cx: f64, cy: f64, r: f64) -> Option<String> {
    let (top, bottom) = (fmt(cy - r), fmt(cy + r));
    let (x, rr) = (fmt(cx), fmt(r));
    let start = format!("M {x} {top} A {rr} {rr} 0 0 0 {x} {bottom}");
    let inner = |half_width: f64, sweep: u8| {
        format!(
            "{start} A {} {rr} 0 0 {sweep} {x} {top} Z",
            fmt(half_width * r)
        )
    };
    match phase {
        Phase::New => Some(inner(NEW_INNER_X, 1)),
        Phase::Crescent => Some(inner(CRESCENT_INNER_X, 1)),
        Phase::Half => Some(format!("{start} L {x} {top} Z")),
        Phase::Gibbous => Some(inner(GIBBOUS_INNER_X, 0)),
        Phase::Full => None,
    }
}

/// The shapes of the moon (halo, faint disc, lit part), without any face.
fn body_markup(theme: &Theme, phase: Phase, halo_id: &str, center: Point) -> String {
    let (cx, cy) = center;
    let r = MOON_RADIUS;
    let mut out = svg::circle(
        cx,
        cy,
        MOON_HALO_MULT * r,
        &[("fill", format!("url(#{halo_id})"))],
    );
    let (disc, disc_opacity) = if theme.is_dark {
        (theme.moon_lit, MOON_UNLIT_OPACITY)
    } else {
        (theme.ink, MOON_UNLIT_OPACITY_PAPER)
    };
    out.push_str(&svg::circle(
        cx,
        cy,
        r,
        &[("fill", disc.to_string()), ("opacity", fmt(disc_opacity))],
    ));
    let mut attrs = vec![("fill", theme.moon_lit.to_string())];
    if !theme.is_dark {
        attrs.push(("stroke", theme.ink.to_string()));
        attrs.push(("stroke-width", fmt(MOON_OUTLINE_WIDTH)));
        attrs.push(("stroke-opacity", fmt(MOON_OUTLINE_OPACITY)));
        attrs.push(("stroke-linejoin", "round".to_string()));
    }
    match lit_path(phase, cx, cy, r) {
        Some(d) => out.push_str(&svg::path(&d, &attrs)),
        None => out.push_str(&svg::circle(cx, cy, r, &attrs)),
    }
    out
}

/// Register the moon's soft halo gradient (shared by the halo and the full moon's sparkle).
pub fn halo_gradient(b: &mut SvgBuilder, theme: &Theme) -> String {
    let id = b.new_id("moon-halo");
    b.radial_gradient(
        &id,
        (0.5, 0.5),
        0.5,
        Units::ObjectBoundingBox,
        &[
            Stop::new(0.0, theme.moon_lit, MOON_HALO_OPACITY),
            Stop::new(
                MOON_HALO_MID.0,
                theme.moon_lit,
                MOON_HALO_OPACITY * MOON_HALO_MID.1,
            ),
            Stop::new(1.0, theme.moon_lit, 0.0),
        ],
    );
    id
}

/// The inside of a moon character centered at `center`: title, halo, shapes, sparkle, face.
/// `halo_id` is the gradient from `halo_gradient`; `id_suffix` keeps ids unique when several
/// moons share one picture (the sky uses an empty suffix). Faces off: only the moon shape.
/// Without text, the "z" glyphs of a sleepy moon are left out.
pub fn moon_markup(
    theme: &Theme,
    moon: &Moon,
    center: Point,
    faces: bool,
    with_text: bool,
    halo_id: &str,
    id_suffix: &str,
) -> String {
    let mut inner = format!(
        "<title>Moon: {}, {}</title>",
        phase_name(moon.phase),
        mood_name(moon.mood)
    );
    inner.push_str(&body_markup(theme, moon.phase, halo_id, center));
    if moon.phase == Phase::Full {
        let at = (
            center.0 - FULL_SPARKLE_OFFSET * MOON_RADIUS,
            center.1 - FULL_SPARKLE_OFFSET * MOON_RADIUS,
        );
        inner.push_str(&svg::circle(
            at.0,
            at.1,
            FULL_SPARKLE_HALO_R,
            &[("fill", format!("url(#{halo_id})"))],
        ));
        let (fill, opacity) = if theme.is_dark {
            (theme.moon_lit, 1.0)
        } else {
            (theme.ink, FULL_SPARKLE_PAPER_OPACITY)
        };
        inner.push_str(&svg::path(
            &sparkle_path(FULL_SPARKLE_R),
            &[
                (
                    "transform",
                    format!("translate({} {})", fmt(at.0), fmt(at.1)),
                ),
                ("fill", fill.to_string()),
                ("opacity", fmt(opacity)),
            ],
        ));
    }
    if faces {
        inner.push_str(&face_markup(theme, moon.phase, moon.mood, center));
        if with_text && moon.mood == Mood::Sleepy {
            inner.push_str(&z_markup(theme, center, id_suffix));
        }
    }
    inner
}

/// Draw the moon character (`<g id="moon-character">`) in the corner.
pub fn draw_moon(b: &mut SvgBuilder, theme: &Theme, moon: &Moon, faces: bool, with_text: bool) {
    let halo_id = halo_gradient(b, theme);
    let inner = moon_markup(theme, moon, MOON_CENTER, faces, with_text, &halo_id, "");
    b.add(&svg::tag(
        "g",
        &[("id", "moon-character".to_string())],
        Some(&inner),
    ));
}
