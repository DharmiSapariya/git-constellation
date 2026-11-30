//! Shooting stars: one frozen streak per merged pull request, all heading the same way, each
//! in a patch of free sky. Drawn in local coordinates so they can be animated later.

use crate::layout::anchors::SeededRng;
use crate::layout::dist;
use crate::layout::free_space::FreeSpace;
use crate::layout::geometry::safe_rect;
use crate::model::{Point, SkyModel};
use crate::svg::{self, Stop, SvgBuilder, Units, fmt};
use crate::theme::Theme;

// ---- Shape ----
pub const SHOOT_HEAD_R: f64 = 1.8;
pub const SHOOT_HALO_R: f64 = 6.0;
pub const SHOOT_HALO_OPACITY: f64 = 0.5;
/// The tail's length range and its width at the head (it tapers to a point).
pub const SHOOT_TAIL_MIN: f64 = 70.0;
pub const SHOOT_TAIL_MAX: f64 = 110.0;
pub const SHOOT_TAIL_WIDTH: f64 = 2.2;
/// The angle below horizontal that a streak travels at, in degrees.
pub const SHOOT_ANGLE_MIN_DEG: f64 = 15.0;
pub const SHOOT_ANGLE_MAX_DEG: f64 = 35.0;
/// The whole streak's opacity (the "frozen" look), the tail's opacity at the head, and on paper.
pub const SHOOT_OPACITY: f64 = 0.6;
pub const SHOOT_TAIL_OPACITY: f64 = 0.9;
pub const SHOOT_TAIL_OPACITY_PAPER: f64 = 0.7;

// ---- Placement ----
/// A streak keeps this far from every obstacle, and its head this far from another head.
pub const SHOOT_CLEARANCE: f64 = 14.0;
pub const SHOOT_HEAD_SEPARATION: f64 = 90.0;
/// How many random streaks are tried for each; the one with the most room wins.
pub const SHOOT_TRIES: usize = 60;
/// At most this many streaks, whatever the model says.
pub const SHOOT_MAX: usize = 6;
/// The random stream.
pub const SHOOTING: &str = "shooting";

/// Which way every streak in a sky travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    /// Heads to the lower left; the tail trails to the upper right.
    LowerLeft,
    /// Heads to the lower right; the tail trails to the upper left.
    LowerRight,
}

/// One placed streak.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub head: Point,
    /// The far end of the tail.
    pub end: Point,
    pub length: f64,
    /// Degrees below horizontal.
    pub angle_deg: f64,
    /// The smallest gap to any obstacle (before the streak itself became one).
    pub clearance: f64,
}

/// The unit vector along the tail for a heading and an angle below horizontal.
fn tail_direction(heading: Heading, angle_deg: f64) -> Point {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    match heading {
        Heading::LowerLeft => (cos, -sin),
        Heading::LowerRight => (-cos, -sin),
    }
}

/// The rotation, in degrees, that points the local +x axis along the tail.
pub fn rotation_deg(heading: Heading, angle_deg: f64) -> f64 {
    match heading {
        Heading::LowerLeft => -angle_deg,
        Heading::LowerRight => 180.0 + angle_deg,
    }
}

/// Place `count` streaks (at most `SHOOT_MAX`): one heading for the whole sky, then for each
/// streak the best of `SHOOT_TRIES` random candidates, or `None` when none has room.
/// Each placed tail becomes an obstacle in `free`.
pub fn plan_shooting(
    seed: u64,
    count: usize,
    free: &mut FreeSpace,
) -> (Heading, Vec<Option<Shot>>) {
    let mut rng = SeededRng::for_layer(seed, SHOOTING, 0, 0);
    let heading = if rng.unit() < 0.5 {
        Heading::LowerLeft
    } else {
        Heading::LowerRight
    };
    let safe = safe_rect();
    let inside = |p: Point| p.0 >= safe.x0 && p.0 <= safe.x1 && p.1 >= safe.y0 && p.1 <= safe.y1;
    let mut heads: Vec<Point> = Vec::new();
    let mut shots = Vec::new();
    for _ in 0..count.min(SHOOT_MAX) {
        let mut best: Option<Shot> = None;
        for _ in 0..SHOOT_TRIES {
            let head = (
                safe.x0 + rng.unit() * (safe.x1 - safe.x0),
                safe.y0 + rng.unit() * (safe.y1 - safe.y0),
            );
            let length = rng.range(SHOOT_TAIL_MIN, SHOOT_TAIL_MAX);
            let angle_deg = rng.range(SHOOT_ANGLE_MIN_DEG, SHOOT_ANGLE_MAX_DEG);
            let (dx, dy) = tail_direction(heading, angle_deg);
            let end = (head.0 + dx * length, head.1 + dy * length);
            if !inside(head) || !inside(end) {
                continue;
            }
            if heads.iter().any(|&h| dist(h, head) < SHOOT_HEAD_SEPARATION) {
                continue;
            }
            let clearance = free.clearance_of_segment(head, end);
            if clearance < SHOOT_CLEARANCE {
                continue;
            }
            if best.is_none_or(|b| clearance > b.clearance) {
                best = Some(Shot {
                    head,
                    end,
                    length,
                    angle_deg,
                    clearance,
                });
            }
        }
        if let Some(shot) = best {
            heads.push(shot.head);
            // The tail becomes an obstacle: a string of circles along it.
            let steps = (shot.length / SHOOT_CLEARANCE).ceil() as usize;
            for k in 0..=steps {
                let t = k as f64 / steps as f64;
                free.add_circle(
                    (
                        shot.head.0 + (shot.end.0 - shot.head.0) * t,
                        shot.head.1 + (shot.end.1 - shot.head.1) * t,
                    ),
                    SHOOT_CLEARANCE,
                );
            }
        }
        shots.push(best);
    }
    (heading, shots)
}

