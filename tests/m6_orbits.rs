//! Milestone 6, sub-step C: orbit moons.

mod common;

use common::{FIXTURES, THEME_NAMES, options_for, planned};
use git_constellation::art::labels::drawn_labels;
use git_constellation::art::orbits::{
    ORBIT_DOT_OPACITY, ORBIT_DOT_OPACITY_PAPER, ORBIT_DOT_R, ORBIT_LABEL_PAD, ORBIT_RX_MULT,
    ORBIT_RX_RINGED, ORBIT_RY_MULT, ORBIT_RY_RINGED, ellipse_point, orbit_plan,
};
use git_constellation::art::{ArtOptions, sky_svg, sky_svg_with_stats};
use git_constellation::layout::geometry::{Rect, star_radius};
use git_constellation::lint::{ring_radius, svg_hard_checks};
use git_constellation::model::{LabelMode, ThemeName};
use git_constellation::theme::Theme;
use git_constellation::{Layout, Options, SkyModel};

fn sky(fixture: &str, name: ThemeName, mode: LabelMode) -> (SkyModel, Layout, String) {
    let options = Options {
        theme: name,
        labels: mode,
        ..Options::default()
    };
    let (model, layout) = planned(fixture, &options);
    let svg = sky_svg(
        &model,
        &layout,
        &Theme::for_name(name),
        &ArtOptions::default(),
        mode,
    );
    (model, layout, svg)
}

fn label_rects(layout: &Layout, mode: LabelMode) -> Vec<Rect> {
    drawn_labels(&layout.labels, mode)
        .iter()
        .map(|l| l.rect)
        .collect()
}

/// Centers of the dot circles (radius `ORBIT_DOT_R`) in the `moons` layer, in drawing order.
fn dot_centers(svg: &str) -> Vec<(f64, f64)> {
    let start = svg.find("<g id=\"moons\"").expect("a moons layer");
    let end = svg.find("<g id=\"sprites\"").expect("a sprites layer");
    let needle = format!("r=\"{}\"", git_constellation::svg::fmt(ORBIT_DOT_R));
    let number = |tag: &str, name: &str| -> f64 {
        let key = format!(" {name}=\"");
        let at = tag.find(&key).unwrap() + key.len();
        tag[at..at + tag[at..].find('"').unwrap()].parse().unwrap()
    };
    svg[start..end]
        .split("<circle")
        .skip(1)
        .map(|chunk| format!(" {}", chunk.split('>').next().unwrap()))
        .filter(|tag| tag.contains(&needle))
        .map(|tag| (number(&tag, "cx"), number(&tag, "cy")))
        .collect()
}

#[test]
fn only_stars_with_forks_get_an_orbit() {
    let (model, _, svg) = sky("large", ThemeName::Midnight, LabelMode::Major);
    let with_moons: Vec<usize> = (0..model.stars.len())
        .filter(|&i| model.stars[i].orbit_moons > 0)
        .collect();
    assert!(!with_moons.is_empty(), "the large sky has forked stars");
    for i in 0..model.stars.len() {
        assert_eq!(
            svg.contains(&format!("<g id=\"orbit-{i}\"")),
            with_moons.contains(&i),
            "star {i}"
        );
    }
}

#[test]
fn dots_equal_the_moons_minus_the_skipped_sets_and_match_the_stats() {
    for name in THEME_NAMES {
        for fixture in FIXTURES {
            let options = options_for(name);
            let (model, layout) = planned(fixture, &options);
            let (svg, stats) = sky_svg_with_stats(
                &model,
                &layout,
                &Theme::for_name(name),
                &ArtOptions::default(),
                LabelMode::Major,
            );
            let rects = label_rects(&layout, LabelMode::Major);
            let (mut want_dots, mut want_skipped) = (0, 0);
            for (i, star) in model.stars.iter().enumerate() {
                if star.orbit_moons == 0 {
                    continue;
                }
                match orbit_plan(model.seed, i, star, layout.positions[i], &rects).dots {
                    Some(d) => {
                        assert_eq!(d.len(), usize::from(star.orbit_moons));
                        want_dots += d.len();
                    }
                    None => want_skipped += 1,
                }
            }
            assert_eq!(
                (stats.orbit_dots, stats.orbit_sets_skipped),
                (want_dots, want_skipped),
                "{name:?} {fixture}"
            );
            assert_eq!(svg.matches("class=\"orbit-moon\"").count(), want_dots);
        }
    }
}

