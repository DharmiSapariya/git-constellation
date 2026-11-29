//! The moon's face: eyes, mouth and blush by mood, placed by phase, and the sleepy "z" glyphs.

use super::moon::MOON_RADIUS;
use crate::model::{Mood, Phase, Point};
use crate::svg::{self, fmt};
use crate::theme::Theme;

// ---- The face, in radii of the moon ----
pub const EYE_DX: f64 = 0.24;
pub const EYE_DY: f64 = -0.02;
pub const EYE_HALF_WIDTH: f64 = 0.13;
pub const EYE_DOT_R: f64 = 0.07;
/// Closed (sleepy) eyes dip this far below the eye line; happy eyes rise this far above it.
pub const EYE_SLEEPY_DIP: f64 = 0.13;
pub const EYE_HAPPY_RISE: f64 = 0.15;
pub const EYE_HAPPY_DROP: f64 = 0.02;
/// The highlight in a content eye: its radius and how far up-left of the eye's center it sits.
pub const EYE_HIGHLIGHT_R: f64 = 0.025;
pub const EYE_HIGHLIGHT_OFFSET: f64 = 0.03;
pub const MOUTH_DY: f64 = 0.27;
pub const MOUTH_HALF_WIDTH: f64 = 0.20;
/// Half-widths of the sleepy line and the content smile, and how far the smiles dip.
pub const MOUTH_SLEEPY_HALF: f64 = 0.08;
pub const MOUTH_CONTENT_HALF: f64 = 0.14;
pub const MOUTH_CONTENT_DIP: f64 = 0.10;
pub const MOUTH_HAPPY_DIP: f64 = 0.15;
/// The open smile of a delighted moon: a half-disc of this radius.
pub const MOUTH_OPEN_R: f64 = 0.13;
pub const BLUSH_DX: f64 = 0.42;
pub const BLUSH_DY: f64 = 0.20;
pub const BLUSH_RX: f64 = 0.14;
pub const BLUSH_RY: f64 = 0.085;
pub const BLUSH_OPACITY: f64 = 0.5;
pub const BLUSH_OPACITY_DELIGHTED: f64 = 0.65;
/// Face strokes are `FACE_STROKE_UNITS` radii wide, but never thinner than `FACE_STROKE_MIN`.
pub const FACE_STROKE_MIN: f64 = 1.3;
pub const FACE_STROKE_UNITS: f64 = 0.055;
/// Face opacity on a lit surface (ink) and on the unlit disc (the theme's light text).
pub const FACE_OPACITY_LIT: f64 = 0.8;
pub const FACE_OPACITY_UNLIT: f64 = 0.65;

/// A sleepy moon has two "z" glyphs: position (in radii, right and up), size and opacity.
pub const Z_FIRST: (f64, f64, f64, f64) = (0.78, -0.85, 13.0, 0.85);
pub const Z_SECOND: (f64, f64, f64, f64) = (1.12, -1.2, 10.0, 0.6);
pub const Z_FONT: &str = "Georgia, 'Times New Roman', serif";
/// Where a phase puts the face, how big it is, and what it is drawn on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceSpec {
    /// Horizontal center of the face, in radii from the moon's center.
    pub dx: f64,
    /// Face size relative to a full-size face.
    pub scale: f64,
    /// True when the face is drawn on the unlit disc (the lit part is too thin).
    pub on_unlit: bool,
}

/// The face placement of each phase.
pub fn face_spec(phase: Phase) -> FaceSpec {
    let (dx, scale, on_unlit) = match phase {
        Phase::New | Phase::Crescent => (0.0, 1.0, true),
        Phase::Half => (-0.5, 0.8, false),
        Phase::Gibbous => (-0.25, 1.0, false),
        Phase::Full => (0.0, 1.0, false),
    };
    FaceSpec {
        dx,
        scale,
        on_unlit,
    }
}

