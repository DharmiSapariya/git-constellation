//! Checks on the characters: sprites, shooting stars, orbit moons and the moon's corner must
//! not touch anything they should keep clear of, and the soft numbers report how calm the sky is.

use super::sky::{mean_color, pixmap_of, to_rgb};
use super::{Check, check};
use crate::SkyError;
use crate::art::labels::drawn_labels;
use crate::art::moon::MOON_RADIUS;
use crate::art::moon_face::{FACE_OPACITY_LIT, FACE_OPACITY_UNLIT, face_spec};
use crate::art::shooting::SHOOT_HALO_R;
use crate::art::sprite_parts::{SPRITE_ACCESSORY_EXTENT, SPRITE_OUTER_R};
use crate::art::{ArtOptions, SkyStats, sky_svg_without_text};
use crate::color::{Rgb, contrast_ratio, parse_hex};
use crate::export::svg_to_png;
use crate::layout::free_space::FreeSpace;
use crate::layout::geometry::{HUD_RECT, MOON_CENTER, MOON_RESERVED_RADIUS, Rect, star_radius};
use crate::layout::{Layout, dist};
use crate::lint::ring_radius;
use crate::model::{LabelMode, Point, SkyModel};
use crate::theme::Theme;

/// A sky with more than this many extras (sprites, shooting stars and orbit dots together) is
/// no longer calm: the soft check warns.
pub const EXTRAS_WARN_ABOVE: usize = 12;
/// The footprint of a sprite with its accessory, as a radius.
fn sprite_footprint() -> f64 {
    SPRITE_OUTER_R + SPRITE_ACCESSORY_EXTENT
}

/// The value of ` name="..."` as a number, in a tag's text.
fn number(tag: &str, name: &str) -> Option<f64> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    tag[at..at + tag[at..].find('"')?].parse().ok()
}

/// The two numbers after `translate(`.
fn translate(tag: &str) -> Option<Point> {
    let at = tag.find("translate(")? + "translate(".len();
    let inside = &tag[at..at + tag[at..].find(')')?];
    let mut parts = inside.split_whitespace();
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

fn between<'a>(svg: &'a str, from: &str, to: &str) -> &'a str {
    let start = svg.find(from).unwrap_or(0);
    let end = svg[start..].find(to).map_or(svg.len(), |e| start + e);
    &svg[start..end]
}

/// The center of every sprite in the SVG.
pub fn sprite_centers(svg: &str) -> Vec<Point> {
    between(svg, "<g id=\"sprites\"", "<g id=\"shooting\"")
        .split("<g id=\"sprite-")
        .skip(1)
        .filter_map(|chunk| translate(chunk.split('>').next()?))
        .collect()
}

/// The head and the far end of every shooting star's tail in the SVG.
pub fn shooting_streaks(svg: &str) -> Vec<(Point, Point)> {
    between(svg, "<g id=\"shooting\"", "<g id=\"labels\"")
        .split("<g id=\"shoot-")
        .skip(1)
        .filter_map(|chunk| {
            let tag = chunk.split('>').next()?;
            let head = translate(tag)?;
            let at = tag.find("rotate(")? + "rotate(".len();
            let angle: f64 = tag[at..at + tag[at..].find(')')?].parse().ok()?;
            let after = chunk.split("<path d=\"M 0 ").nth(1)?;
            let length: f64 = after
                .split(" L ")
                .nth(1)?
                .split_whitespace()
                .next()?
                .parse()
                .ok()?;
            let (sin, cos) = angle.to_radians().sin_cos();
            Some((head, (head.0 + length * cos, head.1 + length * sin)))
        })
        .collect()
}

/// Every orbit dot: the star it belongs to and its center.
pub fn orbit_dots(svg: &str) -> Vec<(usize, Point)> {
    between(svg, "<g id=\"moons\"", "<g id=\"sprites\"")
        .split("class=\"orbit-moon\" id=\"orbit-")
        .skip(1)
        .filter_map(|chunk| {
            let star: usize = chunk.split('-').next()?.parse().ok()?;
            let body = chunk.split("</g>").next()?;
            let circle = format!(" {}", body.split("<circle").last()?.split('>').next()?);
            Some((star, (number(&circle, "cx")?, number(&circle, "cy")?)))
        })
        .collect()
}

