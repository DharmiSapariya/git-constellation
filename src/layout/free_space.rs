//! Free space in the sky: where a sprite or a shooting star can go without touching a star,
//! a label, the title or the moon. Pure and deterministic; it decides nothing about the layout.

use super::anchors::SeededRng;
use super::labels::Label;
use super::{
    HUD_RECT, Layout, MOON_CENTER, MOON_RESERVED_RADIUS, Rect, dist, safe_rect, segment_hits_rect,
    star_radius,
};
use crate::model::{Point, SkyModel};

/// A star keeps this many of its radii clear (the same keep-out the dust uses).
pub const FREE_STAR_KEEPOUT: f64 = 4.0;
/// Every drawn label's box and the HUD box are inflated by these before they count as obstacles.
pub const FREE_LABEL_PAD: f64 = 6.0;
pub const FREE_HUD_PAD: f64 = 8.0;
/// `nearest_fit` looks at rings this far apart, with this many angles per ring.
pub const FREE_STEP: f64 = 12.0;
pub const FREE_ANGLES: usize = 16;
/// The name of the random stream `nearest_fit` uses (it only offsets each ring's angles).
pub const FREE_LAYER: &str = "free";

/// The things that must stay clear, and the safe area everything must lie inside.
#[derive(Debug, Clone)]
pub struct FreeSpace {
    circles: Vec<(Point, f64)>,
    rects: Vec<Rect>,
    safe: Rect,
}

/// Distance from point `p` to the segment `a`-`b`.
pub(crate) fn point_segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    if length_squared <= f64::EPSILON {
        return dist(p, a);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_squared).clamp(0.0, 1.0);
    dist(p, (a.0 + t * dx, a.1 + t * dy))
}

/// Distance from a rectangle to the segment `a`-`b` (0 if they touch).
pub(crate) fn rect_segment_distance(rect: &Rect, a: Point, b: Point) -> f64 {
    if segment_hits_rect(a, b, rect) {
        return 0.0;
    }
    let corners = [
        (rect.x0, rect.y0),
        (rect.x1, rect.y0),
        (rect.x1, rect.y1),
        (rect.x0, rect.y1),
    ];
    corners
        .iter()
        .map(|&c| point_segment_distance(c, a, b))
        .fold(
            rect.distance_to_point(a).min(rect.distance_to_point(b)),
            f64::min,
        )
}

impl FreeSpace {
    /// The obstacles of a finished layout: every star's keep-out circle, every drawn label's
    /// box, the title box and the moon's reserved circle.
    pub fn new(layout: &Layout, model: &SkyModel, labels_shown: &[Label]) -> FreeSpace {
        let mut free = FreeSpace {
            circles: Vec::new(),
            rects: Vec::new(),
            safe: safe_rect(),
        };
        for (star, position) in model.stars.iter().zip(&layout.positions) {
            free.add_circle(*position, FREE_STAR_KEEPOUT * star_radius(star.tier));
        }
        for label in labels_shown {
            free.add_rect(label.rect.inflate(FREE_LABEL_PAD));
        }
        free.add_rect(HUD_RECT.inflate(FREE_HUD_PAD));
        free.add_circle(MOON_CENTER, MOON_RESERVED_RADIUS);
        free
    }

    /// Something else that must stay clear (a placed sprite, say).
    pub fn add_circle(&mut self, center: Point, radius: f64) {
        self.circles.push((center, radius));
    }

    pub fn add_rect(&mut self, rect: Rect) {
        self.rects.push(rect);
    }

    /// True when a circle of this radius at `center` lies fully inside the safe area and
    /// touches no obstacle.
    pub fn circle_fits(&self, center: Point, radius: f64) -> bool {
        let inside = center.0 - radius >= self.safe.x0
            && center.0 + radius <= self.safe.x1
            && center.1 - radius >= self.safe.y0
            && center.1 + radius <= self.safe.y1;
        inside
            && self
                .circles
                .iter()
                .all(|&(c, r)| dist(center, c) >= r + radius)
            && self
                .rects
                .iter()
                .all(|rect| rect.distance_to_point(center) >= radius)
    }

    /// The smallest gap between the segment `a`-`b` and any obstacle (infinite if there are
    /// none; 0 if the segment touches one).
    pub fn clearance_of_segment(&self, a: Point, b: Point) -> f64 {
        let mut best = f64::INFINITY;
        for &(c, r) in &self.circles {
            best = best.min(point_segment_distance(c, a, b) - r);
        }
        for rect in &self.rects {
            best = best.min(rect_segment_distance(rect, a, b));
        }
        best
    }

    /// The nearest place to `anchor` where a circle of `radius` fits: the anchor itself, then
    /// rings `FREE_STEP` apart out to `max_distance`, each with `FREE_ANGLES` angles whose start
    /// is offset by the seed. `None` when nothing fits.
    pub fn nearest_fit(
        &self,
        anchor: Point,
        radius: f64,
        max_distance: f64,
        seed: u64,
    ) -> Option<Point> {
        if self.circle_fits(anchor, radius) {
            return Some(anchor);
        }
        let mut rng = SeededRng::for_layer(seed, FREE_LAYER, 0, 0);
        let rings = (max_distance / FREE_STEP).floor() as usize;
        let slice = std::f64::consts::TAU / FREE_ANGLES as f64;
        for ring in 1..=rings {
            let reach = ring as f64 * FREE_STEP;
            let offset = rng.unit() * slice;
            for step in 0..FREE_ANGLES {
                let angle = offset + step as f64 * slice;
                let at = (
                    anchor.0 + reach * angle.cos(),
                    anchor.1 + reach * angle.sin(),
                );
                if self.circle_fits(at, radius) {
                    return Some(at);
                }
            }
        }
        None
    }
}
