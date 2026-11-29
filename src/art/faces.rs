//! Kawaii faces for the three brightest stars: a bigger white core with two eyes, a smile and
//! blush, drawn upright (a star's sparkle may turn, its face never does).

use crate::layout::geometry::star_radius;
use crate::model::{Point, SkyModel, Star, Tier};
use crate::svg::{self, fmt};
use crate::theme::Theme;

/// How many stars wear a face, and the smallest tier that can.
pub const FACE_COUNT: usize = 3;
pub const FACE_MIN_TIER: Tier = Tier::Four;

// ---- The face, in radii of the star ----
/// The white core grows to this size so the face sits on a bright disc.
pub const FACE_CORE_MULT: f64 = 0.74;
pub const FACE_EYE_DX: f64 = 0.27;
pub const FACE_EYE_DY: f64 = -0.07;
pub const FACE_EYE_R: f64 = 0.13;
pub const FACE_MOUTH_HALF: f64 = 0.19;
pub const FACE_MOUTH_DY: f64 = 0.17;
/// How far the smile dips below its corners.
pub const FACE_MOUTH_DIP: f64 = 0.12;
pub const FACE_BLUSH_DX: f64 = 0.47;
pub const FACE_BLUSH_DY: f64 = 0.17;
pub const FACE_BLUSH_RX: f64 = 0.15;
pub const FACE_BLUSH_RY: f64 = 0.085;
/// Opacities: the ink of eyes and mouth (a little firmer on paper) and the blush.
pub const FACE_INK_OPACITY: f64 = 0.7;
pub const FACE_INK_OPACITY_PAPER: f64 = 0.8;
pub const FACE_BLUSH_OPACITY: f64 = 0.35;
/// The core's opacity on dark and light themes (the same as an ordinary star's core).
pub const FACE_CORE_OPACITY: f64 = 0.95;
pub const FACE_CORE_OPACITY_PAPER: f64 = 0.6;
/// Smallest eye radius and smile stroke, in pixels, so the face never turns into a smudge.
pub const FACE_EYE_MIN_R: f64 = 0.7;
pub const FACE_STROKE_MIN: f64 = 0.9;
pub const FACE_STROKE_UNITS: f64 = 0.09;

/// The indices of the stars that wear a face: the `FACE_COUNT` highest scores among calm,
/// original stars of tier 4 or 5 (ties go to the repo name that sorts first).
pub fn face_stars(model: &SkyModel) -> Vec<usize> {
    let mut eligible: Vec<usize> = (0..model.stars.len())
        .filter(|&i| {
            let s = &model.stars[i];
            s.tier >= FACE_MIN_TIER && !s.dormant && !s.borrowed
        })
        .collect();
    eligible.sort_by(|&a, &b| {
        let (sa, sb) = (&model.stars[a], &model.stars[b]);
        sb.score
            .total_cmp(&sa.score)
            .then_with(|| sa.repo.cmp(&sb.repo))
    });
    eligible.truncate(FACE_COUNT);
    eligible
}

/// The face of one star centered at `at`: the enlarged core, two eyes, a smile and blush.
pub fn star_face(theme: &Theme, star: &Star, at: Point) -> String {
    let (x, y) = at;
    let r = star_radius(star.tier);
    let (ink_opacity, core_opacity) = if theme.is_dark {
        (FACE_INK_OPACITY, FACE_CORE_OPACITY)
    } else {
        (FACE_INK_OPACITY_PAPER, FACE_CORE_OPACITY_PAPER)
    };
    let mut out = svg::circle(
        x,
        y,
        FACE_CORE_MULT * r,
        &[
            ("fill", "#ffffff".to_string()),
            ("opacity", fmt(core_opacity)),
        ],
    );
    for sign in [-1.0, 1.0] {
        out.push_str(&svg::circle(
            x + sign * FACE_EYE_DX * r,
            y + FACE_EYE_DY * r,
            (FACE_EYE_R * r).max(FACE_EYE_MIN_R),
            &[
                ("fill", theme.ink.to_string()),
                ("opacity", fmt(ink_opacity)),
            ],
        ));
    }
    let (half, my) = (FACE_MOUTH_HALF * r, y + FACE_MOUTH_DY * r);
    let d = format!(
        "M {} {} Q {} {} {} {}",
        fmt(x - half),
        fmt(my),
        fmt(x),
        fmt(my + FACE_MOUTH_DIP * r),
        fmt(x + half),
        fmt(my)
    );
    out.push_str(&svg::path(
        &d,
        &[
            ("fill", "none".to_string()),
            ("stroke", theme.ink.to_string()),
            (
                "stroke-width",
                fmt((FACE_STROKE_UNITS * r).max(FACE_STROKE_MIN)),
            ),
            ("stroke-opacity", fmt(ink_opacity)),
            ("stroke-linecap", "round".to_string()),
        ],
    ));
    for sign in [-1.0, 1.0] {
        out.push_str(&svg::ellipse(
            x + sign * FACE_BLUSH_DX * r,
            y + FACE_BLUSH_DY * r,
            FACE_BLUSH_RX * r,
            FACE_BLUSH_RY * r,
            &[
                ("fill", theme.blush.to_string()),
                ("opacity", fmt(FACE_BLUSH_OPACITY)),
            ],
        ));
    }
    svg::tag("g", &[("class", "star-face".to_string())], Some(&out))
}