/// The hard checks on the characters of a drawn sky.
pub fn hard_checks(svg: &str, model: &SkyModel, layout: &Layout, mode: LabelMode) -> Vec<Check> {
    let shown = drawn_labels(&layout.labels, mode);
    let free = FreeSpace::new(layout, model, shown);
    let rects: Vec<Rect> = shown.iter().map(|l| l.rect).collect();
    let in_moon = |p: Point| dist(p, MOON_CENTER) < MOON_RESERVED_RADIUS;

    // Sprites.
    let footprint = sprite_footprint();
    let sprites = sprite_centers(svg);
    let mut sprite_problems = Vec::new();
    for (i, &p) in sprites.iter().enumerate() {
        if !free.circle_fits(p, footprint) {
            sprite_problems.push(format!(
                "sprite {i} touches a star, label, the title, the moon or the edge"
            ));
        }
        for (j, &q) in sprites.iter().enumerate().skip(i + 1) {
            if dist(p, q) < 2.0 * footprint {
                sprite_problems.push(format!("sprites {i} and {j} overlap"));
            }
        }
    }

    // Shooting stars (with the sprites as obstacles too).
    let mut with_sprites = free.clone();
    for &p in &sprites {
        with_sprites.add_circle(p, footprint);
    }
    let mut streak_problems = Vec::new();
    for (i, &(head, end)) in shooting_streaks(svg).iter().enumerate() {
        if with_sprites.clearance_of_segment(head, end) < SHOOT_HALO_R {
            streak_problems.push(format!("shooting star {i} is too close to something"));
        }
    }

    // Orbit dots: clear of labels, the title, the moon and every other star's body and ring.
    let mut dot_problems = Vec::new();
    for (owner, p) in orbit_dots(svg) {
        if rects.iter().any(|r| r.contains(p)) || HUD_RECT.contains(p) || in_moon(p) {
            dot_problems.push(format!(
                "an orbit moon of star {owner} sits on a label, the title or the moon"
            ));
        }
        for (j, other) in model.stars.iter().enumerate().filter(|(j, _)| *j != owner) {
            let clear = ring_radius(other)
                .unwrap_or(0.0)
                .max(2.1 * star_radius(other.tier));
            if layout
                .positions
                .get(j)
                .is_some_and(|&c| dist(p, c) <= clear)
            {
                dot_problems.push(format!("an orbit moon of star {owner} reaches star {j}"));
            }
        }
    }

    // The moon's corner holds only the moon.
    let mut corner = Vec::new();
    for (i, &c) in layout.positions.iter().enumerate() {
        if in_moon(c) {
            corner.push(format!("star {i}"));
        }
    }
    for l in shown {
        if l.rect.distance_to_point(MOON_CENTER) < MOON_RESERVED_RADIUS {
            corner.push(format!("label \"{}\"", l.text));
        }
    }
    corner.extend(
        sprites
            .iter()
            .filter(|&&p| in_moon(p))
            .map(|_| "a sprite".to_string()),
    );
    corner.extend(
        orbit_dots(svg)
            .iter()
            .filter(|(_, p)| in_moon(*p))
            .map(|_| "an orbit moon".to_string()),
    );
    for (head, end) in shooting_streaks(svg) {
        if free_segment_touches_moon(head, end) {
            corner.push("a shooting star".to_string());
        }
    }

    let verdict = |name: &'static str, problems: Vec<String>, ok: String| {
        check(
            name,
            problems.is_empty(),
            if problems.is_empty() {
                ok
            } else {
                problems.join("; ")
            },
        )
    };
    vec![
        verdict(
            "sprites clear of obstacles",
            sprite_problems,
            format!("{} sprites, none touch anything", sprites.len()),
        ),
        verdict(
            "shooting stars clear of obstacles",
            streak_problems,
            "no streak touches a star, label, the title, the moon or a sprite".to_string(),
        ),
        verdict(
            "orbit moons clear",
            dot_problems,
            "no orbit moon sits on a label, the title, the moon or another star".to_string(),
        ),
        verdict(
            "moon area holds only the moon",
            corner,
            "nothing but the moon is inside its reserved circle".to_string(),
        ),
    ]
}

