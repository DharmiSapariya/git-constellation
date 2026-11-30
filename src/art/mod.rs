//! Art: how each part of the sky looks (never decides data).

pub mod background;
pub mod faces;
pub mod hud;
pub mod labels;
pub mod lines;
pub mod milkyway;
pub mod moon;
pub mod moon_face;
pub mod nebula;
pub mod orbits;
pub mod shooting;
pub mod sprite_parts;
pub mod sprites;
pub mod star_parts;
pub mod stars;

use crate::layout::anchors::SeededRng;
use crate::layout::free_space::FreeSpace;
use crate::layout::geometry::star_radius;
use crate::layout::{Layout, MOON_CENTER, Rect};
use crate::model::{LabelMode, Point, SkyModel};
use crate::rules::MAX_DUST_COUNT;
use crate::svg::SvgBuilder;
use crate::theme::Theme;

/// Random-stream layer names. Each layer has its own stream, so adding randomness
/// to one layer never changes another.
pub const NEBULA: &str = "nebula";
pub const DUST: &str = "dust";
pub const MILKYWAY: &str = "milkyway";
pub const GRAIN: &str = "grain";
pub const FIBERS: &str = "paper-fibers";
pub const STARS: &str = "stars";

/// The seeded random stream for one art layer: the sky's seed, mixed with the
/// layer's name by the hand-written FNV-1a hash.
pub fn layer_rng(seed: u64, layer: &str) -> SeededRng {
    SeededRng::for_layer(seed, layer, 0, 0)
}

/// What a sky drew, and what it had to leave out for lack of room.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SkyStats {
    /// Constellation lines too short to draw.
    pub lines_skipped: usize,
    /// Orbit moons drawn, and stars whose orbit moons were left out (no room beside a label).
    pub orbit_dots: usize,
    pub orbit_sets_skipped: usize,
    /// Sprites drawn and dropped (no free spot), shooting stars drawn and dropped.
    pub sprites_drawn: usize,
    pub sprites_dropped: usize,
    pub shooting_drawn: usize,
    pub shooting_dropped: usize,
}

/// Settings for drawing the sky.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArtOptions {
    pub width: f64,
    pub height: f64,
    /// Film grain (paper theme and others, off by default).
    pub grain: bool,
    /// Faces on the moon, the brightest stars and the sprites (`--no-faces` turns them off).
    pub faces: bool,
}

impl Default for ArtOptions {
    fn default() -> Self {
        ArtOptions {
            width: 1200.0,
            height: 600.0,
            grain: false,
            faces: true,
        }
    }
}

/// Only the background layers: gradient and glow, nebula, dust, the Milky Way,
/// and optional grain. `avoid` lists `(x, y, radius)` of things dust must keep
/// away from (stars, later).
pub fn background_svg(
    model: &SkyModel,
    theme: &Theme,
    options: &ArtOptions,
    avoid: &[(f64, f64, f64)],
) -> String {
    let mut b = SvgBuilder::new(
        options.width,
        options.height,
        &format!("{}'s constellation sky", model.username),
        "A night sky: gradient, nebula, dust and a Milky Way band of contributions.",
    );
    background::draw_sky(&mut b, theme);
    background::draw_nebula(&mut b, theme, model.seed);
    background::draw_dust(
        &mut b,
        theme,
        model.seed,
        model.dust_count.min(MAX_DUST_COUNT),
        avoid,
        &[],
    );
    milkyway::draw_milkyway(&mut b, theme, &model.milkyway, model.seed, avoid, &[]);
    if options.grain {
        background::draw_grain(&mut b, model.seed);
    }
    b.finish()
}

/// The whole sky: the background, then lines, stars, labels and the HUD.
/// `labels` is the label mode (`none` draws no label at all).
pub fn sky_svg(
    model: &SkyModel,
    layout: &Layout,
    theme: &Theme,
    options: &ArtOptions,
    labels: LabelMode,
) -> String {
    compose(model, layout, theme, options, labels, true).0
}