#[test]
fn dots_lie_on_the_ellipse() {
    let (model, layout, _) = sky("large", ThemeName::Midnight, LabelMode::Major);
    let rects = label_rects(&layout, LabelMode::Major);
    let mut checked = 0;
    for (i, star) in model
        .stars
        .iter()
        .enumerate()
        .filter(|(_, s)| s.orbit_moons > 0)
    {
        let plan = orbit_plan(model.seed, i, star, layout.positions[i], &rects);
        let (sin_t, cos_t) = plan.tilt_deg.to_radians().sin_cos();
        for p in plan.dots.iter().flatten() {
            let (dx, dy) = (p.0 - plan.center.0, p.1 - plan.center.1);
            let (u, v) = (dx * cos_t + dy * sin_t, -dx * sin_t + dy * cos_t);
            let value = (u / plan.rx).powi(2) + (v / plan.ry).powi(2);
            assert!((value - 1.0).abs() < 1e-9, "star {i}: {value}");
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn nothing_of_an_orbit_lies_inside_a_drawn_label() {
    for name in THEME_NAMES {
        for fixture in FIXTURES {
            for mode in [LabelMode::Major, LabelMode::All] {
                let (model, layout, svg) = sky(fixture, name, mode);
                let rects = label_rects(&layout, mode);
                for (i, star) in model
                    .stars
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.orbit_moons > 0)
                {
                    let plan = orbit_plan(model.seed, i, star, layout.positions[i], &rects);
                    for p in plan.runs.iter().flatten().chain(plan.dots.iter().flatten()) {
                        for rect in &rects {
                            assert!(
                                !rect.inflate(ORBIT_LABEL_PAD).contains(*p),
                                "{name:?} {fixture} {mode:?}: star {i}"
                            );
                        }
                    }
                }
                // And the dots that were actually drawn.
                for (x, y) in dot_centers(&svg) {
                    for rect in &rects {
                        assert!(
                            !rect.inflate(ORBIT_LABEL_PAD).contains((x, y)),
                            "{name:?} {fixture} {mode:?}: a drawn dot is in a label"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_founding_star_gets_the_wider_orbit_and_the_others_the_normal_one() {
    let (model, layout, _) = sky("large", ThemeName::Midnight, LabelMode::Major);
    let mut seen = (false, false);
    for (i, star) in model
        .stars
        .iter()
        .enumerate()
        .filter(|(_, s)| s.orbit_moons > 0)
    {
        let plan = orbit_plan(model.seed, i, star, layout.positions[i], &[]);
        let r = star_radius(star.tier);
        let want = if star.founding {
            (ORBIT_RX_RINGED * r, ORBIT_RY_RINGED * r)
        } else {
            (ORBIT_RX_MULT * r, ORBIT_RY_MULT * r)
        };
        assert_eq!((plan.rx, plan.ry), want, "star {i}");
        assert!(
            plan.whole && plan.runs.is_empty(),
            "with no labels the whole ellipse is drawn"
        );
        seen = (seen.0 || star.founding, seen.1 || !star.founding);
    }
    assert!(seen.1, "a normal orbit was seen");
    // A founding star with forks may not exist in a fixture; the rule is also checked directly.
    let mut star = model
        .stars
        .iter()
        .find(|s| s.orbit_moons > 0)
        .unwrap()
        .clone();
    star.founding = true;
    let plan = orbit_plan(1, 0, &star, (600.0, 300.0), &[]);
    assert_eq!(plan.rx, ORBIT_RX_RINGED * star_radius(star.tier));
}

#[test]
fn an_orbit_never_touches_another_stars_body_or_ring() {
    for fixture in FIXTURES {
        let (model, layout, _) = sky(fixture, ThemeName::Midnight, LabelMode::Major);
        for (i, star) in model
            .stars
            .iter()
            .enumerate()
            .filter(|(_, s)| s.orbit_moons > 0)
        {
            let plan = orbit_plan(model.seed, i, star, layout.positions[i], &[]);
            for k in 0..72 {
                let p = ellipse_point(
                    plan.center,
                    plan.rx,
                    plan.ry,
                    plan.tilt_deg,
                    std::f64::consts::TAU * k as f64 / 72.0,
                );
                for (j, other) in model.stars.iter().enumerate().filter(|(j, _)| *j != i) {
                    let clear = ring_radius(other)
                        .unwrap_or(0.0)
                        .max(2.1 * star_radius(other.tier));
                    let d = ((p.0 - layout.positions[j].0).powi(2)
                        + (p.1 - layout.positions[j].1).powi(2))
                    .sqrt();
                    assert!(
                        d > clear,
                        "{fixture}: orbit of star {i} reaches star {j} ({d:.1} <= {clear:.1})"
                    );
                }
            }
        }
    }
}

#[test]
fn without_labels_the_whole_ellipse_is_one_element() {
    let (model, _, svg) = sky("large", ThemeName::Midnight, LabelMode::Off);
    for (i, star) in model
        .stars
        .iter()
        .enumerate()
        .filter(|(_, s)| s.orbit_moons > 0)
    {
        let start = svg.find(&format!("<g id=\"orbit-{i}\"")).unwrap();
        let group = &svg[start..svg[start..].find("</g>\n").map_or(svg.len(), |e| start + e)];
        assert!(
            group.contains("<ellipse") && group.contains("class=\"orbit-path\""),
            "star {i}"
        );
        assert!(!group.contains("<path"), "star {i}: no broken arcs");
        assert_eq!(
            group.matches("class=\"orbit-moon\"").count(),
            usize::from(star.orbit_moons),
            "star {i}"
        );
    }
}

#[test]
fn dot_and_path_styles_follow_the_theme() {
    let (_, _, dark) = sky("large", ThemeName::Midnight, LabelMode::Off);
    assert!(dark.contains(&format!(
        "fill=\"#ffffff\" opacity=\"{}\"",
        git_constellation::svg::fmt(ORBIT_DOT_OPACITY)
    )));
    assert!(
        dark.contains("stroke-dasharray=\"1.5 3\"")
            && dark.contains("stroke-width=\"0.6\"")
            && dark.contains("stroke-opacity=\"0.18\"")
    );
    let paper_theme = Theme::for_name(ThemeName::Paper);
    let (_, _, paper) = sky("large", ThemeName::Paper, LabelMode::Off);
    assert!(paper.contains(&format!(
        "fill=\"{}\" opacity=\"{}\"",
        paper_theme.ink,
        git_constellation::svg::fmt(ORBIT_DOT_OPACITY_PAPER)
    )));
    assert!(paper.contains("stroke-opacity=\"0.25\""));
}

#[test]
fn orbit_gradients_are_shared_and_ids_stay_unique() {
    for name in THEME_NAMES {
        let (model, _, svg) = sky("large", name, LabelMode::Major);
        for check in svg_hard_checks(&svg) {
            assert!(check.passed, "{name:?}: {} {}", check.name, check.detail);
        }
        let gradients = svg.matches("<radialGradient id=\"orbit-halo").count();
        let colors: std::collections::BTreeSet<_> = model
            .stars
            .iter()
            .filter(|s| s.orbit_moons > 0)
            .map(|s| git_constellation::art::stars::star_palette(&Theme::for_name(name), s).glow)
            .collect();
        assert!(
            gradients <= colors.len(),
            "{name:?}: {gradients} gradients for {} colors",
            colors.len()
        );
    }
}

#[test]
fn the_same_sky_gives_the_same_orbits() {
    let a = sky("large", ThemeName::Midnight, LabelMode::Major).2;
    let b = sky("large", ThemeName::Midnight, LabelMode::Major).2;
    assert_eq!(a, b);
}
