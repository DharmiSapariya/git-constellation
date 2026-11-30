//! Text and JSON reports sourced from the same successful layout as render.
use crate::{
    Activity, Options, SkyError, art::stars::star_palette, model::LanguageKey, plan_sky, rules,
    theme::Theme,
};
use chrono::NaiveDate;
use serde::Serialize;
use std::fmt::{self, Display, Formatter};

pub fn terminal(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '�' } else { c })
        .collect()
}

#[derive(Serialize)]
pub struct TopStar {
    pub repo: String,
    pub score: f64,
    pub tier: u8,
}
#[derive(Serialize)]
pub struct MoonSummary {
    pub phase: String,
    pub mood: String,
}
#[derive(Serialize)]
pub struct Summary {
    pub username: String,
    pub as_of: NaiveDate,
    pub repos_total: usize,
    pub stars_drawn: usize,
    pub overflow_repos: usize,
    pub filtered_repos: usize,
    pub constellations: usize,
    pub wanderers: usize,
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub moon: MoonSummary,
    pub top_stars: Vec<TopStar>,
    pub layout_star_cap: usize,
}
pub fn summary(activity: &Activity, options: &Options) -> Result<Summary, SkyError> {
    let (model, layout) = plan_sky(activity, options)?;
    Ok(summarize_plan(activity, options, model, &layout))
}