/// The same sky with no text at all (no labels, no HUD). The linter renders this
/// to measure what is behind each label. Dust and Milky Way dots still keep clear
/// of the labels that would be there, so the picture matches the real one.
pub fn sky_svg_without_text(
    model: &SkyModel,
    layout: &Layout,
    theme: &Theme,
    options: &ArtOptions,
    labels: LabelMode,
) -> String {
    compose(model, layout, theme, options, labels, false).0
}

/// Like `sky_svg`, and also says what was drawn and what was left out.
pub fn sky_svg_with_stats(
    model: &SkyModel,
    layout: &Layout,
    theme: &Theme,
    options: &ArtOptions,
    labels: LabelMode,
) -> (String, SkyStats) {
    let (svg, stats, _) = compose(model, layout, theme, options, labels, true);
    (svg, stats)
}

pub(crate) struct Placements {
    pub sprites: Vec<Option<Point>>,
    pub shots: Vec<Option<shooting::Shot>>,
}

pub(crate) fn compose(
    model: &SkyModel,
    layout: &Layout,
    theme: &Theme,
    options: &ArtOptions,
    labels: LabelMode,
    with_text: bool,
) -> (String, SkyStats, Placements) {
    compose_variant(model, layout, theme, options, labels, with_text, false)
}

pub(crate) fn compose_variant(
    model: &SkyModel,
    layout: &Layout,
    theme: &Theme,
    options: &ArtOptions,
    labels: LabelMode,
    with_text: bool,
    card: bool,
) -> (String, SkyStats, Placements) {
    let mut b = SvgBuilder::new(
        options.width,
        options.height,
        &format!("{}'s constellation sky", model.username),
        "A night sky of stars, constellation lines and a Milky Way of contributions.",
    );
    let circles: Vec<(f64, f64, f64)> = model
        .stars
        .iter()
        .zip(&layout.positions)
        .map(|(star, position)| (position.0, position.1, star_radius(star.tier)))
        .collect();
    let shown = labels::drawn_labels(&layout.labels, labels);
    // Dust and band dots keep off the moon too (an "avoid circle" is a star-like keep-out).
    let mut circles = circles;
    circles.push((MOON_CENTER.0, MOON_CENTER.1, moon::MOON_DUST_AVOID_RADIUS));
    let rects: Vec<Rect> = shown.iter().map(|label| label.rect).collect();
    background::draw_sky(&mut b, theme);
    background::draw_nebula(&mut b, theme, model.seed);
    background::draw_dust(
        &mut b,
        theme,
        model.seed,
        model.dust_count.min(MAX_DUST_COUNT),
        &circles,
        &rects,
    );
    milkyway::draw_milkyway(&mut b, theme, &model.milkyway, model.seed, &circles, &rects);
    if options.grain {
        background::draw_grain(&mut b, model.seed);
    }
    let mut stats = SkyStats {
        lines_skipped: lines::draw_lines(&mut b, theme, model, layout),
        ..SkyStats::default()
    };
    stars::draw_stars(
        &mut b,
        theme,
        model,
        &layout.positions,
        &rects,
        options.faces,
    );
    // The characters: orbit moons around stars, then sprites and shooting stars in free sky.
    let mut free = FreeSpace::new(layout, model, shown);
    let (dots, skipped) = orbits::draw_orbits(&mut b, theme, model, layout, &rects);
    (stats.orbit_dots, stats.orbit_sets_skipped) = (dots, skipped);
    let spots = sprites::place_sprites(model, layout, &mut free);
    let (drawn, dropped) = sprites::draw_placed(&mut b, theme, model, &spots, options.faces);
    (stats.sprites_drawn, stats.sprites_dropped) = (drawn, dropped);
    let (heading, shots) =
        shooting::plan_shooting(model.seed, model.shooting_stars as usize, &mut free);
    let (drawn, dropped) = shooting::draw_placed(&mut b, theme, heading, &shots);
    (stats.shooting_drawn, stats.shooting_dropped) = (drawn, dropped);
    if with_text {
        labels::draw_labels(&mut b, theme, &layout.labels, labels);
    }
    if card {
        moon::draw_moon(&mut b, theme, &model.moon, options.faces, with_text);
    } else {
        hud::draw_hud(&mut b, theme, model, options.faces, with_text);
    }
    (
        b.finish(),
        stats,
        Placements {
            sprites: spots,
            shots,
        },
    )
}
