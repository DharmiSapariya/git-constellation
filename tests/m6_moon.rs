//! Milestone 6, sub-step B: the moon mascot.

mod common;

use common::{THEME_NAMES, options_for, planned};
use git_constellation::art::background::dust_dots;
use git_constellation::art::moon::{
    CRESCENT_INNER_X, GIBBOUS_INNER_X, MOON_DUST_AVOID_RADIUS, MOON_HALO_MULT, MOON_RADIUS,
    NEW_INNER_X, draw_moon, lit_path,
};
use git_constellation::art::moon_face::{
    BLUSH_OPACITY, BLUSH_OPACITY_DELIGHTED, FACE_OPACITY_LIT, FACE_OPACITY_UNLIT, Z_FIRST,
    Z_SECOND, face_markup, face_spec, z_markup,
};
use git_constellation::art::{ArtOptions, sky_svg, sky_svg_without_text};
use git_constellation::layout::geometry::{MOON_CENTER, MOON_RESERVED_RADIUS};
use git_constellation::lint::svg_hard_checks;
use git_constellation::model::{LabelMode, Mood, Moon, Phase, ThemeName};
use git_constellation::svg::SvgBuilder;
use git_constellation::theme::Theme;

const PHASES: [Phase; 5] = [
    Phase::New,
    Phase::Crescent,
    Phase::Half,
    Phase::Gibbous,
    Phase::Full,
];
const MOODS: [Mood; 4] = [Mood::Sleepy, Mood::Content, Mood::Happy, Mood::Delighted];

fn moon_svg(theme: &Theme, moon: Moon, faces: bool, with_text: bool) -> String {
    let mut b = SvgBuilder::new(1200.0, 600.0, "t", "d");
    draw_moon(&mut b, theme, &moon, faces, with_text);
    b.finish()
}

#[test]
fn each_phase_has_the_expected_arcs() {
    let (cx, cy, r) = (100.0, 100.0, 30.0);
    let path = |p| lit_path(p, cx, cy, r);
    let new = path(Phase::New).unwrap();
    // Outer arc down the left edge (sweep 0), inner arc back up (sweep 1: also bulges left).
    assert_eq!(
        new,
        format!(
            "M 100 70 A 30 30 0 0 0 100 130 A {} 30 0 0 1 100 70 Z",
            NEW_INNER_X * r
        )
    );
    let crescent = path(Phase::Crescent).unwrap();
    assert_eq!(
        crescent,
        format!(
            "M 100 70 A 30 30 0 0 0 100 130 A {} 30 0 0 1 100 70 Z",
            CRESCENT_INNER_X * r
        )
    );
    let half = path(Phase::Half).unwrap();
    assert_eq!(half, "M 100 70 A 30 30 0 0 0 100 130 L 100 70 Z");
    assert_eq!(
        (half.matches('A').count(), half.matches('L').count()),
        (1, 1)
    );
    // Gibbous: the inner edge bulges RIGHT (sweep 0), so more than half is lit.
    let gibbous = path(Phase::Gibbous).unwrap();
    assert_eq!(
        gibbous,
        format!(
            "M 100 70 A 30 30 0 0 0 100 130 A {} 30 0 0 0 100 70 Z",
            GIBBOUS_INNER_X * r
        )
    );
    assert!(path(Phase::Full).is_none(), "a full moon is a plain circle");
    for p in [Phase::New, Phase::Crescent, Phase::Gibbous] {
        assert_eq!(path(p).unwrap().matches('A').count(), 2);
    }
}

#[test]
fn a_full_moon_is_a_circle_with_a_sparkle() {
    let theme = Theme::for_name(ThemeName::Midnight);
    let full = moon_svg(
        &theme,
        Moon {
            phase: Phase::Full,
            mood: Mood::Happy,
        },
        true,
        true,
    );
    let crescent = moon_svg(
        &theme,
        Moon {
            phase: Phase::Crescent,
            mood: Mood::Happy,
        },
        true,
        true,
    );
    assert!(full.contains("<title>Moon: full, happy</title>"));
    // The sparkle is a path with curves, translated up and left of the center.
    assert!(full.contains(" Q "), "{full}");
    assert!(full.matches("<circle").count() > crescent.matches("<circle").count());
    assert!(
        !crescent.contains("translate("),
        "only the full moon has the sparkle"
    );
}

