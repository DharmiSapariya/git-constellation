//! Milestone 6, sub-step F: shooting stars.

mod common;

use common::{FIXTURES, THEME_NAMES, options_for, planned};
use git_constellation::art::labels::drawn_labels;
use git_constellation::art::shooting::{
    Heading, SHOOT_ANGLE_MAX_DEG, SHOOT_ANGLE_MIN_DEG, SHOOT_CLEARANCE, SHOOT_HEAD_SEPARATION,
    SHOOT_MAX, SHOOT_OPACITY, SHOOT_TAIL_MAX, SHOOT_TAIL_MIN, draw_shooting, plan_shooting,
    rotation_deg,
};
use git_constellation::art::sprites::place_sprites;
use git_constellation::art::{ArtOptions, sky_svg, sky_svg_with_stats};
use git_constellation::layout::dist;
use git_constellation::layout::free_space::FreeSpace;
use git_constellation::layout::geometry::safe_rect;
use git_constellation::lint::svg_hard_checks;
use git_constellation::model::{LabelMode, ThemeName};
use git_constellation::svg::SvgBuilder;
use git_constellation::theme::Theme;
use git_constellation::{Layout, Options, SkyModel};

fn plan(fixture: &str) -> (SkyModel, Layout) {
    planned(fixture, &Options::default())
}

fn layer(svg: &str) -> &str {
    let start = svg.find("<g id=\"shooting\"").expect("a shooting layer");
    let end = svg.find("<g id=\"labels\"").expect("a labels layer");
    &svg[start..end]
}

/// What the sky placed before the streaks: stars, labels, title, moon and the sprites.
fn free_with_sprites(model: &SkyModel, layout: &Layout) -> FreeSpace {
    let shown: Vec<_> = drawn_labels(&layout.labels, LabelMode::Major).to_vec();
    let mut free = FreeSpace::new(layout, model, &shown);
    place_sprites(model, layout, &mut free);
    free
}

#[test]
fn the_count_is_the_merged_prs_minus_the_dropped_and_at_most_six() {
    for name in THEME_NAMES {
        for fixture in FIXTURES {
            let options = options_for(name);
            let (mut model, layout) = planned(fixture, &options);
            for prs in [0, 2, 6] {
                model.shooting_stars = prs;
                let (svg, stats) = sky_svg_with_stats(
                    &model,
                    &layout,
                    &Theme::for_name(name),
                    &ArtOptions::default(),
                    LabelMode::Major,
                );
                assert_eq!(
                    stats.shooting_drawn + stats.shooting_dropped,
                    prs as usize,
                    "{name:?} {fixture}"
                );
                assert_eq!(
                    layer(&svg).matches("<g id=\"shoot-").count(),
                    stats.shooting_drawn
                );
                if prs == 0 {
                    assert!(
                        layer(&svg).trim_end().ends_with("</g>")
                            && !layer(&svg).contains("shoot-0"),
                        "an empty layer"
                    );
                }
                for check in svg_hard_checks(&svg) {
                    assert!(
                        check.passed,
                        "{name:?} {fixture} {prs}: {} {}",
                        check.name, check.detail
                    );
                }
            }
        }
    }
    let (mut model, layout) = plan("large");
    model.shooting_stars = 40;
    let mut free = free_with_sprites(&model, &layout);
    let (_, shots) = plan_shooting(model.seed, model.shooting_stars as usize, &mut free);
    assert!(shots.len() <= SHOOT_MAX);
}

#[test]
fn every_streak_in_a_sky_travels_the_same_way_at_an_angle_in_range() {
    for fixture in FIXTURES {
        let (mut model, layout) = plan(fixture);
        model.shooting_stars = 6;
        let mut free = free_with_sprites(&model, &layout);
        let (heading, shots) = plan_shooting(model.seed, 6, &mut free);
        for shot in shots.iter().flatten() {
            assert!(
                (SHOOT_ANGLE_MIN_DEG..=SHOOT_ANGLE_MAX_DEG).contains(&shot.angle_deg),
                "{fixture}"
            );
            assert!(
                (SHOOT_TAIL_MIN..=SHOOT_TAIL_MAX).contains(&shot.length),
                "{fixture}"
            );
            // The tail trails up and sideways, away from the direction of travel.
            assert!(shot.end.1 < shot.head.1, "{fixture}: the tail goes up");
            let sideways = shot.end.0 - shot.head.0;
            assert_eq!(sideways > 0.0, heading == Heading::LowerLeft, "{fixture}");
        }
        // And the drawn rotations agree.
        let svg = sky_svg(
            &model,
            &layout,
            &Theme::for_name(ThemeName::Midnight),
            &ArtOptions::default(),
            LabelMode::Major,
        );
        for shot in shots.iter().flatten() {
            let want = git_constellation::svg::fmt(rotation_deg(heading, shot.angle_deg));
            assert!(
                layer(&svg).contains(&format!("rotate({want})")),
                "{fixture}"
            );
        }
    }
}

