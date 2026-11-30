//! Conservative swept bounds. Reserve the maximum possible motion of neighbors so
//! approval does not depend on planning order or which animation phase is visible.
use super::{BOB, TRAVEL};
use crate::art::{Placements, orbits, shooting, sprites};
use crate::layout::free_space::{FREE_STAR_KEEPOUT, point_segment_distance, rect_segment_distance};
use crate::layout::{
    HUD_RECT, LEGEND_RECT, Layout, MOON_CENTER, MOON_RESERVED_RADIUS, Rect, dist, safe_rect,
    star_radius,
};
use crate::model::{Point, SkyModel};

pub(super) enum Owner {
    Sprite(usize),
    Orbit(usize),
    Shot(usize),
}

pub(super) struct Clearance<'a> {
    pub model: &'a SkyModel,
    pub layout: &'a Layout,
    pub labels: &'a [Rect],
    pub extras: &'a Placements,
}

impl Clearance<'_> {
    /// Prove the whole capsule from a to b clear, including SVG rounding margins.
    pub fn fits(&self, owner: Owner, a: Point, b: Point, radius: f64) -> bool {
        let r = radius + 0.05;
        let safe = safe_rect();
        let inside = |p: Point| {
            p.0 - r >= safe.x0 && p.0 + r <= safe.x1 && p.1 - r >= safe.y0 && p.1 + r <= safe.y1
        };
        if !inside(a)
            || !inside(b)
            || point_segment_distance(MOON_CENTER, a, b) <= MOON_RESERVED_RADIUS + r
            || self
                .labels
                .iter()
                .chain([&HUD_RECT, &LEGEND_RECT])
                .any(|rect| rect_segment_distance(rect, a, b) <= r)
        {
            return false;
        }
        for (i, (star, &p)) in self
            .model
            .stars
            .iter()
            .zip(&self.layout.positions)
            .enumerate()
        {
            if matches!(owner, Owner::Orbit(k) if k==i) {
                continue;
            }
            let body = star_radius(star.tier);
            let orbit = if star.orbit_moons > 0 {
                orbits::ORBIT_RX_RINGED * body + orbits::ORBIT_DOT_HALO_R
            } else {
                0.0
            };
            if point_segment_distance(p, a, b) <= r + orbit.max(FREE_STAR_KEEPOUT * body) {
                return false;
            }
        }
        for (i, spot) in self.extras.sprites.iter().enumerate() {
            if matches!(owner, Owner::Sprite(k) if k==i) {
                continue;
            }
            if spot.is_some_and(|p| point_segment_distance(p, a, b) <= r + sprite_extent() + BOB) {
                return false;
            }
        }
        for (i, shot) in self.extras.shots.iter().enumerate() {
            if matches!(owner, Owner::Shot(k) if k==i) {
                continue;
            }
            if let Some(s) = shot {
                // Enclose every point of the neighboring segment by overlapping disks.
                let steps = (s.length / 4.0).ceil() as usize;
                for n in 0..=steps {
                    let t = n as f64 / steps as f64;
                    let p = (
                        s.head.0 + (s.end.0 - s.head.0) * t,
                        s.head.1 + (s.end.1 - s.head.1) * t,
                    );
                    if point_segment_distance(p, a, b) <= r + shooting::SHOOT_HALO_R + TRAVEL + 2.0
                    {
                        return false;
                    }
                }
            }
        }
        true
    }
}

pub(super) fn sprite_extent() -> f64 {
    sprites::claimed_radius() - sprites::SPRITE_CLEARANCE
}

pub(super) fn glyph_fits(at: Point, size: f64) -> bool {
    // Bound the italic glyph, bearings and ascender by two ems in each direction.
    dist(at, MOON_CENTER) + 2.0 * size + 2.0 < MOON_RESERVED_RADIUS
        && HUD_RECT.distance_to_point(at) > 2.0 * size + 2.0
}
