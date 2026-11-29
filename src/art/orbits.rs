//! Orbit moons: tiny dots circling the stars that have forks, on a faint dashed ellipse that
//! breaks off wherever a label is in the way.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use crate::layout::anchors::SeededRng;
use crate::layout::geometry::star_radius;
use crate::layout::{Layout, Rect};
use crate::model::{Point, SkyModel, Star};
use crate::svg::{self, Stop, SvgBuilder, Units, fmt};
use crate::theme::Theme;

use super::stars::star_palette;

// ---- The ellipse, in star radii ----
/// A normal star's orbit: outside the sparkle tips (2.1 r) and the fresh ring (2.5 r).
pub const ORBIT_RX_MULT: f64 = 3.6;
pub const ORBIT_RY_MULT: f64 = 2.6;
/// A star with a founding ring (3.0 r) gets a wider orbit, still inside the 4 r keep-out.
pub const ORBIT_RX_RINGED: f64 = 3.9;
pub const ORBIT_RY_RINGED: f64 = 3.3;
/// The ellipse is turned by a seeded angle within plus or minus this many degrees.
pub const ORBIT_TILT_MAX_DEG: f64 = 35.0;
/// The random stream (one per star).
pub const ORBITS: &str = "orbits";

// ---- Drawing ----
pub const ORBIT_DOT_R: f64 = 1.1;
pub const ORBIT_DOT_OPACITY: f64 = 0.9;
/// A dot's soft halo: its radius, and its opacity at the middle.
pub const ORBIT_DOT_HALO_R: f64 = 3.4;
pub const ORBIT_DOT_HALO_OPACITY: f64 = 0.5;
pub const ORBIT_PATH_OPACITY: f64 = 0.18;
pub const ORBIT_PATH_DASH: &str = "1.5 3";
pub const ORBIT_PATH_WIDTH: f64 = 0.6;
/// On paper the dots and the path are inked.
pub const ORBIT_DOT_OPACITY_PAPER: f64 = 0.8;
pub const ORBIT_PATH_OPACITY_PAPER: f64 = 0.25;

// ---- Keeping clear of labels ----
/// The ellipse is sampled at this many points, to find the stretches that clear every label.
pub const ORBIT_SAMPLES: usize = 72;
/// A stretch shorter than this many points is not drawn.
pub const ORBIT_MIN_ARC_POINTS: usize = 8;
/// Labels' boxes are inflated by this before a dot or a path point may not sit inside them.
pub const ORBIT_LABEL_PAD: f64 = 3.0;
/// The dots can be turned around the ellipse in this many equal steps to find a free spot.
pub const ORBIT_PHASE_TRIES: usize = 16;

/// Everything about one star's orbit that does not depend on drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitPlan {
    pub center: Point,
    pub rx: f64,
    pub ry: f64,
    pub tilt_deg: f64,
    /// True when no label is in the way: the whole ellipse is drawn as one element.
    pub whole: bool,
    /// Otherwise the stretches (consecutive sample points) that clear every label.
    pub runs: Vec<Vec<Point>>,
    /// Where the dots sit, or `None` if no turn of the ring clears every label.
    pub dots: Option<Vec<Point>>,
}

/// The point at parameter `theta` on an ellipse centered at `center`, turned by `tilt_deg`.
pub fn ellipse_point(center: Point, rx: f64, ry: f64, tilt_deg: f64, theta: f64) -> Point {
    let (sin_t, cos_t) = tilt_deg.to_radians().sin_cos();
    let (x, y) = (rx * theta.cos(), ry * theta.sin());
    (
        center.0 + x * cos_t - y * sin_t,
        center.1 + x * sin_t + y * cos_t,
    )
}

fn blocked(point: Point, labels: &[Rect]) -> bool {
    labels
        .iter()
        .any(|label| label.inflate(ORBIT_LABEL_PAD).contains(point))
}

/// Plan one star's orbit: its ellipse, the stretches of it that clear every label, and its dots.
pub fn orbit_plan(
    seed: u64,
    index: usize,
    star: &Star,
    center: Point,
    labels: &[Rect],
) -> OrbitPlan {
    let r = star_radius(star.tier);
    let (rx_mult, ry_mult) = if star.founding {
        (ORBIT_RX_RINGED, ORBIT_RY_RINGED)
    } else {
        (ORBIT_RX_MULT, ORBIT_RY_MULT)
    };
    let (rx, ry) = (rx_mult * r, ry_mult * r);
    let mut rng = SeededRng::for_layer(seed, ORBITS, index as u64, 0);
    let tilt_deg = rng.range(-ORBIT_TILT_MAX_DEG, ORBIT_TILT_MAX_DEG);
    let base = rng.unit() * TAU;

    let samples: Vec<Point> = (0..ORBIT_SAMPLES)
        .map(|k| {
            ellipse_point(
                center,
                rx,
                ry,
                tilt_deg,
                TAU * k as f64 / ORBIT_SAMPLES as f64,
            )
        })
        .collect();
    let in_the_way: Vec<bool> = samples.iter().map(|&p| blocked(p, labels)).collect();
    let whole = !in_the_way.iter().any(|&b| b);
    let mut runs: Vec<Vec<Point>> = Vec::new();
    if let Some(first_blocked) = in_the_way.iter().position(|&b| b) {
        let mut current: Vec<Point> = Vec::new();
        for step in 1..=ORBIT_SAMPLES {
            let k = (first_blocked + step) % ORBIT_SAMPLES;
            if in_the_way[k] {
                if current.len() >= ORBIT_MIN_ARC_POINTS {
                    runs.push(std::mem::take(&mut current));
                }
                current.clear();
            } else {
                current.push(samples[k]);
            }
        }
    }

    let n = usize::from(star.orbit_moons);
    let mut dots = None;
    for turn in 0..ORBIT_PHASE_TRIES {
        let start = base + TAU * turn as f64 / ORBIT_PHASE_TRIES as f64;
        let spots: Vec<Point> = (0..n)
            .map(|k| ellipse_point(center, rx, ry, tilt_deg, start + TAU * k as f64 / n as f64))
            .collect();
        if spots.iter().all(|&p| !blocked(p, labels)) {
            dots = Some(spots);
            break;
        }
    }
    OrbitPlan {
        center,
        rx,
        ry,
        tilt_deg,
        whole,
        runs,
        dots,
    }
}

