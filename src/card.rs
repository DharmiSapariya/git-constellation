//! Static social card. Its footer has a dedicated region outside the sky.
use crate::{
    Activity, Options, SkyError,
    art::{
        ArtOptions, compose_variant,
        hud::{display_username, subtitle_text},
        labels::ROUNDED_STACK,
    },
    plan_sky, svg,
    theme::Theme,
};

pub fn render(activity: &Activity, options: &Options) -> Result<String, SkyError> {
    let (model, layout) = plan_sky(activity, options)?;
    let theme = Theme::for_options(options);
    let art = ArtOptions {
        faces: options.faces,
        grain: options.paper_grain,
        ..ArtOptions::default()
    };
    let sky = compose_variant(&model, &layout, &theme, &art, options.labels, true, true).0;
    let title = svg::escape(&format!("@{}’s constellation", model.username));
    let username = svg::escape(&display_username(&model.username));
    let stats = svg::escape(&subtitle_text(&model));
    // 1128 × 564, centered horizontally; the rest is reserved for the footer.
    crate::typography::outline(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630" role="img"><title>{title}</title><rect width="1200" height="630" fill="{}"/><g transform="translate(36 0) scale(0.94)">{sky}</g><g font-family="{ROUNDED_STACK}" fill="{}"><text x="36" y="606" font-size="27" font-weight="600">@{username}</text><text x="1164" y="605" text-anchor="end" font-size="20">{stats}</text></g></svg>"#,
        theme.sky_bottom, theme.text
    ))
}
