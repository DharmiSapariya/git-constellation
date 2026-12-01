//! Attach motion to ranges of generated XML. The renderer copies the original
//! elements verbatim, including their accessibility text and placement transforms.
use super::clearance::{Clearance, Owner, glyph_fits, sprite_extent};
use super::*;
use crate::art::{
    Placements,
    moon::MOON_RADIUS,
    moon_face::{Z_FIRST, Z_SECOND},
    orbits::{self, ellipse_point},
    shooting::SHOOT_HALO_R,
};
use crate::layout::{Layout, MOON_CENTER, Rect};
use crate::model::SkyModel;
use crate::{SkyError, theme::Theme};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use usvg::roxmltree::{Document, Node};

type Nodes<'a> = BTreeMap<&'a str, Node<'a, 'a>>;

fn contents(node: Node<'_, '_>) -> Option<Range<usize>> {
    // Keep the accessible name on the placement group when its artwork moves.
    let mut elements = node
        .children()
        .filter(|n| n.is_element() && !n.has_tag_name("title"));
    let first = elements.next()?.range();
    Some(first.start..elements.next_back().map_or(first.end, |n| n.range().end))
}

impl Timeline {
    pub(crate) fn prepare(
        reference: String,
        model: &SkyModel,
        layout: &Layout,
        theme: &Theme,
        labels: &[Rect],
        extras: &Placements,
    ) -> Result<Self, SkyError> {
        let doc = Document::parse(&reference).map_err(|e| SkyError::Render(e.to_string()))?;
        let ids: Nodes = doc
            .descendants()
            .filter_map(|n| Some((n.attribute("id")?, n)))
            .collect();
        let mut sky = Self {
            reference: String::new(),
            tracks: Vec::new(),
        };
        // Ambient layers breathe independently without shifting label geometry.
        for (index, name) in ["milkyway", "nebula"].into_iter().enumerate() {
            if let Some(node) = ids.get(name) {
                sky.pulse(
                    node.range(),
                    model.seed,
                    "atmosphere",
                    index,
                    (Pose::new(0., 0., 0.58), Pose::new(0., 0., 1.)),
                    false,
                );
            }
        }
        sky.stars(&ids, model, theme);
        sky.moon(&ids, model.seed);
        let space = Clearance {
            layout,
            model,
            labels,
            extras,
        };
        sky.characters(&ids, &space);
        sky.orbits(&ids, &space, theme);
        sky.tracks.sort_by_key(|t| t.range.start);
        if sky
            .tracks
            .windows(2)
            .any(|ts| ts[0].range.end > ts[1].range.start)
        {
            return Err(SkyError::Render("overlapping animation groups".into()));
        }
        sky.reference = reference;
        Ok(sky)
    }

