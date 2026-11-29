//! Review pictures for Milestone 6 (written to `target/previews`, or `PREVIEW_DIR`):
//! cargo test --test m6_previews -- --ignored

mod common;

use common::{options_for, planned, review_dir};
use git_constellation::art::background::draw_sky;
use git_constellation::art::moon::{halo_gradient, moon_markup};
use git_constellation::export::svg_to_png;
use git_constellation::model::{Mood, Moon, Phase, ThemeName};
use git_constellation::svg::{self, SvgBuilder};
use git_constellation::theme::Theme;

const PHASES: [(Phase, &str); 5] = [
    (Phase::New, "new"),
    (Phase::Crescent, "crescent"),
    (Phase::Half, "half"),
    (Phase::Gibbous, "gibbous"),
    (Phase::Full, "full"),
];
const MOODS: [(Mood, &str); 4] = [
    (Mood::Sleepy, "sleepy"),
    (Mood::Content, "content"),
    (Mood::Happy, "happy"),
    (Mood::Delighted, "delighted"),
];

/// A sheet of every phase (columns) and mood (rows) on one theme's sky, each moon labeled.
fn moon_sheet(theme: &Theme) -> String {
    let (cell_w, cell_h) = (240.0, 190.0);
    let mut b = SvgBuilder::new(
        cell_w * 5.0,
        cell_h * 4.0,
        "Moon phases and moods",
        "Every phase and mood of the moon mascot.",
    );
    draw_sky(&mut b, theme);
    let halo = halo_gradient(&mut b, theme);
    b.group(&[("id", "sheet".to_string())], |g| {
        for (row, (mood, mood_name)) in MOODS.iter().enumerate() {
            for (col, (phase, phase_name)) in PHASES.iter().enumerate() {
                let center = (cell_w * (col as f64 + 0.5), cell_h * (row as f64 + 0.46));
                let moon = Moon {
                    phase: *phase,
                    mood: *mood,
                };
                let suffix = format!("-{row}-{col}");
                let inner = moon_markup(theme, &moon, center, true, true, &halo, &suffix);
                g.add(&svg::tag(
                    "g",
                    &[("id", format!("moon{suffix}"))],
                    Some(&inner),
                ));
                g.add(&svg::text(
                    center.0,
                    center.1 + 62.0,
                    &format!("{phase_name} / {mood_name}"),
                    &[
                        ("text-anchor", "middle".to_string()),
                        ("font-family", "Georgia, serif".to_string()),
                        ("font-size", "11".to_string()),
                        ("fill", theme.text_dim.to_string()),
                    ],
                ));
            }
        }
    });
    b.finish()
}

#[test]
#[ignore = "writes review images"]
fn regenerate_moon_phases_sheet() {
    let folder = review_dir();
    let theme = Theme::for_name(ThemeName::Midnight);
    std::fs::write(
        folder.join("moon-phases.png"),
        svg_to_png(&moon_sheet(&theme), 2.0).unwrap(),
    )
    .unwrap();
    let paper = Theme::for_name(ThemeName::Paper);
    std::fs::write(
        folder.join("moon-phases-paper.png"),
        svg_to_png(&moon_sheet(&paper), 2.0).unwrap(),
    )
    .unwrap();
    let _ = (
        options_for(ThemeName::Midnight),
        planned("tiny", &Default::default()),
    );
}

/// A `width` x `height` window centered on `center`, kept inside the 1200 x 600 canvas.
fn window(center: (f64, f64), width: f64, height: f64) -> (f64, f64, f64, f64) {
    let x = (center.0 - width / 2.0).clamp(0.0, 1200.0 - width);
    let y = (center.1 - height / 2.0).clamp(0.0, 600.0 - height);
    (x, y, width, height)
}

