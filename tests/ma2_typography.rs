mod common;
use git_constellation::{
    Activity, Options,
    art::ArtOptions,
    export::{render_svg, svg_to_png},
    lint::text_contrast_check,
    model::ThemeName,
    plan_sky,
    theme::{MonoVariant, Theme},
    typography::{self, Font},
};
use usvg::roxmltree::Document;

#[test]
fn tabular_digits_keep_changed_hud_counters_aligned() {
    let positions = |text: &str| {
        let svg=typography::outline(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg"><defs></defs><text x="10" y="20" font-size="11">{text}</text></svg>"#)).unwrap();
        let doc = Document::parse(&svg).unwrap();
        doc.descendants()
            .filter(|n| n.has_tag_name("use"))
            .map(|n| n.attribute("x").unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(positions("1,111"), positions("0,000"));

    for (a, b) in [
        ("1111", "0000"),
        ("1,111", "0,000"),
        ("1,111 stars · 11-day streak", "0,000 stars · 00-day streak"),
    ] {
        let left = typography::metrics(a, Font::Inter, 11., 0.).0;
        let right = typography::metrics(b, Font::Inter, 11., 0.).0;
        assert_eq!(left, right, "{a} vs {b}");
        for prefix in ["", "22 stars · "] {
            assert_eq!(
                typography::metrics(&format!("{prefix}{a}"), Font::Inter, 11., 0.).0,
                typography::metrics(&format!("{prefix}{b}"), Font::Inter, 11., 0.).0
            );
        }
    }
}

#[test]
fn kerning_and_shared_glyphs_are_used() {
    let a = typography::metrics("A", Font::Spectral, 11., 0.).0;
    let v = typography::metrics("V", Font::Spectral, 11., 0.).0;
    assert!(typography::metrics("AV", Font::Spectral, 11., 0.).0 < a + v);
    let src = r#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="50"><title>Test</title><defs></defs><text x="10" y="30" font-size="11">AAAA</text></svg>"#;
    let svg = typography::outline(src).unwrap();
    assert_eq!(svg, typography::outline(src).unwrap());
    let doc = Document::parse(&svg).unwrap();
    assert_eq!(
        doc.descendants().filter(|n| n.has_tag_name("path")).count(),
        1
    );
    assert_eq!(
        doc.descendants().filter(|n| n.has_tag_name("use")).count(),
        4
    );
    assert!(!svg.contains("<text"));
    assert!(svg_to_png(&svg, 2.).unwrap().len() > 100);
}

#[test]
fn missing_glyphs_are_visible_and_keep_original_names() {
    let mut a = common::load_fixture("small");
    a.repos[0].name = "日本語-🚀".into();
    let svg = render_svg(&a, &Options::default(), false).unwrap();
    assert!(svg.contains("日本語-🚀"));
    assert!(svg.contains("gc-g1-0"));
    assert!(svg.contains("<title>日本語-🚀</title>"));
    assert!(svg_to_png(&svg, 1.).unwrap().len() > 100);
}

#[test]
fn output_is_deterministic_and_within_requested_fixture_budgets() {
    for name in ["tiny", "medium", "large"] {
        let a = common::load_fixture(name);
        let svg = render_svg(&a, &Options::default(), false).unwrap();
        assert_eq!(svg, render_svg(&a, &Options::default(), false).unwrap());
        println!("{name} animated {} bytes", svg.len());
        assert!(svg.len() < 250_000, "{name} {}", svg.len());
        let doc = Document::parse(&svg).unwrap();
        assert!(doc.descendants().all(|n| !n.has_tag_name("text")));
        let mut ids = doc
            .descendants()
            .filter_map(|n| n.attribute("id"))
            .filter(|id| id.starts_with("gc-g"))
            .collect::<Vec<_>>();
        let original = ids.clone();
        ids.sort_by_key(|id| {
            let parts = id[4..].split('-').collect::<Vec<_>>();
            (
                parts[0].parse::<u32>().unwrap(),
                parts[1].parse::<u32>().unwrap(),
            )
        });
        assert_eq!(original, ids);
    }
}

#[test]
fn contrast_at_10_5_pixels_passes_seven_theme_variants() {
    let a: Activity = common::load_fixture("medium");
    for name in common::THEME_NAMES {
        let options = Options {
            theme: name,
            ..Default::default()
        };
        let (model, mut layout) = plan_sky(&a, &options).unwrap();
        for label in &mut layout.labels {
            label.font_size = 10.5;
        }
        let mut themes = vec![Theme::for_name(name)];
        if name == ThemeName::Mono {
            themes.push(Theme::mono(MonoVariant::Light));
        }
        for theme in themes {
            let check = text_contrast_check(
                &model,
                &layout,
                &theme,
                &ArtOptions::default(),
                options.labels,
            )
            .unwrap();
            if let Ok(root) = std::env::var("MA2_REVIEW_DIR") {
                let root = std::path::Path::new(&root);
                std::fs::create_dir_all(root).unwrap();
                let raw = git_constellation::art::sky_svg(
                    &model,
                    &layout,
                    &theme,
                    &ArtOptions::default(),
                    options.labels,
                );
                let svg = typography::outline(&raw).unwrap();
                let stem = format!(
                    "contrast-{name:?}-{}",
                    if theme.is_dark { "dark" } else { "light" }
                );
                std::fs::write(root.join(format!("{stem}.svg")), &svg).unwrap();
                std::fs::write(
                    root.join(format!("{stem}-1x.png")),
                    svg_to_png(&svg, 1.).unwrap(),
                )
                .unwrap();
                std::fs::write(
                    root.join(format!("{stem}-2x.png")),
                    svg_to_png(&svg, 2.).unwrap(),
                )
                .unwrap();
            }
            println!(
                "{name:?} dark={} {} {}",
                theme.is_dark, check.passed, check.detail
            );
            assert!(check.passed, "{name:?} {}", check.detail);
        }
    }
}

#[test]
fn glyph_use_matches_inline_outlines_with_an_empty_raster_font_database() {
    let a = common::load_fixture("medium");
    let options = Options {
        static_mode: true,
        ..Default::default()
    };
    let svg = render_svg(&a, &options, false).unwrap();
    let doc = Document::parse(&svg).unwrap();
    let paths = doc
        .descendants()
        .filter_map(|n| Some((n.attribute("id")?, n.attribute("d")?)))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut inline = svg.clone();
    let changes = doc
        .descendants()
        .filter(|n| n.has_tag_name("use"))
        .map(|n| {
            let id = n.attribute("href").unwrap().strip_prefix('#').unwrap();
            let replacement = format!(
                "<path d=\"{}\" transform=\"translate({} {})\"/>",
                paths[id],
                n.attribute("x").unwrap(),
                n.attribute("y").unwrap()
            );
            (n.range(), replacement)
        })
        .collect::<Vec<_>>();
    for (range, path) in changes.into_iter().rev() {
        inline.replace_range(range, &path)
    }
    assert_eq!(
        svg_to_png(&svg, 1.).unwrap(),
        svg_to_png(&inline, 1.).unwrap()
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
    let mut pixels = tiny_skia::Pixmap::new(1200, 600).unwrap();
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    assert_eq!(
        pixels.data(),
        tiny_skia::Pixmap::decode_png(&svg_to_png(&svg, 1.).unwrap())
            .unwrap()
            .data()
    );
}

#[test]
fn outlined_label_size_floor_and_reference_lint_are_enforced() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><g data-font-size="9"><use href="#absent"/></g></svg>"##;
    let checks = git_constellation::lint::svg_hard_checks(svg);
    assert!(
        checks
            .iter()
            .any(|c| c.name == "outlined text size floor" && !c.passed)
    );
    assert!(
        checks
            .iter()
            .any(|c| c.name == "references resolve" && !c.passed)
    );
    let a = common::load_fixture("medium");
    let (model, mut layout) = plan_sky(&a, &Options::default()).unwrap();
    layout.labels[0].rect.x1 = layout.labels[0].rect.x0 + 1.;
    assert!(
        git_constellation::lint::hard_checks(&model, &layout)
            .iter()
            .any(|c| c.name.starts_with("shaped text") && !c.passed)
    );
}

#[test]
fn dated_frames_have_unique_shared_glyph_definitions() {
    let a = common::load_fixture("tiny");
    let gif = git_constellation::timelapse::render(&a, &Options::default(), 2, 0.25).unwrap();
    assert!(gif.starts_with(b"GIF89a"));
    // Outlining a second layer reuses any glyph already supplied by a nested sky.
    let base = render_svg(
        &a,
        &Options {
            static_mode: true,
            ..Default::default()
        },
        false,
    )
    .unwrap();
    let mut layered = base.clone();
    let at = layered.rfind("</svg>").unwrap();
    layered.insert_str(at, r#"<text x="12" y="24" font-size="11">2026</text>"#);
    let second = typography::outline(&layered).unwrap();
    assert!(
        git_constellation::lint::svg_hard_checks(&second)
            .iter()
            .all(|c| c.passed)
    );
}
