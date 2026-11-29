//! Milestone 6, sub-step G: the checks on the characters.

mod common;

use common::{FIXTURES, THEME_NAMES, options_for, planned};
use git_constellation::art::{ArtOptions, SkyStats, sky_svg, sky_svg_with_stats};
use git_constellation::layout::geometry::{MOON_CENTER, Rect};
use git_constellation::layout::labels::{Label, LabelKind};
use git_constellation::lint::{
    EXTRAS_WARN_ABOVE, character_hard_checks, character_soft_checks, drawn_checks, orbit_dots,
    shooting_streaks, sprite_centers,
};
use git_constellation::model::{LabelMode, Mood, Moon, Phase, ThemeName};
use git_constellation::theme::Theme;
use git_constellation::{Layout, Options, SkyModel};

fn full_sky(fixture: &str, name: ThemeName, mode: LabelMode) -> (SkyModel, Layout, String) {
    let options = Options {
        theme: name,
        labels: mode,
        ..Options::default()
    };
    let (mut model, layout) = planned(fixture, &options);
    model.shooting_stars = 6;
    let svg = sky_svg(
        &model,
        &layout,
        &Theme::for_name(name),
        &ArtOptions::default(),
        mode,
    );
    (model, layout, svg)
}

fn label_at(rect: Rect) -> Label {
    Label {
        kind: LabelKind::Caption,
        text: "intruder".to_string(),
        rect,
        font_size: 10.5,
    }
}

fn box_around(p: (f64, f64), half: f64) -> Rect {
    Rect {
        x0: p.0 - half,
        y0: p.1 - half,
        x1: p.0 + half,
        y1: p.1 + half,
    }
}

#[test]
fn the_character_checks_pass_on_every_sky_theme_and_label_mode() {
    for name in THEME_NAMES {
        for fixture in FIXTURES {
            for mode in [LabelMode::Major, LabelMode::All, LabelMode::Off] {
                let (model, layout, svg) = full_sky(fixture, name, mode);
                for c in character_hard_checks(&svg, &model, &layout, mode) {
                    assert!(
                        c.passed,
                        "{name:?} {fixture} {mode:?}: {} {}",
                        c.name, c.detail
                    );
                }
            }
        }
    }
}

#[test]
fn the_checks_really_look_at_the_characters() {
    // The large sky has sprites, streaks and orbit dots to look at.
    let (model, layout, svg) = full_sky("large", ThemeName::Midnight, LabelMode::Major);
    assert!(!sprite_centers(&svg).is_empty());
    assert!(!shooting_streaks(&svg).is_empty());
    assert!(!orbit_dots(&svg).is_empty());
    let stats = {
        let (_, stats) = sky_svg_with_stats(
            &model,
            &layout,
            &Theme::for_name(ThemeName::Midnight),
            &ArtOptions::default(),
            LabelMode::Major,
        );
        stats
    };
    assert_eq!(sprite_centers(&svg).len(), stats.sprites_drawn);
    assert_eq!(shooting_streaks(&svg).len(), stats.shooting_drawn);
    assert_eq!(orbit_dots(&svg).len(), stats.orbit_dots);
}

fn failed(checks: &[git_constellation::lint::Check], name: &str) -> bool {
    checks.iter().any(|c| c.name == name && !c.passed)
}

#[test]
fn a_label_on_a_sprite_a_streak_or_a_dot_is_caught() {
    let (model, layout, svg) = full_sky("large", ThemeName::Midnight, LabelMode::Major);
    let sprite = sprite_centers(&svg)[0];
    let mut bad = layout.clone();
    bad.labels.push(label_at(box_around(sprite, 6.0)));
    assert!(failed(
        &character_hard_checks(&svg, &model, &bad, LabelMode::Major),
        "sprites clear of obstacles"
    ));

    let (head, end) = shooting_streaks(&svg)[0];
    let middle = ((head.0 + end.0) / 2.0, (head.1 + end.1) / 2.0);
    let mut bad = layout.clone();
    bad.labels.push(label_at(box_around(middle, 4.0)));
    assert!(failed(
        &character_hard_checks(&svg, &model, &bad, LabelMode::Major),
        "shooting stars clear of obstacles"
    ));

    let (_, dot) = orbit_dots(&svg)[0];
    let mut bad = layout.clone();
    bad.labels.push(label_at(box_around(dot, 2.0)));
    assert!(failed(
        &character_hard_checks(&svg, &model, &bad, LabelMode::Major),
        "orbit moons clear"
    ));
}

#[test]
fn something_inside_the_moons_circle_is_caught() {
    let (model, layout, svg) = full_sky("medium", ThemeName::Midnight, LabelMode::Major);
    let mut bad = layout.clone();
    bad.labels.push(label_at(box_around(
        (MOON_CENTER.0 + 40.0, MOON_CENTER.1),
        5.0,
    )));
    assert!(failed(
        &character_hard_checks(&svg, &model, &bad, LabelMode::Major),
        "moon area holds only the moon"
    ));
    let mut bad = layout.clone();
    bad.positions[0] = (MOON_CENTER.0 + 10.0, MOON_CENTER.1 + 10.0);
    assert!(failed(
        &character_hard_checks(&svg, &model, &bad, LabelMode::Major),
        "moon area holds only the moon"
    ));
}

