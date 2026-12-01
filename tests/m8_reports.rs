mod common;
use common::{activity_with, date, day, load_fixture, repo, today};
use git_constellation::{
    Options,
    model::{LanguageKey, ThemeName},
    plan_sky, rules, stats, timelapse,
};

#[test]
fn reports_reconcile_with_final_model_and_palette() {
    let mut o = Options {
        theme: ThemeName::Paper,
        ..Default::default()
    };
    o.names.insert(LanguageKey::Rust, "Ferris".into());
    for fixture in ["empty", "small", "medium", "large"] {
        let a = load_fixture(fixture);
        let (m, l) = plan_sky(&a, &o).unwrap();
        let s = stats::summary(&a, &o).unwrap();
        assert_eq!(s.stars_drawn, m.stars.len());
        assert_eq!(s.layout_star_cap, l.star_cap.unwrap_or(60));
        assert_eq!(
            s.repos_total,
            s.stars_drawn + s.filtered_repos + s.overflow_repos
        );
        assert_eq!(s.top_stars.len(), 5.min(m.stars.len()));
        for top in s.top_stars {
            let e = stats::explain(
                &a,
                &o,
                &format!("{}/{}", a.username.to_uppercase(), top.repo.to_uppercase()),
            )
            .unwrap();
            assert_eq!(e.score.total, top.score);
            let detail = e.star.unwrap();
            assert_eq!(detail.tier, top.tier);
            if detail.language == LanguageKey::Rust && detail.constellation.is_some() {
                assert_eq!(detail.constellation.as_deref(), Some("Ferris"));
            }
        }
    }
}
#[test]
fn selection_decisions_and_lookup_errors_are_distinct() {
    let mut fork = repo("fork");
    fork.is_fork = true;
    let mut first = repo("A");
    first.last_pushed = today();
    let mut second = first.clone();
    second.name = "B".into();
    let a = activity_with(vec![second, first, fork, repo("out"), repo("omit")]);
    let mut o = Options {
        max_stars: 1,
        include: vec!["a".into(), "b".into(), "fork".into(), "omit".into()],
        exclude: vec!["omit".into()],
        ..Default::default()
    };
    for (name, cause) in [
        ("b", "below_cap"),
        ("fork", "fork_disabled"),
        ("out", "outside_include"),
        ("omit", "excluded"),
    ] {
        let result = stats::explain(&a, &o, name).unwrap();
        assert_eq!(result.selection_reason, cause);
        assert!(result.star.is_none());
        if name == "b" {
            assert_eq!(result.eligible_rank, Some(2));
        }
    }
    let first = stats::explain(&a, &o, "A").unwrap().star.unwrap();
    assert!(first.founding && first.fresh && first.constellation.is_none());
    o.include = vec!["fork".into()];
    o.include_forks = true;
    let fork = stats::explain(&a, &o, "fork").unwrap().star.unwrap();
    assert!(fork.borrowed && fork.tier == 1);
    for query in ["missing", "another/A"] {
        assert!(stats::explain(&a, &o, query).is_err());
    }
    let a = activity_with(vec![repo("Café"), repo("café")]);
    assert!(
        stats::explain(&a, &o, "café")
            .err()
            .unwrap()
            .to_string()
            .contains("ambiguous")
    );
}

#[test]
fn explains_recency_boundaries_and_population_demotion() {
    let a = load_fixture("medium");
    let mut o = Options::default();
    for days in [14, 15] {
        let repo = &a.repos[0];
        let today = repo.last_pushed + chrono::Days::new(days);
        o.date = Some(today);
        assert_eq!(
            stats::explain(&a, &o, &repo.name)
                .unwrap()
                .score
                .recency_bonus,
            rules::recency_bonus(days as i64)
        );
    }
    let demoted = stats::explain(&a, &Options::default(), "pebble-ui").unwrap();
    assert!(demoted.score.raw_tier > demoted.star.unwrap().tier);
    assert!(stats::explain(&load_fixture("edge"), &Options::default(), "café-menu").is_ok());
}