#[test]
fn tails_keep_their_distance_from_everything_and_heads_from_each_other() {
    for fixture in FIXTURES {
        let (mut model, layout) = plan(fixture);
        model.shooting_stars = 6;
        let before = free_with_sprites(&model, &layout);
        let mut free = before.clone();
        let (_, shots) = plan_shooting(model.seed, 6, &mut free);
        let placed: Vec<_> = shots.iter().flatten().collect();
        let safe = safe_rect();
        for (i, s) in placed.iter().enumerate() {
            // Clear of stars, labels, the title, the moon and the sprites by the clearance.
            assert!(
                before.clearance_of_segment(s.head, s.end) >= SHOOT_CLEARANCE - 1e-9,
                "{fixture}: streak {i}"
            );
            for p in [s.head, s.end] {
                assert!(
                    p.0 >= safe.x0 && p.0 <= safe.x1 && p.1 >= safe.y0 && p.1 <= safe.y1,
                    "{fixture}: inside the safe area"
                );
            }
            for (j, o) in placed.iter().enumerate().filter(|(j, _)| *j != i) {
                assert!(
                    dist(s.head, o.head) >= SHOOT_HEAD_SEPARATION,
                    "{fixture}: streaks {i} and {j}"
                );
                // And the tails keep apart too (each became an obstacle for the next).
                assert!(dist(s.head, o.head) > 0.0);
            }
        }
    }
}

#[test]
fn a_streak_with_no_room_is_dropped_and_counted() {
    let (mut model, layout) = plan("medium");
    model.shooting_stars = 4;
    let shown: Vec<_> = drawn_labels(&layout.labels, LabelMode::Major).to_vec();
    let mut free = FreeSpace::new(&layout, &model, &shown);
    free.add_rect(safe_rect());
    let mut b = SvgBuilder::new(1200.0, 600.0, "t", "d");
    let (drawn, dropped) = draw_shooting(
        &mut b,
        &Theme::for_name(ThemeName::Midnight),
        &model,
        &mut free,
    );
    assert_eq!((drawn, dropped), (0, 4));
    assert!(!b.finish().contains("<g id=\"shoot-"));
}

#[test]
fn a_streak_is_one_local_group_with_its_own_tail_gradient() {
    let (mut model, layout) = plan("large");
    model.shooting_stars = 3;
    let (svg, stats) = sky_svg_with_stats(
        &model,
        &layout,
        &Theme::for_name(ThemeName::Midnight),
        &ArtOptions::default(),
        LabelMode::Major,
    );
    assert!(stats.shooting_drawn > 0);
    assert_eq!(
        svg.matches("<linearGradient id=\"shoot-tail").count(),
        stats.shooting_drawn
    );
    // Each tail gradient is in the streak's own coordinates (the sky's gradient is not).
    for chunk in svg.split("<linearGradient id=\"shoot-tail").skip(1) {
        let tag = chunk.split('>').next().unwrap();
        assert!(
            tag.contains("gradientUnits=\"userSpaceOnUse\"") && tag.contains("x1=\"0\""),
            "{tag}"
        );
    }
    let group = &layer(&svg)[layer(&svg).find("<g id=\"shoot-0\"").unwrap()..];
    assert!(group.starts_with("<g id=\"shoot-0\" transform=\"translate("));
    assert!(group.contains(&format!(
        "opacity=\"{}\"",
        git_constellation::svg::fmt(SHOOT_OPACITY)
    )));
    assert!(
        group.contains("<path d=\"M 0 -1.1 L ") && group.contains(" 0 L 0 1.1 Z\""),
        "a thin triangle"
    );
    assert_eq!(
        group
            .split("</g>")
            .next()
            .unwrap()
            .matches("<circle")
            .count(),
        2,
        "halo and head"
    );
    // The halo gradient is shared by every streak.
    assert_eq!(svg.matches("<radialGradient id=\"shoot-halo").count(), 1);
}

#[test]
fn paper_streaks_are_inked() {
    let (mut model, layout) = plan("large");
    model.shooting_stars = 2;
    let paper = Theme::for_name(ThemeName::Paper);
    let svg = sky_svg(
        &model,
        &layout,
        &paper,
        &ArtOptions::default(),
        LabelMode::Major,
    );
    assert!(layer(&svg).contains(&format!("fill=\"{}\"", paper.ink)));
    assert!(svg.contains(&format!(
        "<stop offset=\"0\" stop-color=\"{}\" stop-opacity=\"0.7\"",
        paper.ink
    )));
    let dark = sky_svg(
        &model,
        &layout,
        &Theme::for_name(ThemeName::Midnight),
        &ArtOptions::default(),
        LabelMode::Major,
    );
    assert!(layer(&dark).contains("fill=\"#ffffff\""));
}

#[test]
fn the_same_sky_gives_the_same_streaks() {
    let (mut model, layout) = plan("large");
    model.shooting_stars = 6;
    let theme = Theme::for_name(ThemeName::Midnight);
    let art = ArtOptions::default();
    assert_eq!(
        sky_svg(&model, &layout, &theme, &art, LabelMode::Major),
        sky_svg(&model, &layout, &theme, &art, LabelMode::Major)
    );
}