#[test]
#[ignore = "writes review images"]
fn regenerate_face_zooms() {
    use git_constellation::art::faces::face_stars;
    use git_constellation::art::{ArtOptions, sky_svg};
    use git_constellation::export::svg_to_png_region;
    use git_constellation::model::LabelMode;
    let folder = review_dir();
    let name = ThemeName::Midnight;
    let (model, layout) = planned("medium", &options_for(name));
    let svg = sky_svg(
        &model,
        &layout,
        &Theme::for_name(name),
        &ArtOptions::default(),
        LabelMode::Major,
    );
    for (n, &i) in face_stars(&model).iter().enumerate() {
        let (x, y, w, h) = window(layout.positions[i], 120.0, 80.0);
        for scale in [1.0_f32, 2.0, 4.0] {
            let png = svg_to_png_region(&svg, x, y, w, h, scale).unwrap();
            std::fs::write(folder.join(format!("face-{n}-x{scale}.png")), png).unwrap();
        }
    }
}

/// The pictures for the Milestone 6 review: whole skies with every character, and close-ups.
#[test]
#[ignore = "writes review images"]
fn regenerate_character_images() {
    use git_constellation::art::faces::face_stars;
    use git_constellation::art::labels::drawn_labels;
    use git_constellation::art::{ArtOptions, sky_svg};
    use git_constellation::export::{contact_sheet, svg_to_png_region};
    use git_constellation::layout::MOON_CENTER;
    use git_constellation::lint::sprite_centers;
    use git_constellation::model::LabelMode;
    let folder = review_dir();
    let art = ArtOptions::default();
    let write = |name: &str, png: Vec<u8>| std::fs::write(folder.join(name), png).unwrap();
    let render = |fixture: &str, name: ThemeName| {
        let (model, layout) = planned(fixture, &options_for(name));
        let svg = sky_svg(
            &model,
            &layout,
            &Theme::for_name(name),
            &art,
            LabelMode::Major,
        );
        (model, layout, svg)
    };

    let (medium, medium_layout, medium_svg) = render("medium", ThemeName::Midnight);
    let (large, large_layout, large_svg) = render("large", ThemeName::Midnight);
    let (_, _, paper_svg) = render("medium", ThemeName::Paper);
    write(
        "characters-medium.png",
        svg_to_png(&medium_svg, 2.0).unwrap(),
    );
    write("characters-large.png", svg_to_png(&large_svg, 2.0).unwrap());
    write(
        "characters-paper-medium.png",
        svg_to_png(&paper_svg, 2.0).unwrap(),
    );

    let mut thumbs = Vec::new();
    for name in [
        ThemeName::Midnight,
        ThemeName::Dusk,
        ThemeName::Aurora,
        ThemeName::Sakura,
        ThemeName::Paper,
        ThemeName::Mono,
    ] {
        thumbs.push(svg_to_png(&render("medium", name).2, 1.0).unwrap());
    }
    write("contact-m6.png", contact_sheet(&thumbs, 3).unwrap());

    let crop = |svg: &str, center: (f64, f64), w: f64, h: f64| {
        let (x, y, w, h) = window(center, w, h);
        svg_to_png_region(svg, x, y, w, h, 4.0).unwrap()
    };
    write(
        "zoom-moon.png",
        crop(&medium_svg, MOON_CENTER, 160.0, 160.0),
    );
    let faced = face_stars(&medium);
    for (n, name) in ["zoom-faces.png", "zoom-faces-2.png"].iter().enumerate() {
        if let Some(&i) = faced.get(n) {
            write(
                name,
                crop(&medium_svg, medium_layout.positions[i], 140.0, 100.0),
            );
        }
    }
    if let Some(&p) = sprite_centers(&medium_svg).first() {
        write("zoom-sprites.png", crop(&medium_svg, p, 160.0, 110.0));
    }
    // A star with orbit moons that has a label close by.
    let shown = drawn_labels(&large_layout.labels, LabelMode::Major);
    let nearest_label = |p: (f64, f64)| {
        shown
            .iter()
            .map(|l| l.rect.distance_to_point(p))
            .fold(f64::INFINITY, f64::min)
    };
    if let Some(i) = (0..large.stars.len())
        .filter(|&i| large.stars[i].orbit_moons > 0)
        .min_by(|&a, &b| {
            nearest_label(large_layout.positions[a])
                .total_cmp(&nearest_label(large_layout.positions[b]))
        })
    {
        write(
            "zoom-orbits.png",
            crop(&large_svg, large_layout.positions[i], 140.0, 100.0),
        );
    }
}
