//! What a star sprite is made of: its soft rounded star shape, its face and its accessories.
//! Everything is in the sprite's own coordinates (its center is the origin, +y is down).

use std::f64::consts::PI;

use crate::model::Achievement;
use crate::svg::{self, fmt};
use crate::theme::Theme;

use super::stars::sparkle_path;

// ---- Shape ----
/// The five-point star: outer and inner radius, and the width of the round-joined stroke that
/// softens its corners.
pub const SPRITE_OUTER_R: f64 = 9.0;
pub const SPRITE_INNER_R: f64 = 4.3;
pub const SPRITE_ROUND: f64 = 2.4;
/// On paper an ink outline this much wider than the round stroke goes behind the color.
pub const SPRITE_PAPER_OUTLINE_EXTRA: f64 = 1.2;
pub const SPRITE_PAPER_OUTLINE_OPACITY: f64 = 0.7;
/// The soft halo: radius in outer radii, and opacity at the middle.
pub const SPRITE_HALO_MULT: f64 = 2.8;
pub const SPRITE_HALO_OPACITY: f64 = 0.3;

// ---- Face ----
pub const SPRITE_EYE_DX: f64 = 2.4;
pub const SPRITE_EYE_DY: f64 = -0.6;
pub const SPRITE_EYE_R: f64 = 0.9;
pub const SPRITE_MOUTH_HALF: f64 = 1.6;
pub const SPRITE_MOUTH_DY: f64 = 2.0;
pub const SPRITE_MOUTH_DIP: f64 = 1.6;
pub const SPRITE_MOUTH_STROKE: f64 = 0.8;
pub const SPRITE_BLUSH_DX: f64 = 3.9;
pub const SPRITE_BLUSH_DY: f64 = 1.8;
pub const SPRITE_BLUSH_RX: f64 = 1.2;
pub const SPRITE_BLUSH_RY: f64 = 0.8;
pub const SPRITE_BLUSH_OPACITY: f64 = 0.45;

// ---- Accessories ----
/// How far an accessory reaches beyond the sprite (the free-space search leaves room for it).
pub const SPRITE_ACCESSORY_EXTENT: f64 = 20.0;
/// The lantern's glow radius and opacity.
pub const LANTERN_GLOW_R: f64 = 6.0;
pub const LANTERN_GLOW_OPACITY: f64 = 0.35;
/// The ribbon and the spark trail.
pub const RIBBON_WIDTH: f64 = 1.6;
pub const TRAIL: [((f64, f64), f64, f64); 3] = [
    ((-12.0, 5.0), 1.6, 0.9),
    ((-17.0, 8.0), 1.2, 0.6),
    ((-21.0, 11.0), 0.9, 0.35),
];
/// The friend of a Collaborator: its outer and inner radius and where it floats.
pub const FRIEND_OUTER_R: f64 = 5.0;
pub const FRIEND_INNER_R: f64 = 2.4;
pub const FRIEND_AT: (f64, f64) = (-13.0, 3.0);

/// The points of a five-point star (ten vertices, first outer point at the top) as a path.
pub fn star_polygon(outer: f64, inner: f64) -> String {
    let mut d = String::new();
    for k in 0..10 {
        let radius = if k % 2 == 0 { outer } else { inner };
        let angle = -PI / 2.0 + k as f64 * PI / 5.0;
        d.push_str(&format!(
            "{} {} {} ",
            if k == 0 { "M" } else { "L" },
            fmt(radius * angle.cos()),
            fmt(radius * angle.sin())
        ));
    }
    d.push('Z');
    d
}

/// A rounded star in the sprite color (with an ink outline behind it on paper).
pub fn star_shape(theme: &Theme, outer: f64, inner: f64, round: f64) -> String {
    let d = star_polygon(outer, inner);
    let mut out = String::new();
    if !theme.is_dark {
        out.push_str(&svg::path(
            &d,
            &[
                ("fill", "none".to_string()),
                ("stroke", theme.ink.to_string()),
                ("stroke-width", fmt(round + SPRITE_PAPER_OUTLINE_EXTRA)),
                ("stroke-opacity", fmt(SPRITE_PAPER_OUTLINE_OPACITY)),
                ("stroke-linejoin", "round".to_string()),
            ],
        ));
    }
    out.push_str(&svg::path(
        &d,
        &[
            ("fill", theme.sprite.to_string()),
            ("stroke", theme.sprite.to_string()),
            ("stroke-width", fmt(round)),
            ("stroke-linejoin", "round".to_string()),
        ],
    ));
    out
}