/// The face: eyes, mouth and blush for a mood, placed by the phase.
pub fn face_markup(theme: &Theme, phase: Phase, mood: Mood, center: Point) -> String {
    let spec = face_spec(phase);
    let (cx, cy) = center;
    let r = MOON_RADIUS;
    let (color, opacity) = match (spec.on_unlit, theme.is_dark) {
        (true, true) => (theme.text, FACE_OPACITY_UNLIT),
        (true, false) => (theme.ink, FACE_OPACITY_UNLIT),
        (false, _) => (theme.ink, FACE_OPACITY_LIT),
    };
    let s = spec.scale;
    let fx = cx + spec.dx * r;
    let ey = cy + EYE_DY * r;
    let my = cy + MOUTH_DY * r;
    let w = EYE_HALF_WIDTH * r * s;
    let stroke = (FACE_STROKE_UNITS * r).max(FACE_STROKE_MIN);
    let line = |d: String| {
        svg::path(
            &d,
            &[
                ("fill", "none".to_string()),
                ("stroke", color.to_string()),
                ("stroke-width", fmt(stroke)),
                ("stroke-opacity", fmt(opacity)),
                ("stroke-linecap", "round".to_string()),
            ],
        )
    };
    let q = |x0: f64, y0: f64, cx_: f64, cy_: f64, x1: f64, y1: f64| {
        format!(
            "M {} {} Q {} {} {} {}",
            fmt(x0),
            fmt(y0),
            fmt(cx_),
            fmt(cy_),
            fmt(x1),
            fmt(y1)
        )
    };
    let mut out = String::new();
    for sign in [-1.0, 1.0] {
        let ex = fx + sign * EYE_DX * r * s;
        match mood {
            Mood::Sleepy => out.push_str(&line(q(
                ex - w,
                ey,
                ex,
                ey + EYE_SLEEPY_DIP * r,
                ex + w,
                ey,
            ))),
            Mood::Content => {
                out.push_str(&svg::circle(
                    ex,
                    ey,
                    EYE_DOT_R * r * s,
                    &[("fill", color.to_string()), ("opacity", fmt(opacity))],
                ));
                out.push_str(&svg::circle(
                    ex - EYE_HIGHLIGHT_OFFSET * r * s,
                    ey - EYE_HIGHLIGHT_OFFSET * r * s,
                    EYE_HIGHLIGHT_R * r * s,
                    &[("fill", "#ffffff".to_string())],
                ));
            }
            Mood::Happy | Mood::Delighted => {
                let (y0, top) = (ey + EYE_HAPPY_DROP * r, ey - EYE_HAPPY_RISE * r);
                out.push_str(&line(q(ex - w, y0, ex, top, ex + w, y0)));
            }
        }
    }
    let mouth_half = |half: f64| half * r * s;
    match mood {
        Mood::Sleepy => {
            let h = mouth_half(MOUTH_SLEEPY_HALF);
            out.push_str(&line(format!(
                "M {} {} L {} {}",
                fmt(fx - h),
                fmt(my),
                fmt(fx + h),
                fmt(my)
            )));
        }
        Mood::Content => {
            let h = mouth_half(MOUTH_CONTENT_HALF);
            out.push_str(&line(q(
                fx - h,
                my,
                fx,
                my + MOUTH_CONTENT_DIP * r,
                fx + h,
                my,
            )));
        }
        Mood::Happy => {
            let h = mouth_half(MOUTH_HALF_WIDTH);
            out.push_str(&line(q(
                fx - h,
                my,
                fx,
                my + MOUTH_HAPPY_DIP * r,
                fx + h,
                my,
            )));
        }
        Mood::Delighted => {
            // An open smile: a half-disc, flat side up.
            let h = MOUTH_OPEN_R * r * s;
            let d = format!(
                "M {} {} A {} {} 0 0 0 {} {} Z",
                fmt(fx - h),
                fmt(my),
                fmt(h),
                fmt(h),
                fmt(fx + h),
                fmt(my)
            );
            out.push_str(&svg::path(
                &d,
                &[("fill", color.to_string()), ("opacity", fmt(opacity))],
            ));
        }
    }
    let blush = if mood == Mood::Delighted {
        BLUSH_OPACITY_DELIGHTED
    } else {
        BLUSH_OPACITY
    };
    for sign in [-1.0, 1.0] {
        out.push_str(&svg::ellipse(
            fx + sign * BLUSH_DX * r * s,
            cy + BLUSH_DY * r,
            BLUSH_RX * r * s,
            BLUSH_RY * r * s,
            &[("fill", theme.blush.to_string()), ("opacity", fmt(blush))],
        ));
    }
    out
}

/// The two "z" glyphs of a sleepy moon (text, so they go with the text layers).
pub fn z_markup(theme: &Theme, center: Point, id_suffix: &str) -> String {
    let (cx, cy) = center;
    let r = MOON_RADIUS;
    let mut out = String::new();
    for (n, (dx, dy, size, opacity)) in [Z_FIRST, Z_SECOND].into_iter().enumerate() {
        out.push_str(&svg::text(
            cx + dx * r,
            cy + dy * r,
            "z",
            &[
                ("id", format!("moon-z{}{id_suffix}", n + 1)),
                ("class", "zz".to_string()),
                ("font-family", Z_FONT.to_string()),
                ("font-style", "italic".to_string()),
                ("font-size", fmt(size)),
                ("fill", theme.text.to_string()),
                ("opacity", fmt(opacity)),
                ("aria-hidden", "true".to_string()),
            ],
        ));
    }
    out
}