/// Draw the `shooting` layer. Returns the streaks drawn and the streaks dropped for lack of room.
pub fn draw_shooting(
    b: &mut SvgBuilder,
    theme: &Theme,
    model: &SkyModel,
    free: &mut FreeSpace,
) -> (usize, usize) {
    let wanted = (model.shooting_stars as usize).min(SHOOT_MAX);
    let (heading, shots) = plan_shooting(model.seed, wanted, free);
    draw_placed(b, theme, heading, &shots)
}

pub(super) fn draw_placed(
    b: &mut SvgBuilder,
    theme: &Theme,
    heading: Heading,
    shots: &[Option<Shot>],
) -> (usize, usize) {
    let wanted = shots.len();
    // The glow and the tail are white on dark skies and ink on paper.
    let color = if theme.is_dark { "#ffffff" } else { theme.ink };
    let tail_opacity = if theme.is_dark {
        SHOOT_TAIL_OPACITY
    } else {
        SHOOT_TAIL_OPACITY_PAPER
    };
    let halo_id = b.new_id("shoot-halo");
    if shots.iter().any(Option::is_some) {
        b.radial_gradient(
            &halo_id,
            (0.5, 0.5),
            0.5,
            Units::ObjectBoundingBox,
            &[
                Stop::new(0.0, color, SHOOT_HALO_OPACITY),
                Stop::new(1.0, color, 0.0),
            ],
        );
    }
    let mut tails: Vec<Option<String>> = Vec::new();
    for shot in shots {
        tails.push(shot.map(|s| {
            let id = b.new_id("shoot-tail");
            b.linear_gradient(
                &id,
                (0.0, 0.0),
                (s.length, 0.0),
                Units::UserSpaceOnUse,
                &[
                    Stop::new(0.0, color, tail_opacity),
                    Stop::new(1.0, color, 0.0),
                ],
            );
            id
        }));
    }
    let mut drawn = 0;
    b.group(&[("id", "shooting".to_string())], |g| {
        for (i, (shot, tail)) in shots.iter().zip(&tails).enumerate() {
            let (Some(s), Some(tail_id)) = (shot, tail) else {
                continue;
            };
            let w = SHOOT_TAIL_WIDTH / 2.0;
            let mut inner = svg::path(
                &format!("M 0 {} L {} 0 L 0 {} Z", fmt(-w), fmt(s.length), fmt(w)),
                &[("fill", format!("url(#{tail_id})"))],
            );
            inner.push_str(&svg::circle(
                0.0,
                0.0,
                SHOOT_HALO_R,
                &[("fill", format!("url(#{halo_id})"))],
            ));
            inner.push_str(&svg::circle(
                0.0,
                0.0,
                SHOOT_HEAD_R,
                &[("fill", color.to_string())],
            ));
            g.add(&svg::tag(
                "g",
                &[
                    ("id", format!("shoot-{i}")),
                    (
                        "transform",
                        format!(
                            "translate({} {}) rotate({})",
                            fmt(s.head.0),
                            fmt(s.head.1),
                            fmt(rotation_deg(heading, s.angle_deg))
                        ),
                    ),
                    ("opacity", fmt(SHOOT_OPACITY)),
                ],
                Some(&inner),
            ));
            drawn += 1;
        }
    });
    (drawn, wanted - drawn)
}