#[test]
fn two_sprites_on_top_of_each_other_are_caught() {
    let (model, layout, svg) = full_sky("large", ThemeName::Midnight, LabelMode::Major);
    let first = sprite_centers(&svg)[0];
    // Move the second sprite next to the first (5 px away): they overlap.
    let moved = svg.replacen(
        &format!(
            "translate({} {})",
            git_constellation::svg::fmt(sprite_centers(&svg)[1].0),
            git_constellation::svg::fmt(sprite_centers(&svg)[1].1)
        ),
        &format!(
            "translate({} {})",
            git_constellation::svg::fmt(first.0 + 5.0),
            git_constellation::svg::fmt(first.1)
        ),
        1,
    );
    assert_ne!(moved, svg);
    assert!(failed(
        &character_hard_checks(&moved, &model, &layout, LabelMode::Major),
        "sprites clear of obstacles"
    ));
}

#[test]
fn the_soft_numbers_report_what_was_dropped_and_the_extras() {
    let (model, layout, _) = full_sky("large", ThemeName::Midnight, LabelMode::Major);
    let theme = Theme::for_name(ThemeName::Midnight);
    let art = ArtOptions::default();
    let calm = SkyStats {
        sprites_drawn: 1,
        shooting_drawn: 2,
        orbit_dots: 3,
        ..SkyStats::default()
    };
    let busy = SkyStats {
        sprites_drawn: 3,
        shooting_drawn: 6,
        orbit_dots: EXTRAS_WARN_ABOVE,
        sprites_dropped: 1,
        shooting_dropped: 2,
        orbit_sets_skipped: 1,
        ..SkyStats::default()
    };
    let soft = |stats: &SkyStats| {
        character_soft_checks(&model, &layout, &theme, &art, LabelMode::Major, stats).unwrap()
    };
    let c = soft(&calm);
    assert!(c.iter().all(|x| x.passed), "{c:?}");
    let b = soft(&busy);
    for name in [
        "sprites dropped",
        "shooting stars dropped",
        "orbit-moon sets skipped",
        "extras stay calm",
    ] {
        assert!(b.iter().any(|x| x.name == name && !x.passed), "{name}");
    }
    assert!(
        b.iter()
            .find(|x| x.name == "extras stay calm")
            .unwrap()
            .detail
            .contains("21 extras")
    );
}

#[test]
fn the_moon_face_contrast_is_reported_for_every_phase_and_theme() {
    for name in THEME_NAMES {
        let options = options_for(name);
        let (mut model, layout) = planned("medium", &options);
        let theme = Theme::for_name(name);
        for phase in [
            Phase::New,
            Phase::Crescent,
            Phase::Half,
            Phase::Gibbous,
            Phase::Full,
        ] {
            model.moon = Moon {
                phase,
                mood: Mood::Happy,
            };
            let soft = character_soft_checks(
                &model,
                &layout,
                &theme,
                &ArtOptions::default(),
                LabelMode::Major,
                &SkyStats::default(),
            )
            .unwrap();
            let c = soft
                .iter()
                .find(|c| c.name == "moon face contrast")
                .expect("reported");
            let ratio: f64 = c.detail.split(':').next().unwrap().parse().unwrap();
            println!("moon face contrast {name:?} {phase:?}: {ratio:.2}");
            assert!((1.0..=21.0).contains(&ratio), "{name:?} {phase:?}: {ratio}");
        }
        // With faces off there is nothing to report.
        let off = ArtOptions {
            faces: false,
            ..ArtOptions::default()
        };
        let soft = character_soft_checks(
            &model,
            &layout,
            &theme,
            &off,
            LabelMode::Major,
            &SkyStats::default(),
        )
        .unwrap();
        assert!(!soft.iter().any(|c| c.name == "moon face contrast"));
    }
}

#[test]
fn the_drawn_checks_include_the_character_checks() {
    for name in [ThemeName::Midnight, ThemeName::Paper] {
        let options = options_for(name);
        let (model, layout) = planned("medium", &options);
        let report = drawn_checks(
            &model,
            &layout,
            &Theme::for_name(name),
            &ArtOptions::default(),
            LabelMode::Major,
        )
        .unwrap();
        for wanted in [
            "sprites clear of obstacles",
            "shooting stars clear of obstacles",
            "orbit moons clear",
            "moon area holds only the moon",
        ] {
            assert!(
                report.hard.iter().any(|c| c.name == wanted && c.passed),
                "{name:?}: {wanted}"
            );
        }
        for wanted in [
            "sprites dropped",
            "shooting stars dropped",
            "orbit-moon sets skipped",
            "extras stay calm",
            "moon face contrast",
        ] {
            assert!(
                report.soft.iter().any(|c| c.name == wanted),
                "{name:?}: {wanted}"
            );
        }
    }
}