/// True when the segment `head`-`end` enters the moon's reserved circle.
fn free_segment_touches_moon(head: Point, end: Point) -> bool {
    let (dx, dy) = (end.0 - head.0, end.1 - head.1);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= f64::EPSILON {
        0.0
    } else {
        (((MOON_CENTER.0 - head.0) * dx + (MOON_CENTER.1 - head.1) * dy) / length_squared)
            .clamp(0.0, 1.0)
    };
    dist(MOON_CENTER, (head.0 + t * dx, head.1 + t * dy)) < MOON_RESERVED_RADIUS
}

/// The contrast of the moon's face over what is behind it (report only): the face color at its
/// opacity over the mean color of a box around the face in a sky drawn without any face.
fn moon_face_contrast(
    model: &SkyModel,
    layout: &Layout,
    theme: &Theme,
    art: &ArtOptions,
    mode: LabelMode,
) -> Result<f64, SkyError> {
    let bare = ArtOptions {
        faces: false,
        ..*art
    };
    let svg = sky_svg_without_text(model, layout, theme, &bare, mode);
    let pixmap = pixmap_of(&svg_to_png(&svg, 1.0)?)?;
    let spec = face_spec(model.moon.phase);
    let (fx, cy, r) = (
        MOON_CENTER.0 + spec.dx * MOON_RADIUS,
        MOON_CENTER.1,
        MOON_RADIUS,
    );
    let area = Rect {
        x0: fx - 0.55 * r * spec.scale,
        y0: cy - 0.1 * r,
        x1: fx + 0.55 * r * spec.scale,
        y1: cy + 0.4 * r,
    };
    let behind = mean_color(&pixmap, &area).unwrap_or((0.0, 0.0, 0.0));
    let (color, opacity) = match (spec.on_unlit, theme.is_dark) {
        (true, true) => (theme.text, FACE_OPACITY_UNLIT),
        (true, false) => (theme.ink, FACE_OPACITY_UNLIT),
        (false, _) => (theme.ink, FACE_OPACITY_LIT),
    };
    let ink = parse_hex(color).unwrap_or(Rgb { r: 0, g: 0, b: 0 });
    let blend = |c: u8, b: f64| f64::from(c) * opacity + b * (1.0 - opacity);
    let face = to_rgb((
        blend(ink.r, behind.0),
        blend(ink.g, behind.1),
        blend(ink.b, behind.2),
    ));
    Ok(contrast_ratio(face, to_rgb(behind)))
}

/// The soft numbers about the characters: what was dropped, how many extras, the moon face.
pub fn soft_checks(
    model: &SkyModel,
    layout: &Layout,
    theme: &Theme,
    art: &ArtOptions,
    mode: LabelMode,
    stats: &SkyStats,
) -> Result<Vec<Check>, SkyError> {
    let extras = stats.sprites_drawn + stats.shooting_drawn + stats.orbit_dots;
    let mut checks = vec![
        check(
            "sprites dropped",
            stats.sprites_dropped == 0,
            format!(
                "{} dropped, {} drawn",
                stats.sprites_dropped, stats.sprites_drawn
            ),
        ),
        check(
            "shooting stars dropped",
            stats.shooting_dropped == 0,
            format!(
                "{} dropped, {} drawn",
                stats.shooting_dropped, stats.shooting_drawn
            ),
        ),
        check(
            "orbit-moon sets skipped",
            stats.orbit_sets_skipped == 0,
            format!(
                "{} skipped, {} dots drawn",
                stats.orbit_sets_skipped, stats.orbit_dots
            ),
        ),
        check(
            "extras stay calm",
            extras <= EXTRAS_WARN_ABOVE,
            format!(
                "{extras} extras: {} sprites, {} shooting stars, {} orbit dots (calm up to {EXTRAS_WARN_ABOVE})",
                stats.sprites_drawn, stats.shooting_drawn, stats.orbit_dots
            ),
        ),
    ];
    if art.faces {
        let ratio = moon_face_contrast(model, layout, theme, art, mode)?;
        checks.push(check(
            "moon face contrast",
            true,
            format!("{ratio:.2}:1 (report only)"),
        ));
    }
    Ok(checks)
}