#[test]
fn dates_include_endpoints_and_shrink_short_windows() {
    let mut a = activity_with(vec![]);
    a.account_created = date(2024, 2, 28);
    a.fetched_on = date(2024, 3, 1);
    assert_eq!(
        timelapse::cutoffs(&a, a.fetched_on, 50, false).unwrap(),
        [a.account_created, date(2024, 2, 29), a.fetched_on]
    );
    assert_eq!(
        timelapse::cutoffs(&a, a.account_created, 2, false).unwrap(),
        [a.account_created]
    );
    assert_eq!(
        timelapse::cutoffs(&a, a.fetched_on, 2, true).unwrap(),
        [a.fetched_on]
    );
    assert!(timelapse::cutoffs(&a, date(2024, 3, 2), 2, true).is_err());
    assert!(timelapse::cutoffs(&a, date(2024, 2, 27), 2, false).is_err());
    for n in [1, 51] {
        assert!(timelapse::cutoffs(&a, a.fetched_on, n, false).is_err());
    }
    a.account_created = date(2020, 1, 1);
    let cut = timelapse::cutoffs(&a, a.fetched_on, 50, false).unwrap();
    assert_eq!(cut.len(), 50);
    assert_eq!((cut[49] - cut[0]).num_days(), 364);
    assert!(cut.windows(2).all(|w| w[1] > w[0]));
}

#[test]
fn dated_projection_uses_evidence_available_through_cutoff() {
    let cutoff = date(2024, 2, 29);
    let future = date(2024, 3, 3);
    let mut r = repo("known");
    r.last_pushed = future;
    r.daily_commits = Some(vec![
        day(date(2023, 1, 1), 18),
        day(cutoff, 3),
        day(future, 29),
    ]);
    let mut later = repo("later");
    later.created = future;
    let mut unknown = repo("unknown");
    unknown.commits_last_year = 400;
    unknown.last_pushed = future;
    let mut a = activity_with(vec![r, later, unknown]);
    a.fetched_on = future;
    a.days = vec![day(cutoff, 1), day(future, 12)];
    a.merged_prs_30d = 3;
    let p = timelapse::project(&a, cutoff).unwrap();
    assert_eq!(p.repos.len(), 2);
    assert_eq!(p.days, vec![day(cutoff, 1)]);
    assert_eq!(p.repos[0].commits_last_year, 3);
    assert_eq!(p.repos[0].last_pushed, cutoff);
    assert_eq!(p.repos[1].commits_last_year, 0);
    assert_eq!(p.repos[1].last_pushed, p.repos[1].created);
    assert_eq!(p.merged_prs_30d, 0);
    assert_eq!(timelapse::project(&a, future).unwrap(), a);
}

#[test]
fn text_is_safe_to_print_and_card_strings_survive_xml() {
    let mut a = load_fixture("small");
    a.username = "星<&>🌙".repeat(35);
    let svg = git_constellation::card::render(&a, &Options::default()).unwrap();
    let doc = usvg::roxmltree::Document::parse(&svg).unwrap();
    let root = doc.root_element();
    assert_eq!(root.attribute("viewBox"), Some("0 0 1200 630"));
    assert!(
        root.first_element_child()
            .unwrap()
            .text()
            .unwrap()
            .contains(&a.username)
    );
    let headings: Vec<_> = doc
        .descendants()
        .filter(|n| {
            n.has_tag_name("g")
                && n.attribute("aria-label")
                    .is_some_and(|s| s.starts_with('@'))
        })
        .collect();
    assert_eq!(headings.len(), 1);
    assert!(
        headings[0].attribute("aria-label").unwrap().chars().count() < a.username.chars().count()
    );
    assert!(
        git_constellation::lint::svg_hard_checks(&svg)
            .into_iter()
            .all(|c| c.passed)
    );
    a.username = "x\x1b[31m\nnext".into();
    let summary = stats::summary(&a, &Options::default()).unwrap();
    assert!(!summary.to_string().contains('\x1b'));
    assert_eq!(
        serde_json::to_value(&summary).unwrap()["username"],
        a.username
    );
}