/// Two eye dots, a smile and two blush cheeks.
pub fn face(theme: &Theme) -> String {
    let mut out = String::new();
    for sign in [-1.0, 1.0] {
        out.push_str(&svg::circle(
            sign * SPRITE_EYE_DX,
            SPRITE_EYE_DY,
            SPRITE_EYE_R,
            &[("fill", theme.ink.to_string())],
        ));
    }
    let d = format!(
        "M {} {} Q 0 {} {} {}",
        fmt(-SPRITE_MOUTH_HALF),
        fmt(SPRITE_MOUTH_DY),
        fmt(SPRITE_MOUTH_DY + SPRITE_MOUTH_DIP),
        fmt(SPRITE_MOUTH_HALF),
        fmt(SPRITE_MOUTH_DY)
    );
    out.push_str(&svg::path(
        &d,
        &[
            ("fill", "none".to_string()),
            ("stroke", theme.ink.to_string()),
            ("stroke-width", fmt(SPRITE_MOUTH_STROKE)),
            ("stroke-linecap", "round".to_string()),
        ],
    ));
    for sign in [-1.0, 1.0] {
        out.push_str(&svg::ellipse(
            sign * SPRITE_BLUSH_DX,
            SPRITE_BLUSH_DY,
            SPRITE_BLUSH_RX,
            SPRITE_BLUSH_RY,
            &[
                ("fill", theme.blush.to_string()),
                ("opacity", fmt(SPRITE_BLUSH_OPACITY)),
            ],
        ));
    }
    out
}

/// The class name of an achievement's accessory group (`acc-<name>`).
pub fn accessory_name(achievement: Achievement) -> &'static str {
    match achievement {
        Achievement::Beacon => "beacon",
        Achievement::Marathon => "marathon",
        Achievement::Collaborator => "collaborator",
        Achievement::Cartographer => "cartographer",
        Achievement::StreakKeeper => "streakkeeper",
    }
}

/// True for accessories drawn in front of the sprite (the rolled map); the others sit behind.
pub fn in_front(achievement: Achievement) -> bool {
    achievement == Achievement::Cartographer
}

/// The accessory of an achievement, as `<g class="acc-<name>">`. `glow_id` is a shared soft
/// gradient (accent to nothing) for the lantern's glow.
pub fn accessory(theme: &Theme, achievement: Achievement, glow_id: &str) -> String {
    let stroke = |color: &str, width: f64| {
        vec![
            ("fill", "none".to_string()),
            ("stroke", color.to_string()),
            ("stroke-width", fmt(width)),
            ("stroke-linecap", "round".to_string()),
        ]
    };
    let mut inner = String::new();
    match achievement {
        Achievement::Beacon => {
            inner.push_str(&svg::circle(
                0.0,
                -15.0,
                LANTERN_GLOW_R,
                &[("fill", format!("url(#{glow_id})"))],
            ));
            inner.push_str(&svg::path("M 0 -9 L 0 -13", &stroke(theme.accent, 1.0)));
            inner.push_str(&svg::rect(
                -2.2,
                -17.0,
                4.4,
                4.0,
                &[
                    ("rx", "1.2".to_string()),
                    ("fill", theme.accent.to_string()),
                ],
            ));
        }
        Achievement::Marathon => {
            for d in ["M 5 2 Q 10 2 14 7", "M 5 2 Q 11 0 15 0"] {
                inner.push_str(&svg::path(d, &stroke(theme.accent, RIBBON_WIDTH)));
            }
        }
        Achievement::Collaborator => {
            inner.push_str(&svg::path(
                "M -8.6 2.2 L -9.2 1.2",
                &stroke(theme.sprite, 1.0),
            ));
            inner.push_str(&format!(
                "<g transform=\"translate({} {})\">{}</g>",
                fmt(FRIEND_AT.0),
                fmt(FRIEND_AT.1),
                star_shape(theme, FRIEND_OUTER_R, FRIEND_INNER_R, SPRITE_ROUND * 0.6)
            ));
        }
        Achievement::Cartographer => {
            inner.push_str(&svg::rect(
                -4.0,
                8.0,
                7.0,
                4.0,
                &[
                    ("rx", "1".to_string()),
                    ("fill", theme.text_dim.to_string()),
                    ("opacity", "0.9".to_string()),
                    ("stroke", theme.ink.to_string()),
                    ("stroke-opacity", "0.7".to_string()),
                    ("stroke-width", "0.7".to_string()),
                ],
            ));
            for d in ["M -4 8 Q -5.4 10 -4 12", "M 3 8 Q 4.4 10 3 12"] {
                let mut attrs = stroke(theme.ink, 0.6);
                attrs.push(("stroke-opacity", "0.7".to_string()));
                inner.push_str(&svg::path(d, &attrs));
            }
        }
        Achievement::StreakKeeper => {
            for ((x, y), r, opacity) in TRAIL {
                inner.push_str(&svg::path(
                    &sparkle_path(r),
                    &[
                        ("transform", format!("translate({} {})", fmt(x), fmt(y))),
                        ("fill", theme.accent.to_string()),
                        ("opacity", fmt(opacity)),
                    ],
                ));
            }
        }
    }
    svg::tag(
        "g",
        &[("class", format!("acc-{}", accessory_name(achievement)))],
        Some(&inner),
    )
}
