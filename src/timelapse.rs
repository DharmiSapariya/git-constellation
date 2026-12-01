//! A dated reconstruction of known activity, using snapshot popularity throughout.
use crate::model::DayCount;
use crate::{
    Activity, Options, SkyError,
    export::{dimensions, gif_loop, render_svg},
    theme::Theme,
};
use chrono::{Days, NaiveDate};

pub fn cutoffs(
    a: &Activity,
    end: NaiveDate,
    count: u32,
    still: bool,
) -> Result<Vec<NaiveDate>, SkyError> {
    if !(2..=50).contains(&count) {
        return Err(SkyError::InvalidOption(
            "frames must be between 2 and 50".into(),
        ));
    }
    if end < a.account_created || end > a.fetched_on {
        return Err(SkyError::InvalidOption(format!(
            "end date {end} must be between {} and {}",
            a.account_created, a.fetched_on
        )));
    }
    let start = end
        .checked_sub_days(Days::new(364))
        .unwrap_or(NaiveDate::MIN)
        .max(a.account_created);
    let days = (end - start).num_days() as u64;
    if still || days == 0 {
        return Ok(vec![end]);
    }
    let n = u64::from(count).min(days + 1);
    Ok((0..n)
        .map(|i| start + Days::new(i * days / (n - 1)))
        .collect())
}
pub fn project(a: &Activity, date: NaiveDate) -> Result<Activity, SkyError> {
    let mut result = a.clone();
    if date == a.fetched_on {
        return Ok(result);
    }
    let start = date
        .checked_sub_days(Days::new(364))
        .unwrap_or(NaiveDate::MIN);
    let in_window = |d: &DayCount| (start..=date).contains(&d.date);
    result.fetched_on = date;
    result.days.retain(in_window);
    result.merged_prs_30d = 0;
    result.closed_issues_30d = 0;
    result.private_contribution_count = None;
    result.repos.retain(|r| r.created <= date);
    for r in &mut result.repos {
        let known = r
            .daily_commits
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter(|d| d.count > 0 && (r.created..=date).contains(&d.date))
            .map(|d| d.date)
            .max();
        r.last_pushed = known
            .into_iter()
            .chain((r.last_pushed <= date).then_some(r.last_pushed))
            .max()
            .unwrap_or(r.created)
            .max(r.created);
        r.commits_last_year = 0;
        if let Some(days) = &mut r.daily_commits {
            days.retain(|d| in_window(d) && d.date >= r.created);
            r.commits_last_year = days
                .iter()
                .try_fold(0u32, |n, d| n.checked_add(d.count))
                .ok_or_else(|| {
                    SkyError::InvalidActivity(format!("{}: commit count overflow", r.name))
                })?;
        }
    }
    Ok(result)
}
pub fn render(a: &Activity, o: &Options, frames: u32, scale: f32) -> Result<Vec<u8>, SkyError> {
    let end = o.date.unwrap_or(a.fetched_on);
    let dates = cutoffs(a, end, frames, o.static_mode)?;
    // A dedicated strip leaves every label in the canonical 1200 × 600 sky intact.
    let size = dimensions(1200., 630., scale)?;
    gif_loop::validate_count(size, dates.len())?;
    let theme = Theme::for_name(o.theme);
    let frame = |date| -> Result<String, SkyError> {
        let opts = Options {
            width: 1200,
            height: 600,
            date: Some(date),
            static_mode: true,
            ..o.clone()
        };
        let sky = render_svg(&project(a, date)?, &opts, false)
            .map_err(|e| SkyError::Render(format!("frame {date}: {e}")))?;
        crate::typography::outline(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630"><rect width="1200" height="630" fill="{}"/>{sky}<text x="1160" y="622" text-anchor="end" font-family="sans-serif" font-size="16" fill="{}">{date}</text></svg>"#,
            theme.sky_bottom, theme.text
        ))
    };
    let reference = frame(end)?;
    gif_loop::encode_frames(&reference, size, scale, dates.len(), 20, |i| {
        frame(dates[i])
    })
}
