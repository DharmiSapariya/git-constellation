//! Milestone 6, sub-step E: star sprites.

mod common;

use common::{FIXTURES, THEME_NAMES, options_for, planned};
use git_constellation::art::labels::drawn_labels;
use git_constellation::art::sprite_parts::accessory_name;
use git_constellation::art::sprites::{
    CANVAS_MIDDLE, SPRITE_MIN_SEPARATION, anchor, claimed_radius, draw_sprites, place_sprites,
    title,
};
use git_constellation::art::{ArtOptions, sky_svg, sky_svg_with_stats};
use git_constellation::layout::dist;
use git_constellation::layout::free_space::FreeSpace;
use git_constellation::layout::geometry::{MOON_CENTER, MOON_RESERVED_RADIUS, safe_rect};
use git_constellation::lint::svg_hard_checks;
use git_constellation::model::{Achievement, LabelMode, ThemeName};
use git_constellation::svg::SvgBuilder;
use git_constellation::theme::Theme;
use git_constellation::{Layout, Options, SkyModel};

const ALL: [Achievement; 5] = [
    Achievement::Beacon,
    Achievement::Marathon,
    Achievement::Collaborator,
    Achievement::Cartographer,
    Achievement::StreakKeeper,
];

fn plan(fixture: &str) -> (SkyModel, Layout) {
    planned(fixture, &Options::default())
}

fn sprites_layer(svg: &str) -> &str {
    let start = svg.find("<g id=\"sprites\"").expect("a sprites layer");
    let end = svg.find("<g id=\"shooting\"").expect("a shooting layer");
    &svg[start..end]
}

fn free_for(model: &SkyModel, layout: &Layout) -> FreeSpace {
    let shown: Vec<_> = drawn_labels(&layout.labels, LabelMode::Major).to_vec();
    FreeSpace::new(layout, model, &shown)
}

#[test]
fn the_count_is_the_achievements_minus_the_dropped_on_every_fixture_and_theme() {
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
            assert!(model.sprites.len() <= 3);
            assert_eq!(
                stats.sprites_drawn + stats.sprites_dropped,
                model.sprites.len(),
                "{name:?} {fixture}"
            );
            assert_eq!(
                sprites_layer(&svg).matches("<g id=\"sprite-").count(),
                stats.sprites_drawn
            );
            for check in svg_hard_checks(&svg) {
                assert!(
                    check.passed,
                    "{name:?} {fixture}: {} {}",
                    check.name, check.detail
                );
            }
        }
    }
    let (model, _) = plan("medium");
    assert!(
        !model.sprites.is_empty(),
        "the medium sky has a sprite to look at"
    );
}

#[test]
fn every_sprite_is_clear_of_everything_and_of_the_others() {
    for fixture in ["medium", "large", "edge"] {
        let (mut model, layout) = plan(fixture);
        model.sprites = ALL.to_vec();
        let spots = place_sprites(&model, &layout, &mut free_for(&model, &layout));
        let placed: Vec<_> = spots.iter().flatten().copied().collect();
        assert!(!placed.is_empty(), "{fixture}: at least one of five fits");
        for (i, &p) in placed.iter().enumerate() {
            // Everything except the other sprites.
            assert!(
                free_for(&model, &layout).circle_fits(p, claimed_radius()),
                "{fixture}: sprite {i}"
            );
            for (j, &q) in placed.iter().enumerate().filter(|(j, _)| *j != i) {
                assert!(
                    dist(p, q) >= SPRITE_MIN_SEPARATION,
                    "{fixture}: sprites {i} and {j}"
                );
            }
            assert!(dist(p, MOON_CENTER) >= MOON_RESERVED_RADIUS);
            let safe = safe_rect();
            assert!(p.0 > safe.x0 && p.0 < safe.x1 && p.1 > safe.y0 && p.1 < safe.y1);
        }
    }
}

#[test]
fn a_sprite_with_no_room_is_dropped_and_counted() {
    let (model, layout) = plan("medium");
    let mut free = free_for(&model, &layout);
    free.add_rect(safe_rect());
    let mut b = SvgBuilder::new(1200.0, 600.0, "t", "d");
    let (drawn, dropped) = draw_sprites(
        &mut b,
        &Theme::for_name(ThemeName::Midnight),
        &model,
        &layout,
        &mut free,
        true,
    );
    assert_eq!((drawn, dropped), (0, model.sprites.len()));
    let svg = b.finish();
    assert!(svg.contains("<g id=\"sprites\""));
    assert!(!svg.contains("<g id=\"sprite-"));
}

#[test]
fn each_achievement_gets_its_own_accessory() {
    let (mut model, layout) = plan("large");
    let theme = Theme::for_name(ThemeName::Midnight);
    for achievement in ALL {
        model.sprites = vec![achievement];
        let svg = sky_svg(
            &model,
            &layout,
            &theme,
            &ArtOptions::default(),
            LabelMode::Major,
        );
        let layer = sprites_layer(&svg);
        assert!(
            layer.contains("<g id=\"sprite-0\""),
            "{achievement:?} was placed"
        );
        assert!(
            layer.contains(&format!("class=\"acc-{}\"", accessory_name(achievement))),
            "{achievement:?}"
        );
        let others = ALL
            .iter()
            .filter(|a| **a != achievement)
            .all(|a| !layer.contains(&format!("class=\"acc-{}\"", accessory_name(*a))));
        assert!(others, "{achievement:?} wears only its own accessory");
        let paths = layer.matches("<path").count();
        match achievement {
            // The shape, plus the stem or the ribbon or the trail.
            Achievement::Beacon => assert!(
                layer.contains("<rect") && paths == 3,
                "lantern: {paths} paths"
            ),
            Achievement::Marathon => assert_eq!(paths, 1 + 2 + 1, "shape, two ribbons, the mouth"),
            Achievement::Collaborator => assert_eq!(
                layer.matches("transform=\"translate(").count(),
                2,
                "a second, smaller sprite"
            ),
            Achievement::Cartographer => assert!(
                layer.contains("<rect") && paths == 1 + 1 + 2,
                "map and its two curls"
            ),
            Achievement::StreakKeeper => {
                assert_eq!(layer.matches("translate(").count(), 1 + 3, "three sparks")
            }
        }
    }
}

