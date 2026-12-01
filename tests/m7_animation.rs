//! Verify the public renderer, decoded output, and motion attachments on actual art.
mod common;
use common::{FIXTURES, THEME_NAMES, load_fixture, options_for};
use git_constellation::{
    Options,
    export::{Format, render_bytes, render_svg},
    lint::{character_hard_checks, ring_flare_checks, svg_hard_checks},
    plan_sky,
};
use usvg::roxmltree::Document;

#[test]
fn every_fixture_and_theme_keeps_static_geometry_in_playback() {
    for theme in THEME_NAMES {
        for fixture in FIXTURES {
            let data = load_fixture(fixture);
            let mut options = options_for(theme);
            let animated = render_svg(&data, &options, false).unwrap();
            options.static_mode = true;
            let still = render_svg(&data, &options, false).unwrap();
            let reference = Document::parse(&still).unwrap();
            let playback = Document::parse(&animated).unwrap();
            let (model, layout) = plan_sky(&data, &options).unwrap();
            let mut checks = Vec::new();
            for svg in [&still, &animated] {
                checks.extend(svg_hard_checks(svg));
                checks.extend(ring_flare_checks(svg, &model, &layout, options.labels));
                checks.extend(character_hard_checks(svg, &model, &layout, options.labels));
            }
            for check in checks {
                assert!(
                    check.passed,
                    "{theme:?} {fixture}: {} {}",
                    check.name, check.detail
                );
            }
            let ids = |d: &Document<'_>| {
                d.descendants()
                    .filter_map(|n| n.attribute("id").map(str::to_owned))
                    .collect::<Vec<_>>()
            };
            assert_eq!(ids(&reference), ids(&playback));
            assert!(animated.contains("@media (prefers-reduced-motion: no-preference)"));
            assert!(!still.contains("@keyframes"));
            for sprite in playback.descendants().filter(|n| {
                n.attribute("id").is_some_and(|id| {
                    id.strip_prefix("sprite-")
                        .is_some_and(|n| n.parse::<usize>().is_ok())
                })
            }) {
                assert!(sprite.first_element_child().unwrap().has_tag_name("title"));
            }
            let mut twinkling = 0;
            for n in playback
                .descendants()
                .filter(|n| n.attribute("class").is_some_and(|c| c.starts_with("gc-m")))
            {
                let first = n.first_element_child().unwrap();
                if first
                    .attribute("fill")
                    .is_some_and(|f| f.starts_with("url(#halo-") || f.starts_with("url(#wash"))
                {
                    twinkling += 1;
                    assert!(
                        n.children()
                            .filter(|c| c.is_element())
                            .all(|c| c.tag_name().name() == "circle")
                    );
                }
            }
            assert_eq!(
                twinkling,
                model.stars.iter().filter(|s| !s.dormant).count().min(24)
            );
        }
    }
}

#[test]
fn animated_and_static_gifs_decode_with_expected_frames_and_timing() {
    let data = load_fixture("medium");
    for still in [false, true] {
        let options = Options {
            static_mode: still,
            ..Options::default()
        };
        let bytes = render_bytes(&data, &options, Format::Gif, 0.25, false).unwrap();
        assert_eq!(bytes.windows(11).any(|w| w == b"NETSCAPE2.0"), !still);
        let mut reader = gif::DecodeOptions::new()
            .read_info(bytes.as_slice())
            .unwrap();
        assert_eq!((reader.width(), reader.height()), (300, 150));
        let mut frames = Vec::new();
        while let Some(f) = reader.read_next_frame().unwrap() {
            assert_eq!(f.delay, 12);
            assert!(f.palette.is_none(), "all frames share the global palette");
            frames.push(f.buffer.to_vec());
        }
        assert_eq!(frames.len(), if still { 1 } else { 50 });
        if !still {
            assert!(frames[1..].iter().any(|f| f != &frames[0]));
            assert!(frames.iter().all(|f| f[..100] == frames[0][..100]));
        }
    }
}

#[test]
fn gif_validates_scale_and_total_work_before_rendering() {
    for scale in [0., -1., f32::INFINITY, f32::NAN, 0.0001, 2., 10.] {
        let error = render_bytes(
            &load_fixture("empty"),
            &Options::default(),
            Format::Gif,
            scale,
            false,
        )
        .unwrap_err()
        .to_string();
        if scale == 2. {
            assert!(
                error.contains("2400 x 1200")
                    && error.contains("50 frames")
                    && error.contains("--scale")
            );
        }
    }
}
