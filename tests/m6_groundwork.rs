//! Milestone 6, sub-step A: the new theme colors, the faces switch and the new layers.

mod common;

use common::{FIXTURES, THEME_NAMES, options_for, planned};
use git_constellation::art::{ArtOptions, sky_svg};
use git_constellation::color::{Rgb, contrast_ratio, parse_hex};
use git_constellation::model::{LabelMode, ThemeName};
use git_constellation::svg::is_hex_color;
use git_constellation::theme::{MonoVariant, Theme};
use git_constellation::{Options, Overrides};

fn all_themes() -> Vec<Theme> {
    let mut themes: Vec<Theme> = THEME_NAMES.iter().map(|n| Theme::for_name(*n)).collect();
    themes.push(Theme::mono(MonoVariant::Light));
    themes
}

#[test]
fn every_new_theme_color_is_a_valid_hex_color() {
    for theme in all_themes() {
        for (what, color) in [
            ("moon_lit", theme.moon_lit),
            ("blush", theme.blush),
            ("sprite", theme.sprite),
        ] {
            assert!(is_hex_color(color), "{:?} {what}: {color}", theme.name);
        }
    }
}

#[test]
fn the_new_colors_have_the_specified_values() {
    let colored: [ThemeName; 4] = [
        ThemeName::Midnight,
        ThemeName::Dusk,
        ThemeName::Aurora,
        ThemeName::Sakura,
    ];
    for name in colored {
        let t = Theme::for_name(name);
        assert_eq!(
            (t.moon_lit, t.blush, t.sprite),
            ("#f4f1ff", "#ff9bb5", "#ffe9a8"),
            "{name:?}"
        );
    }
    let paper = Theme::for_name(ThemeName::Paper);
    assert_eq!(
        (paper.moon_lit, paper.blush, paper.sprite),
        ("#fffaf0", "#ff9bb5", "#f5c76b")
    );
    let dark = Theme::mono(MonoVariant::Dark);
    assert_eq!(
        (dark.moon_lit, dark.blush, dark.sprite),
        ("#f2f2f2", "#c8c8c8", "#f2f2f2")
    );
    let light = Theme::mono(MonoVariant::Light);
    assert_eq!(
        (light.moon_lit, light.blush, light.sprite),
        ("#ffffff", "#9a9a9a", "#ffffff")
    );
}

#[test]
fn mono_keeps_no_hue() {
    for variant in [MonoVariant::Dark, MonoVariant::Light] {
        let theme = Theme::mono(variant);
        for color in [theme.moon_lit, theme.blush, theme.sprite] {
            let Rgb { r, g, b } = parse_hex(color).unwrap();
            assert!(r == g && g == b, "{variant:?}: {color} has a hue");
        }
    }
}

#[test]
fn the_moon_on_paper_is_distinguishable_from_the_page() {
    let paper = Theme::for_name(ThemeName::Paper);
    let ratio = contrast_ratio(
        parse_hex(paper.moon_lit).unwrap(),
        parse_hex(paper.background()).unwrap(),
    );
    assert!(
        ratio >= 1.05,
        "moon vs page: {ratio:.3} (the ink outline does the rest)"
    );
}

#[test]
fn faces_are_on_by_default_and_the_option_reaches_the_art() {
    assert!(ArtOptions::default().faces);
    assert!(Options::default().faces);
    let options = Options::resolve(&Overrides {
        faces: Some(false),
        ..Overrides::default()
    })
    .expect("resolves");
    assert!(!options.faces, "--no-faces reaches the options");
    // The art follows `ArtOptions.faces`; sub-steps B to E check what disappears.
    let (model, layout) = planned("medium", &options_for(ThemeName::Midnight));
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
    assert!(on.len() >= off.len(), "faces never make a sky smaller");
}

#[test]
fn the_character_layers_are_always_there_even_when_empty() {
    for name in THEME_NAMES {
        for fixture in FIXTURES {
            let (model, layout) = planned(fixture, &options_for(name));
            let svg = sky_svg(
                &model,
                &layout,
                &Theme::for_name(name),
                &ArtOptions::default(),
                LabelMode::Major,
            );
            let at = |id: &str| {
                svg.find(&format!("<g id=\"{id}\""))
                    .unwrap_or_else(|| panic!("{name:?} {fixture}: no {id}"))
            };
            assert!(at("stars") < at("moons") && at("moons") < at("sprites"));
            assert!(at("sprites") < at("shooting") && at("shooting") < at("labels"));
            assert!(at("labels") < at("hud"));
        }
    }
}
