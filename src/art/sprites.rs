//! Star sprites: little rounded star characters, one per achievement, floating in free sky.

use crate::layout::free_space::FreeSpace;
use crate::layout::geometry::{MOON_CENTER, MOON_RESERVED_RADIUS};
use crate::layout::{Layout, dist};
use crate::model::{Achievement, Point, SkyModel};
use crate::svg::{self, Stop, SvgBuilder, Units, fmt};
use crate::theme::Theme;

use super::sprite_parts::{
    SPRITE_ACCESSORY_EXTENT, SPRITE_HALO_MULT, SPRITE_HALO_OPACITY, SPRITE_INNER_R, SPRITE_OUTER_R,
    SPRITE_ROUND, accessory, face, in_front, star_shape,
};

/// Extra gap kept around a sprite and its accessory when searching for a free spot.
pub const SPRITE_CLEARANCE: f64 = 8.0;
/// How far from its anchor a sprite may be placed.
pub const SPRITE_MAX_SEARCH: f64 = 170.0;
/// No two sprites are closer than this.
pub const SPRITE_MIN_SEPARATION: f64 = 64.0;
/// The StreakKeeper floats this far below the moon's reserved circle.
pub const STREAKKEEPER_BELOW_MOON: f64 = 30.0;
/// The Cartographer floats at the middle of the canvas.
pub const CANVAS_MIDDLE: Point = (600.0, 300.0);
/// Each sprite searches with its own seed: the sky's seed plus this times its number.
pub const SPRITE_SEED_STEP: u64 = 7919;
/// The soft lantern glow gradient's opacity at the middle (the lantern is the Beacon's).
pub const GLOW_OPACITY: f64 = 0.35;

/// The radius that a sprite and its accessory claim in the free-space search.
pub fn claimed_radius() -> f64 {
    SPRITE_OUTER_R + SPRITE_ACCESSORY_EXTENT + SPRITE_CLEARANCE
}

fn centroid(points: &[Point]) -> Option<Point> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    Some((
        points.iter().map(|p| p.0).sum::<f64>() / n,
        points.iter().map(|p| p.1).sum::<f64>() / n,
    ))
}

/// Where a sprite looks for its spot: its anchor.
pub fn anchor(achievement: Achievement, model: &SkyModel, layout: &Layout) -> Point {
    let by_size = || {
        let mut groups: Vec<&Vec<usize>> = layout.constellations.iter().map(|c| &c.stars).collect();
        groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
        groups
    };
    let middle_of = |group: Option<&&Vec<usize>>| {
        group
            .and_then(|g| centroid(&g.iter().map(|&i| layout.positions[i]).collect::<Vec<_>>()))
            .unwrap_or(CANVAS_MIDDLE)
    };
    match achievement {
        Achievement::Beacon => model
            .stars
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.score.total_cmp(&b.score))
            .and_then(|(i, _)| layout.positions.get(i).copied())
            .unwrap_or(CANVAS_MIDDLE),
        Achievement::Marathon => middle_of(by_size().first()),
        Achievement::Collaborator => {
            let groups = by_size();
            middle_of(groups.get(1).or(groups.first()))
        }
        Achievement::Cartographer => CANVAS_MIDDLE,
        Achievement::StreakKeeper => (
            MOON_CENTER.0,
            MOON_CENTER.1 + MOON_RESERVED_RADIUS + STREAKKEEPER_BELOW_MOON,
        ),
    }
}

/// The title text of a sprite (read by screen readers).
pub fn title(achievement: Achievement, model: &SkyModel) -> String {
    match achievement {
        Achievement::Beacon => "Beacon: your brightest repo".to_string(),
        Achievement::Marathon => format!("Marathon: a {}-day streak", model.longest_streak),
        Achievement::Collaborator => "Collaborator: you build with others".to_string(),
        Achievement::Cartographer => "Cartographer: many languages mapped".to_string(),
        Achievement::StreakKeeper => {
            format!("Streak keeper: {} days and counting", model.current_streak)
        }
    }
}