    fn stars(&mut self, ids: &Nodes, model: &SkyModel, theme: &Theme) {
        let mut ranked: Vec<_> = model
            .stars
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.dormant)
            .map(|(i, _)| {
                (
                    SeededRng::for_layer(model.seed, "twinkle-rank", i as u64, 0).unit(),
                    i,
                )
            })
            .collect();
        ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(_, i) in ranked.iter().take(TWINKLES) {
            let Some(group) = ids.get(format!("star-{i}").as_str()) else {
                continue;
            };
            let mut halos = group.children().filter(Node::is_element).take_while(|n| {
                n.attribute("fill")
                    .is_some_and(|f| f.starts_with("url(#halo-") || f.starts_with("url(#wash"))
            });
            if let Some(first) = halos.next() {
                let range = first.range().start..halos.last().unwrap_or(first).range().end;
                self.fade(
                    range,
                    model.seed,
                    "twinkle",
                    i,
                    if theme.is_dark { 0.28 } else { 0.65 },
                    true,
                );
            }
        }
        for (i, _) in model
            .stars
            .iter()
            .enumerate()
            .filter(|(_, s)| s.fresh && !s.founding && !s.dormant)
        {
            if let Some(ring) = ids
                .get(format!("star-{i}").as_str())
                .and_then(|n| n.children().find(|c| c.has_attribute("stroke-dasharray")))
            {
                self.fade(ring.range(), model.seed, "fresh", i, 0.75, false);
            }
        }
    }

    fn fade(
        &mut self,
        range: Range<usize>,
        seed: u64,
        kind: &str,
        i: usize,
        low: f64,
        short: bool,
    ) {
        self.pulse(
            range,
            seed,
            kind,
            i,
            (Pose::new(0., 0., low), Pose::new(0., 0., 1.)),
            short,
        );
    }

    fn moon(&mut self, ids: &Nodes, seed: u64) {
        if let Some(halo) = ids.get("moon-character").and_then(|n| {
            n.children().find(|c| {
                c.attribute("fill")
                    .is_some_and(|f| f.starts_with("url(#moon-halo"))
            })
        }) {
            self.fade(halo.range(), seed, "moon-halo", 0, 0.55, false);
        }
        for (i, (dx, dy, size, _)) in [Z_FIRST, Z_SECOND].into_iter().enumerate() {
            let at = (
                MOON_CENTER.0 + dx * MOON_RADIUS,
                MOON_CENTER.1 + dy * MOON_RADIUS,
            );
            if !glyph_fits(at, size) {
                continue;
            }
            if let Some(z) = ids.get(format!("moon-z{}", i + 1).as_str()) {
                self.pulse(
                    z.range(),
                    seed,
                    "sleep",
                    i,
                    (Pose::new(0., 0., 1.), Pose::new(0., -2., 1.)),
                    false,
                );
            }
        }
    }

    fn characters(&mut self, ids: &Nodes, space: &Clearance) {
        for (i, p) in space.extras.sprites.iter().enumerate() {
            let (Some(p), Some(group)) = (p, ids.get(format!("sprite-{i}").as_str())) else {
                continue;
            };
            let Some(range) = contents(*group) else {
                continue;
            };
            if let Some(d) = [BOB, 1., 0.5].into_iter().find(|d| {
                space.fits(
                    Owner::Sprite(i),
                    (p.0, p.1 - d),
                    (p.0, p.1 + d),
                    sprite_extent(),
                )
            }) {
                self.pulse(
                    range,
                    space.model.seed,
                    "bob",
                    i,
                    (Pose::new(0., -d, 1.), Pose::new(0., d, 1.)),
                    true,
                );
            }
        }
        let mut accepted = 0;
        let delay =
            (SeededRng::for_layer(space.model.seed, "pass", 0, 0).unit() * 600.).floor() / 100.;
        for (i, s) in space.extras.shots.iter().enumerate() {
            let (Some(s), Some(range)) = (
                s,
                ids.get(format!("shoot-{i}").as_str())
                    .and_then(|n| contents(*n)),
            ) else {
                continue;
            };
            let travel = (1..=TRAVEL as usize).rev().map(|d| d as f64).find(|d| {
                let t = d / s.length;
                let ahead = (
                    s.head.0 + (s.head.0 - s.end.0) * t,
                    s.head.1 + (s.head.1 - s.end.1) * t,
                );
                space.fits(Owner::Shot(i), ahead, s.end, SHOOT_HALO_R)
            });
            if let Some(d) = travel {
                let keys = [
                    (0., 0., 0.),
                    (0.08, 1. / 3., 0.85),
                    (0.16, 2. / 3., 1.),
                    (0.24, 1., 0.),
                    (1., 1., 0.),
                ]
                .map(|(phase, travel, alpha)| (phase, Pose::new(-d * travel, 0., alpha)))
                .to_vec();
                self.tracks.push(Track {
                    range,
                    period: LOOP_SECONDS,
                    delay: (delay + 3. * f64::from(accepted)) % LOOP_SECONDS,
                    keys,
                });
                accepted += 1;
                if accepted == 2 {
                    break;
                }
            }
        }
    }

    fn orbits(&mut self, ids: &Nodes, space: &Clearance, theme: &Theme) {
        for (i, (star, &center)) in space
            .model
            .stars
            .iter()
            .zip(&space.layout.positions)
            .enumerate()
        {
            if star.orbit_moons == 0 {
                continue;
            }
            let plan = orbits::orbit_plan(space.model.seed, i, star, center, space.labels);
            let Some(dots) = plan.dots.filter(|_| plan.whole) else {
                continue;
            };
            let radius = if theme.is_dark {
                orbits::ORBIT_DOT_HALO_R
            } else {
                orbits::ORBIT_DOT_R
            };
            let mut tracks = Vec::new();
            for (k, p) in dots.iter().enumerate() {
                let Some(group) = ids.get(format!("orbit-{i}-{k}").as_str()) else {
                    break;
                };
                let (sin, cos) = plan.tilt_deg.to_radians().sin_cos();
                let (dx, dy) = (p.0 - center.0, p.1 - center.1);
                let start =
                    ((-dx * sin + dy * cos) / plan.ry).atan2((dx * cos + dy * sin) / plan.rx);
                // Every third M6 sample: at the largest radius the chord deviates <0.3px.
                let steps = orbits::ORBIT_SAMPLES / 3;
                let mut keys = Vec::with_capacity(steps + 1);
                let mut previous = *p;
                for step in 0..=steps {
                    let phase = step as f64 / steps as f64;
                    let at =
                        ellipse_point(center, plan.rx, plan.ry, plan.tilt_deg, start + TAU * phase);
                    if !space.fits(Owner::Orbit(i), previous, at, radius) {
                        break;
                    }
                    keys.push((phase, Pose::new(at.0 - p.0, at.1 - p.1, 1.)));
                    previous = at;
                }
                if keys.len() != steps + 1 {
                    break;
                }
                tracks.push(Track {
                    range: group.range(),
                    period: LOOP_SECONDS,
                    delay: 0.,
                    keys,
                });
            }
            if tracks.len() == dots.len() {
                self.tracks.extend(tracks);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::{ArtOptions, compose, labels};
    use crate::model::{LabelMode, ThemeName};
    use crate::{Activity, Options, plan_sky};

    #[test]
    fn moving_orbits_and_passes_follow_the_static_geometry() {
        let activity =
            Activity::from_json(include_str!("../../tests/fixtures/large.json")).unwrap();
        let mut witnessed = [false; 4]; // complete orbit, partial fallback, left and right heading
        for seed in 1..=16 {
            let options = Options {
                seed: Some(seed),
                ..Default::default()
            };
            let (mut model, layout) = plan_sky(&activity, &options).unwrap();
            model.shooting_stars = 6;
            let theme = Theme::for_name(ThemeName::Midnight);
            for mode in [LabelMode::Major, LabelMode::Off] {
                let rects: Vec<_> = labels::drawn_labels(&layout.labels, mode)
                    .iter()
                    .map(|l| l.rect)
                    .collect();
                let (reference, _, extras) =
                    compose(&model, &layout, &theme, &ArtOptions::default(), mode, true);
                let sky =
                    Timeline::prepare(reference, &model, &layout, &theme, &rects, &extras).unwrap();
                let doc = Document::parse(&sky.reference).unwrap();
                let ids: Nodes = doc
                    .descendants()
                    .filter_map(|n| Some((n.attribute("id")?, n)))
                    .collect();
                for (i, star) in model
                    .stars
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.orbit_moons > 0)
                {
                    let at = layout.positions[i];
                    let plan = orbits::orbit_plan(model.seed, i, star, at, &rects);
                    for (k, p) in plan.dots.iter().flatten().enumerate() {
                        let range = ids[format!("orbit-{i}-{k}").as_str()].range();
                        let moving = sky.tracks.iter().find(|t| t.range == range);
                        if !plan.whole {
                            assert!(moving.is_none());
                            witnessed[1] = true;
                        }
                        if let Some(track) = moving {
                            assert!(track.sample(0.).offset.0.abs() < 1e-8);
                            let half = track.sample(3.).offset;
                            assert!((half.0 - 2. * (at.0 - p.0)).abs() < 1e-8);
                            assert!((half.1 - 2. * (at.1 - p.1)).abs() < 1e-8);
                            let mid = track.sample(0.125).offset;
                            assert!((mid.0 - track.sample(0.25).offset.0 / 2.).abs() < 1e-8);
                            witnessed[0] = true;
                        }
                    }
                }
                let mut count = 0;
                for (i, shot) in extras.shots.iter().enumerate() {
                    let Some(s) = shot else {
                        continue;
                    };
                    let range = contents(ids[format!("shoot-{i}").as_str()]).unwrap();
                    if let Some(track) = sky.tracks.iter().find(|t| t.range == range) {
                        count += 1;
                        let p = track.sample(0.16 * track.period - track.delay);
                        let unit = (
                            (s.end.0 - s.head.0) / s.length,
                            (s.end.1 - s.head.1) / s.length,
                        );
                        let travel = (unit.0 * p.offset.0, unit.1 * p.offset.0);
                        assert!(travel.0 * unit.0 + travel.1 * unit.1 < 0.);
                        assert!(p.alpha > 0.99);
                        witnessed[if unit.0 < 0. { 2 } else { 3 }] = true;
                    }
                }
                assert!(count <= 2);
            }
            if witnessed.iter().all(|v| *v) {
                break;
            }
        }
        assert_eq!(witnessed, [true; 4]);
    }
}