#[test]
fn faces_sit_on_the_unlit_disc_for_new_and_crescent_and_use_the_right_color() {
    for name in [
        ThemeName::Midnight,
        ThemeName::Dusk,
        ThemeName::Aurora,
        ThemeName::Sakura,
        ThemeName::Mono,
    ] {
        let theme = Theme::for_name(name);
        for phase in PHASES {
            let face = face_markup(&theme, phase, Mood::Happy, MOON_CENTER);
            let spec = face_spec(phase);
            assert_eq!(
                spec.on_unlit,
                matches!(phase, Phase::New | Phase::Crescent),
                "{phase:?}"
            );
            let (color, opacity) = if spec.on_unlit {
                (theme.text, FACE_OPACITY_UNLIT)
            } else {
                (theme.ink, FACE_OPACITY_LIT)
            };
            assert!(
                face.contains(&format!("stroke=\"{color}\"")),
                "{name:?} {phase:?}"
            );
            assert!(
                face.contains(&format!(
                    "stroke-opacity=\"{}\"",
                    git_constellation::svg::fmt(opacity)
                )),
                "{name:?} {phase:?}"
            );
        }
    }
    assert_eq!(
        (face_spec(Phase::Half).dx, face_spec(Phase::Half).scale),
        (-0.5, 0.8)
    );
    assert_eq!(face_spec(Phase::Gibbous).dx, -0.25);
}

#[test]
fn each_mood_has_its_own_face_parts() {
    let theme = Theme::for_name(ThemeName::Midnight);
    let at = MOON_CENTER;
    let count = |s: &str, what: &str| s.matches(what).count();

    let sleepy = face_markup(&theme, Phase::Full, Mood::Sleepy, at);
    assert_eq!(count(&sleepy, " Q "), 2, "two closed eyes");
    assert_eq!(count(&sleepy, "<path"), 3, "two eyes and a tiny line");
    assert_eq!(count(&sleepy, "<ellipse"), 2, "blush");

    let content = face_markup(&theme, Phase::Full, Mood::Content, at);
    assert_eq!(
        count(&content, "<circle"),
        4,
        "two dots and their two highlights"
    );
    assert_eq!(count(&content, "fill=\"#ffffff\""), 2);
    assert_eq!(count(&content, " Q "), 1, "one smile");

    let happy = face_markup(&theme, Phase::Full, Mood::Happy, at);
    assert_eq!(count(&happy, " Q "), 3, "two upward eyes and a smile");
    assert_eq!(count(&happy, " A "), 0, "no open smile");

    let delighted = face_markup(&theme, Phase::Full, Mood::Delighted, at);
    assert_eq!(count(&delighted, " Q "), 2, "the same upward eyes");
    assert_eq!(count(&delighted, " A "), 1, "the open half-disc smile");
    assert!(delighted.contains(&format!(
        "opacity=\"{}\"",
        git_constellation::svg::fmt(BLUSH_OPACITY_DELIGHTED)
    )));
    assert!(happy.contains(&format!(
        "opacity=\"{}\"",
        git_constellation::svg::fmt(BLUSH_OPACITY)
    )));
    // Eyes are above the mouth for every mood.
    assert!(sleepy != happy && happy != delighted && content != happy);
}

#[test]
fn only_a_sleepy_moon_with_text_has_z_glyphs() {
    let theme = Theme::for_name(ThemeName::Midnight);
    for mood in MOODS {
        let with = moon_svg(
            &theme,
            Moon {
                phase: Phase::Half,
                mood,
            },
            true,
            true,
        );
        let without = moon_svg(
            &theme,
            Moon {
                phase: Phase::Half,
                mood,
            },
            true,
            false,
        );
        assert_eq!(
            with.contains("id=\"moon-z1\""),
            mood == Mood::Sleepy,
            "{mood:?}"
        );
        assert!(
            !without.contains("moon-z1"),
            "no text without text layers: {mood:?}"
        );
        assert!(!without.contains("<text"), "{mood:?}");
    }
    let z = z_markup(&theme, MOON_CENTER, "");
    assert_eq!(z.matches("<text").count(), 2);
    assert_eq!(z.matches("aria-hidden=\"true\"").count(), 2);
    assert!(
        z.contains("class=\"zz\"") && z.contains("id=\"moon-z1\"") && z.contains("id=\"moon-z2\"")
    );
}

#[test]
fn no_faces_means_no_face_at_all_but_the_moon_stays() {
    for name in THEME_NAMES {
        let theme = Theme::for_name(name);
        for phase in PHASES {
            for mood in MOODS {
                let svg = moon_svg(&theme, Moon { phase, mood }, false, true);
                assert!(svg.contains("id=\"moon-character\""), "{name:?}");
                assert!(
                    !svg.contains("<ellipse"),
                    "no blush: {name:?} {phase:?} {mood:?}"
                );
                assert!(!svg.contains("<text"), "no z glyphs");
                assert!(!svg.contains("stroke-linecap"), "no eyes or mouth");
            }
        }
    }
}