fn summarize_plan(
    activity: &Activity,
    options: &Options,
    model: crate::SkyModel,
    layout: &crate::Layout,
) -> Summary {
    let stars_drawn = model.stars.len();
    Summary {
        username: model.username,
        as_of: options.date.unwrap_or(activity.fetched_on),
        repos_total: activity.repos.len(),
        stars_drawn,
        overflow_repos: model.overflow_count,
        filtered_repos: activity.repos.len() - stars_drawn - model.overflow_count,
        constellations: model.constellations.len(),
        wanderers: layout.wanderers.len(),
        current_streak_days: model.current_streak,
        longest_streak_days: model.longest_streak,
        moon: MoonSummary {
            phase: format!("{:?}", model.moon.phase).to_ascii_lowercase(),
            mood: format!("{:?}", model.moon.mood).to_ascii_lowercase(),
        },
        top_stars: model
            .stars
            .iter()
            .take(5)
            .map(|s| TopStar {
                repo: s.repo.clone(),
                score: s.score,
                tier: s.tier.number(),
            })
            .collect(),
        layout_star_cap: layout
            .star_cap
            .unwrap_or(options.max_stars.min(rules::MAX_STARS)),
    }
}
impl Display for Summary {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "@{} · {}", terminal(&self.username), self.as_of)?;
        writeln!(
            f,
            "{} repositories · {} drawn · {} overflow · {} filtered",
            self.repos_total, self.stars_drawn, self.overflow_repos, self.filtered_repos
        )?;
        writeln!(
            f,
            "{} constellations · {} wanderers · star cap {}",
            self.constellations, self.wanderers, self.layout_star_cap
        )?;
        writeln!(
            f,
            "Streak: {} days current, {} days longest · {} {} moon",
            self.current_streak_days, self.longest_streak_days, self.moon.mood, self.moon.phase
        )?;
        if self.top_stars.is_empty() {
            return write!(f, "No stars in this sky.");
        }
        write!(f, "Brightest stars")?;
        for star in &self.top_stars {
            write!(
                f,
                "\n  {} · tier {} · {:.2}",
                terminal(&star.repo),
                star.tier,
                star.score
            )?;
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Score {
    pub stars: u32,
    pub commits_last_year: u32,
    pub last_pushed: NaiveDate,
    pub stars_term: f64,
    pub commits_term: f64,
    pub recency_bonus: f64,
    pub total: f64,
    pub raw_tier: u8,
}
#[derive(Serialize)]
pub struct StarDetail {
    pub tier: u8,
    pub borrowed: bool,
    pub language: LanguageKey,
    pub body_color: String,
    pub constellation: Option<String>,
    pub founded_on: NaiveDate,
    pub founding: bool,
    pub fresh: bool,
    pub dormant: bool,
    pub archived: bool,
    pub forks: u32,
    pub eligible_orbit_moons: u8,
}
#[derive(Serialize)]
pub struct Explanation {
    pub username: String,
    pub as_of: NaiveDate,
    pub repo: String,
    pub selected: bool,
    pub selection_reason: &'static str,
    pub score: Score,
    pub star: Option<StarDetail>,
    pub eligible_rank: Option<usize>,
    pub layout_star_cap: usize,
}
pub fn explain(
    activity: &Activity,
    options: &Options,
    query: &str,
) -> Result<Explanation, SkyError> {
    let name = if let Some((owner, name)) = query.split_once('/') {
        if !owner.eq_ignore_ascii_case(&activity.username) {
            return Err(SkyError::InvalidOption(format!(
                "owner {owner} differs from snapshot owner {}",
                activity.username
            )));
        }
        name
    } else {
        query
    };
    let mut hits = activity
        .repos
        .iter()
        .filter(|r| r.name.eq_ignore_ascii_case(name));
    let repo = hits.next().ok_or_else(|| {
        SkyError::InvalidOption(format!("repository {name} is absent from this snapshot"))
    })?;
    if hits.next().is_some() {
        return Err(SkyError::InvalidActivity(format!(
            "ambiguous repository {name}; remove duplicate records"
        )));
    }
    let (model, layout) = plan_sky(activity, options)?;
    let as_of = options.date.unwrap_or(activity.fetched_on);
    let breakdown = rules::score_breakdown(repo, as_of);
    let score = Score {
        stars: repo.stars,
        commits_last_year: repo.commits_last_year,
        last_pushed: repo.last_pushed,
        stars_term: breakdown.stars_term,
        commits_term: breakdown.commits_term,
        recency_bonus: breakdown.recency_bonus,
        total: breakdown.total(),
        raw_tier: rules::tier_for_score(breakdown.total()).number(),
    };
    let star = model
        .stars
        .iter()
        .enumerate()
        .find(|(_, s)| s.repo == repo.name)
        .map(|(index, s)| StarDetail {
            tier: s.tier.number(),
            borrowed: s.borrowed,
            language: s.language,
            body_color: star_palette(&Theme::for_options(options), s).body,
            constellation: layout
                .constellations
                .iter()
                .position(|group| group.stars.contains(&index))
                .and_then(|i| model.constellations.get(i))
                .map(|c| c.name.clone()),
            founded_on: repo.created,
            founding: s.founding,
            fresh: s.fresh,
            dormant: s.dormant,
            archived: repo.is_archived,
            forks: repo.forks,
            eligible_orbit_moons: s.orbit_moons,
        });
    let selected = star.is_some();
    let eligible_rank = rules::ranked(activity, options, as_of)
        .iter()
        .position(|(r, _)| r.name == repo.name)
        .map(|i| i + 1);
    Ok(Explanation {
        username: activity.username.clone(),
        as_of,
        repo: repo.name.clone(),
        selected,
        selection_reason: if selected {
            "selected"
        } else {
            rules::filtered(repo, options).unwrap_or("below_cap")
        },
        score,
        star,
        eligible_rank,
        layout_star_cap: layout
            .star_cap
            .unwrap_or(options.max_stars.min(rules::MAX_STARS)),
    })
}
impl Display for Explanation {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let s = &self.score;
        writeln!(
            f,
            "{}/{} · {} · {}",
            terminal(&self.username),
            terminal(&self.repo),
            self.as_of,
            match self.selection_reason {
                "excluded" => "excluded by name",
                "outside_include" => "outside the configured include list",
                "fork_disabled" => "forks disabled (use --include-forks to include this repo)",
                "below_cap" => "below the effective star cap",
                other => other,
            }
        )?;
        write!(
            f,
            "Score {:.3} = {:.3} ({} stars) + {:.3} ({} commits) + {:.3} (last push {})",
            s.total,
            s.stars_term,
            s.stars,
            s.commits_term,
            s.commits_last_year,
            s.recency_bonus,
            s.last_pushed
        )?;
        if let Some(rank) = self.eligible_rank {
            write!(
                f,
                "\nEligible rank {rank} · sky cap {}",
                self.layout_star_cap
            )?;
        }
        if let Some(star) = &self.star {
            let why = if star.borrowed {
                "borrowed fork"
            } else if star.tier < s.raw_tier {
                "population cap"
            } else {
                "score tier"
            };
            write!(
                f,
                "\nRaw tier {} → displayed tier {} ({why}) · {:?} {} · {}",
                s.raw_tier,
                star.tier,
                star.language,
                star.body_color,
                terminal(star.constellation.as_deref().unwrap_or("wanderer"))
            )?;
            write!(
                f,
                "\nCreated {} · first light {} · fresh {} · dormant {} · archived {} · {} forks · {} eligible orbit moons",
                star.founded_on,
                star.founding,
                star.fresh,
                star.dormant,
                star.archived,
                star.forks,
                star.eligible_orbit_moons
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summary_describes_the_successful_crowded_layout_retry() {
        let activity = Activity::from_json(include_str!("../tests/fixtures/large.json")).unwrap();
        let options = Options::default();
        let mut attempts = Vec::new();
        let (model, layout) = crate::plan_with_layout(&activity, &options, |m, o| {
            attempts.push(o.max_stars);
            if o.max_stars > 48 {
                Err(SkyError::Layout("crowded".into()))
            } else {
                crate::layout::compute(m, o)
            }
        })
        .unwrap();
        assert_eq!(attempts, [60, 48]);
        let drawn = model.stars.len();
        let report = summarize_plan(&activity, &options, model, &layout);
        assert_eq!((report.layout_star_cap, report.stars_drawn), (48, drawn));
        assert_eq!(
            report.repos_total,
            drawn + report.filtered_repos + report.overflow_repos
        );
    }
}