/// The spots found for each sprite of the model, in order (`None` when it was dropped for
/// lack of room). Every placed sprite is added to `free` as an obstacle.
pub fn place_sprites(
    model: &SkyModel,
    layout: &Layout,
    free: &mut FreeSpace,
) -> Vec<Option<Point>> {
    let mut placed: Vec<Point> = Vec::new();
    model
        .sprites
        .iter()
        .enumerate()
        .map(|(k, &achievement)| {
            let seed = model.seed.wrapping_add(SPRITE_SEED_STEP * (k as u64 + 1));
            let spot = free
                .nearest_fit(
                    anchor(achievement, model, layout),
                    claimed_radius(),
                    SPRITE_MAX_SEARCH,
                    seed,
                )
                .filter(|&p| placed.iter().all(|&q| dist(p, q) >= SPRITE_MIN_SEPARATION));
            if let Some(p) = spot {
                free.add_circle(p, claimed_radius());
                placed.push(p);
            }
            spot
        })
        .collect()
}

/// Draw the `sprites` layer. Returns the sprites drawn and the sprites dropped for lack of room.
pub fn draw_sprites(
    b: &mut SvgBuilder,
    theme: &Theme,
    model: &SkyModel,
    layout: &Layout,
    free: &mut FreeSpace,
    faces: bool,
) -> (usize, usize) {
    let spots = place_sprites(model, layout, free);
    draw_placed(b, theme, model, &spots, faces)
}

pub(super) fn draw_placed(
    b: &mut SvgBuilder,
    theme: &Theme,
    model: &SkyModel,
    spots: &[Option<Point>],
    faces: bool,
) -> (usize, usize) {
    let halo_id = b.new_id("sprite-halo");
    let glow_id = b.new_id("sprite-glow");
    if spots.iter().any(Option::is_some) {
        b.radial_gradient(
            &halo_id,
            (0.5, 0.5),
            0.5,
            Units::ObjectBoundingBox,
            &[
                Stop::new(0.0, theme.sprite, SPRITE_HALO_OPACITY),
                Stop::new(1.0, theme.sprite, 0.0),
            ],
        );
        b.radial_gradient(
            &glow_id,
            (0.5, 0.5),
            0.5,
            Units::ObjectBoundingBox,
            &[
                Stop::new(0.0, theme.accent, GLOW_OPACITY),
                Stop::new(1.0, theme.accent, 0.0),
            ],
        );
    }
    let mut drawn = 0;
    b.group(&[("id", "sprites".to_string())], |g| {
        for (k, (&achievement, spot)) in model.sprites.iter().zip(spots).enumerate() {
            let Some(at) = spot else {
                continue;
            };
            let mut inner = format!("<title>{}</title>", svg::escape(&title(achievement, model)));
            inner.push_str(&svg::circle(
                0.0,
                0.0,
                SPRITE_HALO_MULT * SPRITE_OUTER_R,
                &[("fill", format!("url(#{halo_id})"))],
            ));
            let acc = accessory(theme, achievement, &glow_id);
            if !in_front(achievement) {
                inner.push_str(&acc);
            }
            inner.push_str(&star_shape(
                theme,
                SPRITE_OUTER_R,
                SPRITE_INNER_R,
                SPRITE_ROUND,
            ));
            if faces {
                inner.push_str(&face(theme));
            }
            if in_front(achievement) {
                inner.push_str(&acc);
            }
            g.add(&svg::tag(
                "g",
                &[
                    ("id", format!("sprite-{k}")),
                    (
                        "transform",
                        format!("translate({} {})", fmt(at.0), fmt(at.1)),
                    ),
                ],
                Some(&inner),
            ));
            drawn += 1;
        }
    });
    (drawn, model.sprites.len() - drawn)
}