#[test]
fn paper_moons_are_inked() {
    let paper = Theme::for_name(ThemeName::Paper);
    let svg = moon_svg(
        &paper,
        Moon {
            phase: Phase::Gibbous,
            mood: Mood::Content,
        },
        true,
        true,
    );
    assert!(svg.contains(&format!("stroke=\"{}\"", paper.ink)));
    assert!(svg.contains("stroke-width=\"1\"") && svg.contains("stroke-opacity=\"0.7\""));
    assert!(
        svg.contains(&format!("fill=\"{}\" opacity=\"0.06\"", paper.ink)),
        "the unlit disc is inked"
    );
    let face = face_markup(&paper, Phase::New, Mood::Happy, MOON_CENTER);
    assert!(
        face.contains(&format!("stroke=\"{}\"", paper.ink)),
        "paper faces are ink even on the unlit disc"
    );
}

#[test]
fn all_twenty_moons_render_in_a_real_sky_with_unique_ids() {
    let options = options_for(ThemeName::Midnight);
    let theme = Theme::for_name(ThemeName::Midnight);
    let (mut model, layout) = planned("medium", &options);
    for phase in PHASES {
        for mood in MOODS {
            model.moon = Moon { phase, mood };
            let svg = sky_svg(
                &model,
                &layout,
                &theme,
                &ArtOptions::default(),
                LabelMode::Major,
            );
            usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid SVG");
            for check in svg_hard_checks(&svg) {
                assert!(
                    check.passed,
                    "{phase:?} {mood:?}: {} {}",
                    check.name, check.detail
                );
            }
            assert!(svg.contains(&format!("Moon: {}", format!("{phase:?}").to_lowercase())));
        }
    }
}

#[test]
fn the_moon_stays_inside_its_reserved_circle() {
    // Everything the moon draws, as a distance from its center.
    let from_center = |dx: f64, dy: f64| (dx * dx + dy * dy).sqrt();
    let reach = [
        MOON_HALO_MULT * MOON_RADIUS,
        from_center(Z_FIRST.0 * MOON_RADIUS, Z_FIRST.1 * MOON_RADIUS) + 8.0,
        from_center(Z_SECOND.0 * MOON_RADIUS, Z_SECOND.1 * MOON_RADIUS) + 8.0,
    ];
    for r in reach {
        assert!(std::hint::black_box(r) < MOON_RESERVED_RADIUS, "{r}");
    }
}

#[test]
fn dust_keeps_away_from_the_moon() {
    let avoid = [(MOON_CENTER.0, MOON_CENTER.1, MOON_DUST_AVOID_RADIUS)];
    for seed in 0..5 {
        for dot in dust_dots(seed, 1200.0, 600.0, 400, &avoid, &[]) {
            let d = ((dot.x - MOON_CENTER.0).powi(2) + (dot.y - MOON_CENTER.1).powi(2)).sqrt();
            assert!(
                d >= 4.0 * MOON_DUST_AVOID_RADIUS,
                "seed {seed}: a dust dot is {d:.0}px from the moon"
            );
        }
    }
}

#[test]
fn the_no_text_sky_still_draws_the_moon_but_not_its_z_glyphs() {
    let options = options_for(ThemeName::Midnight);
    let theme = Theme::for_name(ThemeName::Midnight);
    let (mut model, layout) = planned("medium", &options);
    model.moon = Moon {
        phase: Phase::Crescent,
        mood: Mood::Sleepy,
    };
    let art = ArtOptions::default();
    let with = sky_svg(&model, &layout, &theme, &art, LabelMode::Major);
    let without = sky_svg_without_text(&model, &layout, &theme, &art, LabelMode::Major);
    assert!(with.contains("id=\"moon-z1\"") && with.contains("id=\"moon-z2\""));
    assert!(without.contains("id=\"moon-character\"") && !without.contains("moon-z"));
    assert!(!without.contains("<text"));
}

#[test]
fn faces_off_in_a_real_sky_keeps_the_moon_but_drops_its_face() {
    let options = options_for(ThemeName::Midnight);
    let theme = Theme::for_name(ThemeName::Midnight);
    let (mut model, layout) = planned("medium", &options);
    model.moon = Moon {
        phase: Phase::Full,
        mood: Mood::Delighted,
    };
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
    let on = sky_svg(
        &model,
        &layout,
        &theme,
        &ArtOptions::default(),
        LabelMode::Major,
    );
    let moon = |s: &str| s[s.find("<g id=\"moon-character\"").unwrap()..].to_string();
    assert!(!moon(&off).contains("<ellipse") && moon(&on).contains("<ellipse"));
}