#[test]
fn no_face_when_faces_are_off() {
    let (mut model, layout) = plan("large");
    model.sprites = ALL[..3].to_vec();
    let theme = Theme::for_name(ThemeName::Midnight);
    let on = sky_svg(
        &model,
        &layout,
        &theme,
        &ArtOptions::default(),
        LabelMode::Major,
    );
    let off = sky_svg(
        &model,
        &layout,
        &theme,
        &ArtOptions {
            faces: false,
            ..ArtOptions::default()
        },
        LabelMode::Major,
    );
    assert!(sprites_layer(&on).contains("<ellipse"), "blush");
    assert!(!sprites_layer(&off).contains("<ellipse"));
    assert!(!sprites_layer(&off).contains("r=\"0.9\""), "no eyes");
    assert!(
        sprites_layer(&off).contains("<g id=\"sprite-0\""),
        "the sprites stay"
    );
}

#[test]
fn a_paper_sprite_has_an_ink_outline_behind_it() {
    let (mut model, layout) = plan("large");
    model.sprites = vec![Achievement::Beacon];
    let paper = Theme::for_name(ThemeName::Paper);
    let svg = sky_svg(
        &model,
        &layout,
        &paper,
        &ArtOptions::default(),
        LabelMode::Major,
    );
    let layer = sprites_layer(&svg);
    assert!(
        layer.contains("stroke-width=\"3.6\"")
            && layer.contains(&format!("stroke=\"{}\"", paper.ink))
    );
    assert!(layer.contains(&format!("fill=\"{}\"", paper.sprite)));
    let dark = sky_svg(
        &model,
        &layout,
        &Theme::for_name(ThemeName::Midnight),
        &ArtOptions::default(),
        LabelMode::Major,
    );
    assert!(!sprites_layer(&dark).contains("stroke-width=\"3.6\""));
}

#[test]
fn anchors_follow_the_achievement() {
    let (model, layout) = plan("large");
    let best = (0..model.stars.len())
        .max_by(|&a, &b| model.stars[a].score.total_cmp(&model.stars[b].score))
        .unwrap();
    assert_eq!(
        anchor(Achievement::Beacon, &model, &layout),
        layout.positions[best]
    );
    assert_eq!(
        anchor(Achievement::Cartographer, &model, &layout),
        CANVAS_MIDDLE
    );
    assert_eq!(
        anchor(Achievement::StreakKeeper, &model, &layout),
        (MOON_CENTER.0, MOON_CENTER.1 + MOON_RESERVED_RADIUS + 30.0)
    );
    let mut sizes: Vec<usize> = layout
        .constellations
        .iter()
        .map(|c| c.stars.len())
        .collect();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    let largest = layout
        .constellations
        .iter()
        .find(|c| c.stars.len() == sizes[0])
        .unwrap();
    let mean = |stars: &[usize]| {
        let n = stars.len() as f64;
        (
            stars.iter().map(|&i| layout.positions[i].0).sum::<f64>() / n,
            stars.iter().map(|&i| layout.positions[i].1).sum::<f64>() / n,
        )
    };
    let marathon = anchor(Achievement::Marathon, &model, &layout);
    let want = mean(&largest.stars);
    assert!((marathon.0 - want.0).abs() < 1e-9 && (marathon.1 - want.1).abs() < 1e-9);
    // With one constellation the Collaborator uses it too; with two it takes the second.
    let one = git_constellation::plan_sky(
        &common::medium_with_languages(&["Rust"]),
        &Options::default(),
    )
    .unwrap();
    assert_eq!(one.1.constellations.len(), 1);
    assert_eq!(
        anchor(Achievement::Collaborator, &one.0, &one.1),
        anchor(Achievement::Marathon, &one.0, &one.1)
    );
    let (small_model, small_layout) = plan("small");
    assert_eq!(small_layout.constellations.len(), 2);
    assert_ne!(
        anchor(Achievement::Collaborator, &small_model, &small_layout),
        anchor(Achievement::Marathon, &small_model, &small_layout)
    );
}

#[test]
fn titles_name_the_achievement_and_the_numbers() {
    let (model, _) = plan("large");
    assert!(
        title(Achievement::Marathon, &model).contains(&format!("{}-day", model.longest_streak))
    );
    assert!(title(Achievement::StreakKeeper, &model).contains(&model.current_streak.to_string()));
    for a in ALL {
        assert!(title(a, &model).starts_with(['B', 'M', 'C', 'S']), "{a:?}");
    }
    let (mut model, layout) = plan("large");
    model.sprites = vec![Achievement::Marathon];
    let svg = sky_svg(
        &model,
        &layout,
        &Theme::for_name(ThemeName::Midnight),
        &ArtOptions::default(),
        LabelMode::Major,
    );
    assert!(sprites_layer(&svg).contains("<title>Marathon: a "));
}

#[test]
fn the_same_sky_gives_the_same_sprites() {
    let (model, layout) = plan("large");
    let theme = Theme::for_name(ThemeName::Midnight);
    let art = ArtOptions::default();
    assert_eq!(
        sky_svg(&model, &layout, &theme, &art, LabelMode::Major),
        sky_svg(&model, &layout, &theme, &art, LabelMode::Major)
    );
}
