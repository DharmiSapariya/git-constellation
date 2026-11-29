//! The free-space finder: obstacles, fitting and the nearest-fit search.

mod common;

use common::planned;
use git_constellation::Options;
use git_constellation::layout::free_space::{FREE_LABEL_PAD, FreeSpace};
use git_constellation::layout::geometry::{
    HUD_RECT, MOON_CENTER, MOON_RESERVED_RADIUS, Rect, safe_rect, star_radius,
};
use git_constellation::layout::labels::{Label, LabelKind};

fn empty_space() -> FreeSpace {
    let (model, mut layout) = planned("empty", &Options::default());
    layout.positions.clear();
    FreeSpace::new(&layout, &model, &[])
}

#[test]
fn a_circle_inside_a_stars_keep_out_is_rejected() {
    let (model, layout) = planned("medium", &Options::default());
    let space = FreeSpace::new(&layout, &model, &[]);
    let (star, at) = (&model.stars[0], layout.positions[0]);
    let keep = 4.0 * star_radius(star.tier);
    assert!(!space.circle_fits(at, 3.0), "on the star");
    assert!(
        !space.circle_fits((at.0 + keep, at.1), 3.0),
        "just touching the keep-out"
    );
}

#[test]
fn a_circle_on_a_label_is_rejected_and_one_clear_of_it_is_not() {
    let (model, layout) = planned("empty", &Options::default());
    let rect = Rect {
        x0: 500.0,
        y0: 300.0,
        x1: 600.0,
        y1: 316.0,
    };
    let label = Label {
        kind: LabelKind::Caption,
        text: "x".into(),
        rect,
        font_size: 10.5,
    };
    let space = FreeSpace::new(&layout, &model, &[label]);
    assert!(!space.circle_fits((550.0, 308.0), 4.0), "on the label");
    assert!(
        !space.circle_fits((550.0, 316.0 + FREE_LABEL_PAD + 1.0), 4.0),
        "inside the padding"
    );
    assert!(
        space.circle_fits((550.0, 316.0 + FREE_LABEL_PAD + 5.0), 4.0),
        "clear of the label"
    );
}

#[test]
fn circles_outside_the_safe_area_the_title_or_the_moon_are_rejected() {
    let space = empty_space();
    let safe = safe_rect();
    assert!(
        !space.circle_fits((safe.x0 + 2.0, 300.0), 5.0),
        "past the left margin"
    );
    assert!(
        !space.circle_fits((600.0, safe.y1 - 2.0), 5.0),
        "past the bottom margin"
    );
    assert!(
        !space.circle_fits(
            (
                (HUD_RECT.x0 + HUD_RECT.x1) / 2.0,
                (HUD_RECT.y0 + HUD_RECT.y1) / 2.0
            ),
            5.0
        ),
        "on the title"
    );
    assert!(!space.circle_fits(MOON_CENTER, 5.0), "on the moon");
    assert!(
        !space.circle_fits(
            (MOON_CENTER.0 - MOON_RESERVED_RADIUS + 3.0, MOON_CENTER.1),
            5.0
        ),
        "inside the moon's circle"
    );
    assert!(space.circle_fits((600.0, 300.0), 10.0), "open sky is free");
}

#[test]
fn nearest_fit_is_deterministic_and_lands_somewhere_that_fits() {
    let (model, layout) = planned("medium", &Options::default());
    let space = FreeSpace::new(&layout, &model, &[]);
    let anchor = layout.positions[0];
    let a = space
        .nearest_fit(anchor, 12.0, 170.0, 9)
        .expect("room near the star");
    assert_eq!(Some(a), space.nearest_fit(anchor, 12.0, 170.0, 9));
    assert!(space.circle_fits(a, 12.0));
    let distance = ((a.0 - anchor.0).powi(2) + (a.1 - anchor.1).powi(2)).sqrt();
    assert!(distance <= 170.0 + 1e-9);
    // A free anchor is returned as it is.
    assert_eq!(
        empty_space().nearest_fit((600.0, 330.0), 6.0, 100.0, 1),
        Some((600.0, 330.0))
    );
    // Nothing fits where the radius is bigger than the sky allows.
    assert_eq!(space.nearest_fit(anchor, 400.0, 100.0, 9), None);
}

#[test]
fn the_gap_of_a_segment_is_the_distance_to_the_nearest_obstacle() {
    let mut space = empty_space();
    // One hand-made obstacle far from everything else: a circle of radius 10 at (600, 400).
    space.add_circle((600.0, 400.0), 10.0);
    // A horizontal segment 50 px above its center: gap 50 - 10 = 40 (other obstacles are farther).
    let gap = space.clearance_of_segment((500.0, 350.0), (700.0, 350.0));
    assert!((gap - 40.0).abs() < 1e-9, "{gap}");
    // A segment that crosses it touches.
    assert!(space.clearance_of_segment((500.0, 400.0), (700.0, 400.0)) <= 0.0);
    // A rectangle: a segment 30 px right of its edge.
    space.add_rect(Rect {
        x0: 300.0,
        y0: 450.0,
        x1: 400.0,
        y1: 480.0,
    });
    let gap = space.clearance_of_segment((430.0, 440.0), (430.0, 500.0));
    assert!((gap - 30.0).abs() < 1e-9, "{gap}");
    // And a segment through the rectangle has no gap at all.
    assert_eq!(
        space.clearance_of_segment((350.0, 440.0), (350.0, 500.0)),
        0.0
    );
}

#[test]
fn placed_things_become_obstacles() {
    let mut space = empty_space();
    assert!(space.circle_fits((600.0, 300.0), 10.0));
    space.add_circle((600.0, 300.0), 20.0);
    assert!(!space.circle_fits((620.0, 300.0), 10.0));
}