/// A faint dashed ellipse or arc: the path of one orbit.
fn path_attributes(theme: &Theme) -> Vec<(&'static str, String)> {
    let (color, opacity) = if theme.is_dark {
        (theme.line.0, ORBIT_PATH_OPACITY)
    } else {
        (theme.ink, ORBIT_PATH_OPACITY_PAPER)
    };
    vec![
        ("class", "orbit-path".to_string()),
        ("fill", "none".to_string()),
        ("stroke", color.to_string()),
        ("stroke-width", fmt(ORBIT_PATH_WIDTH)),
        ("stroke-opacity", fmt(opacity)),
        ("stroke-dasharray", ORBIT_PATH_DASH.to_string()),
        ("stroke-linecap", "round".to_string()),
    ]
}

/// Draw the `moons` layer. Returns the dots drawn and the stars whose dots were left out.
pub fn draw_orbits(
    b: &mut SvgBuilder,
    theme: &Theme,
    model: &SkyModel,
    layout: &Layout,
    labels: &[Rect],
) -> (usize, usize) {
    let mut halos: BTreeMap<String, String> = BTreeMap::new();
    let (mut drawn, mut skipped) = (0, 0);
    b.group(&[("id", "moons".to_string())], |g| {
        for (i, star) in model.stars.iter().enumerate() {
            let Some(&at) = layout.positions.get(i).filter(|_| star.orbit_moons > 0) else {
                continue;
            };
            let plan = orbit_plan(model.seed, i, star, at, labels);
            let mut inner = String::new();
            if plan.whole {
                let mut attrs = path_attributes(theme);
                attrs.push((
                    "transform",
                    format!("rotate({} {} {})", fmt(plan.tilt_deg), fmt(at.0), fmt(at.1)),
                ));
                inner.push_str(&svg::ellipse(at.0, at.1, plan.rx, plan.ry, &attrs));
            }
            for run in &plan.runs {
                let d: Vec<String> = run
                    .iter()
                    .enumerate()
                    .map(|(n, p)| {
                        format!(
                            "{} {} {}",
                            if n == 0 { "M" } else { "L" },
                            fmt(p.0),
                            fmt(p.1)
                        )
                    })
                    .collect();
                inner.push_str(&svg::path(&d.join(" "), &path_attributes(theme)));
            }
            match &plan.dots {
                Some(dots) => {
                    let glow = star_palette(theme, star).glow;
                    let halo = if theme.is_dark {
                        Some(
                            halos
                                .entry(glow.clone())
                                .or_insert_with(|| {
                                    let id = g.new_id("orbit-halo");
                                    g.radial_gradient(
                                        &id,
                                        (0.5, 0.5),
                                        0.5,
                                        Units::ObjectBoundingBox,
                                        &[
                                            Stop::new(0.0, &glow, ORBIT_DOT_HALO_OPACITY),
                                            Stop::new(1.0, &glow, 0.0),
                                        ],
                                    );
                                    id
                                })
                                .clone(),
                        )
                    } else {
                        None
                    };
                    for (k, p) in dots.iter().enumerate() {
                        let mut dot = String::new();
                        let (fill, opacity) = match &halo {
                            Some(id) => {
                                dot.push_str(&svg::circle(
                                    p.0,
                                    p.1,
                                    ORBIT_DOT_HALO_R,
                                    &[("fill", format!("url(#{id})"))],
                                ));
                                ("#ffffff", ORBIT_DOT_OPACITY)
                            }
                            None => (theme.ink, ORBIT_DOT_OPACITY_PAPER),
                        };
                        dot.push_str(&svg::circle(
                            p.0,
                            p.1,
                            ORBIT_DOT_R,
                            &[("fill", fill.to_string()), ("opacity", fmt(opacity))],
                        ));
                        inner.push_str(&svg::tag(
                            "g",
                            &[
                                ("class", "orbit-moon".to_string()),
                                ("id", format!("orbit-{i}-{k}")),
                            ],
                            Some(&dot),
                        ));
                        drawn += 1;
                    }
                }
                None => skipped += 1,
            }
            g.add(&svg::tag(
                "g",
                &[("id", format!("orbit-{i}"))],
                Some(&inner),
            ));
        }
    });
    (drawn, skipped)
}
