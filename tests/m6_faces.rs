//! Milestone 6, sub-step D: kawaii faces on the three brightest stars.

mod common;

use common::{FIXTURES, THEME_NAMES, options_for, planned};
use git_constellation::art::faces::{
    FACE_BLUSH_DX, FACE_BLUSH_DY, FACE_BLUSH_RX, FACE_BLUSH_RY, FACE_CORE_MULT, FACE_COUNT,
    FACE_EYE_DX, FACE_EYE_DY, FACE_EYE_R, FACE_MOUTH_DIP, FACE_MOUTH_DY, FACE_MOUTH_HALF,
    face_stars, star_face,
};
use git_constellation::art::{ArtOptions, sky_svg};
use git_constellation::model::{LabelMode, ThemeName, Tier};
use git_constellation::theme::Theme;

fn render(fixture: &str, name: ThemeName, faces: bool) -> (git_constellation::SkyModel, String) {
    let (model, layout) = planned(fixture, &options_for(name));
    let svg = sky_svg(
        &model,
        &layout,
        &Theme::for_name(name),
        &ArtOptions {
            faces,
            ..ArtOptions::default()
        },
        LabelMode::Major,
    );
    (model, svg)
}

fn star_lines(svg: &str) -> Vec<&str> {
    svg.lines()
        .filter(|l| l.starts_with("<g id=\"star-"))
        .collect()
}

#[test]
fn exactly_the_top_three_eligible_stars_wear_a_face() {
    for name in THEME_NAMES {
        for fixture in FIXTURES {
            let (model, svg) = render(fixture, name, true);
            let eligible = model
                .stars
                .iter()
                .filter(|s| s.tier >= Tier::Four && !s.dormant && !s.borrowed)
                .count();
            let faced = face_stars(&model);
            assert_eq!(faced.len(), FACE_COUNT.min(eligible), "{name:?} {fixture}");
            assert_eq!(
                svg.matches("class=\"star-face\"").count(),
                faced.len(),
                "{name:?} {fixture}"
            );
            for (i, line) in star_lines(&svg).iter().enumerate() {
                assert_eq!(
                    line.contains("class=\"star-face\""),
                    faced.contains(&i),
                    "{name:?} {fixture} star {i}"
                );
            }
        }
    }
}

#[test]
fn the_faces_go_to_the_highest_scores_and_ties_go_to_the_first_name() {
    let (model, _) = render("large", ThemeName::Midnight, true);
    let faced = face_stars(&model);
    assert_eq!(faced.len(), 3);
    let scores: Vec<f64> = faced.iter().map(|&i| model.stars[i].score).collect();
    assert!(
        scores.windows(2).all(|w| w[0] >= w[1]),
        "best first: {scores:?}"
    );
    let floor = scores[2];
    for (i, s) in model.stars.iter().enumerate() {
        if s.tier >= Tier::Four && !s.dormant && !s.borrowed && !faced.contains(&i) {
            assert!(s.score <= floor, "{} outscores a faced star", s.repo);
        }
    }
    // A tie: two eligible stars with equal scores are told apart by repo name.
    let mut tied = model.clone();
    let eligible: Vec<usize> = (0..tied.stars.len())
        .filter(|&i| {
            tied.stars[i].tier >= Tier::Four && !tied.stars[i].dormant && !tied.stars[i].borrowed
        })
        .collect();
    for &i in &eligible {
        tied.stars[i].score = 5.0;
    }
    let picked = face_stars(&tied);
    let mut names: Vec<&str> = eligible
        .iter()
        .map(|&i| tied.stars[i].repo.as_str())
        .collect();
    names.sort_unstable();
    let picked_names: Vec<&str> = picked
        .iter()
        .map(|&i| tied.stars[i].repo.as_str())
        .collect();
    assert_eq!(picked_names, names[..3.min(names.len())].to_vec());
}

#[test]
fn faces_off_means_no_star_has_one() {
    for name in THEME_NAMES {
        let (_, svg) = render("large", name, false);
        assert!(!svg.contains("star-face"), "{name:?}");
    }
}

#[test]
fn dormant_borrowed_and_low_tier_stars_never_get_a_face() {
    for fixture in FIXTURES {
        let (model, _) = render(fixture, ThemeName::Midnight, true);
        for i in face_stars(&model) {
            let s = &model.stars[i];
            assert!(
                s.tier >= Tier::Four && !s.dormant && !s.borrowed,
                "{}",
                s.repo
            );
        }
    }
    // Make every star ineligible one way or another: no faces at all.
    let (mut model, _) = render("medium", ThemeName::Midnight, true);
    for (i, s) in model.stars.iter_mut().enumerate() {
        match i % 3 {
            0 => s.dormant = true,
            1 => s.borrowed = true,
            _ => s.tier = Tier::Three,
        }
    }
    assert!(face_stars(&model).is_empty());
}

#[test]
fn every_face_part_sits_inside_the_enlarged_core() {
    let core = FACE_CORE_MULT;
    let hypot = |x: f64, y: f64| (x * x + y * y).sqrt();
    let parts = [
        ("eyes", hypot(FACE_EYE_DX, FACE_EYE_DY) + FACE_EYE_R),
        (
            "mouth",
            hypot(FACE_MOUTH_HALF, FACE_MOUTH_DY + FACE_MOUTH_DIP),
        ),
        (
            "blush",
            hypot(FACE_BLUSH_DX + FACE_BLUSH_RX, FACE_BLUSH_DY + FACE_BLUSH_RY),
        ),
    ];
    for (what, reach) in parts {
        assert!(
            std::hint::black_box(reach) <= core,
            "{what} reaches {reach:.2} r, the core is {core:.2} r"
        );
    }
}

#[test]
fn a_face_is_upright_even_when_the_sparkle_is_turned() {
    for name in THEME_NAMES {
        let (model, svg) = render("large", name, true);
        let lines = star_lines(&svg);
        for &i in &face_stars(&model) {
            let line = lines[i];
            let at = line.find("class=\"star-face\"").unwrap();
            assert!(
                !line[at..].contains("rotate("),
                "{name:?}: star {i}'s face is turned"
            );
            let face = &line[at..];
            assert!(face.matches("<circle").count() >= 3, "core and two eyes");
            assert_eq!(face.matches("<ellipse").count(), 2, "two blush cheeks");
        }
    }
}

#[test]
fn a_face_is_made_of_ink_on_a_bright_core_and_follows_the_theme() {
    let (model, _) = render("medium", ThemeName::Midnight, true);
    let star = model.stars[face_stars(&model)[0]].clone();
    for name in THEME_NAMES {
        let theme = Theme::for_name(name);
        let face = star_face(&theme, &star, (100.0, 100.0));
        assert!(
            face.contains(&format!("fill=\"{}\"", theme.ink)),
            "{name:?}: eyes are ink"
        );
        assert!(
            face.contains(&format!("fill=\"{}\"", theme.blush)),
            "{name:?}: blush"
        );
        let (ink, core) = if theme.is_dark {
            ("0.7", "0.95")
        } else {
            ("0.8", "0.6")
        };
        assert!(
            face.contains(&format!("opacity=\"{ink}\""))
                && face.contains(&format!("opacity=\"{core}\"")),
            "{name:?}"
        );
    }
}

#[test]
fn the_same_sky_gives_the_same_faces() {
    assert_eq!(
        render("large", ThemeName::Midnight, true).1,
        render("large", ThemeName::Midnight, true).1
    );
}
