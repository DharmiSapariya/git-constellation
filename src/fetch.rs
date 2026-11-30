//! Public, user-owned default-branch activity from GitHub GraphQL.
use crate::{
    Activity, SkyError,
    model::{DayCount, Repo},
};
use chrono::{DateTime, Days, SecondsFormat, Utc};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    time::{Duration, Instant},
};

const INVENTORY: &str = include_str!("graphql/inventory.graphql");
const HISTORY: &str = include_str!("graphql/history.graphql");
const RECENT: &str = include_str!("graphql/recent.graphql");
type Result<T> = std::result::Result<T, SkyError>;
fn err(message: &str) -> SkyError {
    SkyError::Fetch(message.into())
}
fn required<T: DeserializeOwned>(v: &Value) -> Result<T> {
    serde_json::from_value(v.clone())
        .map_err(|_| err("incomplete or malformed response from GitHub"))
}
fn credential(get: impl Fn(&str) -> Option<String>) -> Result<String> {
    ["GH_TOKEN", "GITHUB_TOKEN"]
        .iter()
        .find_map(|k| get(k).filter(|s| !s.trim().is_empty()))
        .ok_or_else(|| {
            err("set GH_TOKEN or GITHUB_TOKEN to a token with public repository read access")
        })
}
fn envelope(bytes: &[u8]) -> Result<Value> {
    let mut v: Value = serde_json::from_slice(bytes).map_err(|_| err("invalid GitHub JSON"))?;
    if v.get("errors").is_some() || !v["data"].is_object() {
        return Err(err(
            "GitHub rejected the query or returned partial data; check token access and rate limits",
        ));
    }
    Ok(v["data"].take())
}
struct Client {
    agent: ureq::Agent,
    token: String,
    started: Instant,
    requests: u32,
}
impl Client {
    fn query(&mut self, query: &str, variables: Value) -> Result<Value> {
        self.query_at(
            "https://api.github.com/graphql",
            query,
            variables,
            std::thread::sleep,
        )
    }
    fn query_at(
        &mut self,
        endpoint: &str,
        query: &str,
        variables: Value,
        mut wait: impl FnMut(Duration),
    ) -> Result<Value> {
        let payload = serde_json::to_vec(&json!({ "query":query,"variables":variables }))?;
        for attempt in 0..3 {
            self.requests += 1;
            if self.requests > 500 || self.started.elapsed() >= Duration::from_secs(160) {
                return Err(err(
                    "public history exceeds acquisition budget; no snapshot written",
                ));
            }
            let response = self
                .agent
                .post(endpoint)
                .header("Authorization", &format!("Bearer {}", self.token))
                .header("User-Agent", "git-constellation")
                .header("Content-Type", "application/json")
                .send(payload.as_slice());
            let mut delay = 1 << attempt;
            if let Ok(mut r) = response {
                let status = r.status().as_u16();
                let header = |name: &str| r.headers().get(name).and_then(|s| s.to_str().ok());
                let limited =
                    header("x-ratelimit-remaining") == Some("0") || header("retry-after").is_some();
                match status {
                    200 => {
                        return envelope(
                            &r.body_mut()
                                .with_config()
                                .limit(4 * 1024 * 1024)
                                .read_to_vec()
                                .map_err(|_| err("interrupted or oversized GitHub response"))?,
                        );
                    }
                    401 => return Err(err("invalid credential; replace GH_TOKEN or GITHUB_TOKEN")),
                    404 => return Err(err("account or API resource inaccessible")),
                    429 | 502..=504 | 500 => {}
                    403 if limited => {}
                    403 => {
                        return Err(err(
                            "access denied; check token permissions or retry after GitHub's secondary rate limit clears",
                        ));
                    }
                    _ => return Err(err("GitHub rejected the request")),
                }
                if let Some(value) = header("retry-after") {
                    delay = value.parse().map_err(|_| err("throttled; retry later"))?;
                }
                if limited
                    && let Some(reset) =
                        header("x-ratelimit-reset").and_then(|s| s.parse::<i64>().ok())
                {
                    delay = delay.max(reset.saturating_sub(Utc::now().timestamp()).max(0) as u64);
                }
            } else if !matches!(response, Err(ureq::Error::Timeout(_) | ureq::Error::Io(_))) {
                return Err(err("secure connection to GitHub failed"));
            }
            if attempt == 2 || delay > 8 {
                return Err(err("GitHub unavailable or throttled; retry later"));
            }
            wait(Duration::from_secs(delay));
        }
        Err(err("retry budget exhausted"))
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    has_next_page: bool,
    end_cursor: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page<T> {
    nodes: Vec<T>,
    page_info: Info,
}
fn advance(info: Info, seen: &mut HashSet<String>) -> Result<Option<String>> {
    if !info.has_next_page {
        return Ok(None);
    }
    info.end_cursor
        .filter(|c| !c.is_empty() && seen.insert(c.clone()))
        .map(Some)
        .ok_or_else(|| err("missing or repeated pagination cursor"))
}
#[derive(Deserialize)]
struct Name {
    name: String,
}
#[derive(Deserialize)]
struct Owner {
    login: String,
}
#[derive(Deserialize)]
struct Topic {
    topic: Name,
}
#[derive(Deserialize)]
struct Target {
    oid: String,
}
#[derive(Deserialize)]
struct Branch {
    target: Target,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Issues {
    total_count: u32,
}
// GraphQL nullable fields may explicitly contain null, but must be present.
fn nullable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    de: D,
) -> std::result::Result<Option<T>, D::Error> {
    Option::deserialize(de)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    id: String,
    name: String,
    visibility: String,
    owner: Owner,
    created_at: DateTime<Utc>,
    #[serde(deserialize_with = "nullable")]
    pushed_at: Option<DateTime<Utc>>,
    stargazer_count: u32,
    fork_count: u32,
    is_fork: bool,
    is_archived: bool,
    is_empty: bool,
    #[serde(deserialize_with = "nullable")]
    primary_language: Option<Name>,
    issues: Issues,
    languages: Page<Name>,
    repository_topics: Page<Topic>,
    #[serde(deserialize_with = "nullable")]
    default_branch_ref: Option<Branch>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    id: String,
    login: String,
    created_at: DateTime<Utc>,
    repositories: Page<Repository>,
}
fn counts(m: BTreeMap<chrono::NaiveDate, u32>) -> Vec<DayCount> {
    m.into_iter()
        .map(|(date, count)| DayCount { date, count })
        .collect()
}
fn increment(m: &mut BTreeMap<chrono::NaiveDate, u32>, date: chrono::NaiveDate) -> Result<()> {
    let n = m.entry(date).or_default();
    *n = n
        .checked_add(1)
        .ok_or_else(|| err("activity count overflow"))?;
    Ok(())
}
fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}
fn collect(
    login: &str,
    now: DateTime<Utc>,
    mut query: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Activity> {
    let today = now.date_naive();
    let since = (today - Days::new(364))
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_utc();
    let mut cursor = None::<String>;
    let mut cursors = HashSet::new();
    let mut inventory = BTreeMap::new();
    let mut identity = None;
    loop {
        let v = query(INVENTORY, json!({"login":login,"cursor":cursor}))?;
        if v["user"].is_null() {
            return Err(err(
                "user not accessible; provide a public personal account login (organizations are unsupported)",
            ));
        }
        let u: User = required(&v["user"])?;
        let key = (u.id, u.login, u.created_at);
        if !key.1.eq_ignore_ascii_case(login) || identity.as_ref().is_some_and(|k| k != &key) {
            return Err(err("account identity changed during pagination"));
        }
        for r in u.repositories.nodes {
            if r.visibility != "PUBLIC" || !r.owner.login.eq_ignore_ascii_case(&key.1) {
                return Err(err("repository visibility or ownership changed"));
            }
            inventory.insert(r.id.clone(), r);
        }
        identity = Some(key);
        cursor = advance(u.repositories.page_info, &mut cursors)?;
        if cursor.is_none() {
            break;
        }
    }
    let (id, username, created) = identity.unwrap();
    let mut repos = Vec::new();
    let mut calendar = BTreeMap::new();
    let mut account_oids = HashSet::new();
    let mut names = HashSet::new();
    for (_, r) in inventory {
        if !names.insert(r.name.to_ascii_lowercase()) {
            return Err(err("inconsistent repository identity"));
        }
        if r.languages.page_info.has_next_page || r.repository_topics.page_info.has_next_page {
            return Err(err(
                "repository exceeds the 100 language/topic acquisition limit",
            ));
        }
        let mut daily = BTreeMap::new();
        let mut seen = HashSet::new();
        if let Some(branch) = r.default_branch_ref {
            let mut cursor = None::<String>;
            let mut cursors = HashSet::new();
            loop {
                let v = query(
                    HISTORY,
                    json!({"repo":r.id,"oid":branch.target.oid,"author":id,"since":stamp(since),"until":stamp(now),"cursor":cursor}),
                )?;
                let n = &v["node"];
                if n["id"] != r.id || n["visibility"] != "PUBLIC" || n["owner"]["login"] != username
                {
                    return Err(err("repository changed during history acquisition"));
                }
                let page: Page<Value> = required(&n["object"]["history"])?;
                for c in page.nodes {
                    if c.get("author").is_none() {
                        return Err(err("missing commit attribution"));
                    }
                    if c["author"]["user"]["id"] != id {
                        continue;
                    }
                    let oid: String = required(&c["oid"])?;
                    let date: DateTime<Utc> = required(&c["committedDate"])?;
                    if (since..=now).contains(&date) && seen.insert(oid.clone()) {
                        increment(&mut daily, date.date_naive())?;
                        if account_oids.insert(oid) {
                            increment(&mut calendar, date.date_naive())?;
                        }
                    }
                }
                cursor = advance(page.page_info, &mut cursors)?;
                if cursor.is_none() {
                    break;
                }
            }
        } else if !r.is_empty {
            return Err(err("nonempty repository has no accessible default branch"));
        }
        let mut languages: Vec<_> = r.languages.nodes.into_iter().map(|n| n.name).collect();
        languages.sort();
        languages.dedup();
        let mut topics: Vec<_> = r
            .repository_topics
            .nodes
            .into_iter()
            .map(|n| n.topic.name)
            .collect();
        topics.sort();
        topics.dedup();
        let pushed = r
            .pushed_at
            .or(r.is_empty.then_some(r.created_at))
            .ok_or_else(|| err("missing push date"))?;
        repos.push(Repo {
            name: r.name,
            created: r.created_at.date_naive(),
            last_pushed: pushed.date_naive(),
            stars: r.stargazer_count,
            forks: r.fork_count,
            is_fork: r.is_fork,
            is_archived: r.is_archived,
            primary_language: r.primary_language.map(|n| n.name),
            languages,
            topics,
            commits_last_year: seen
                .len()
                .try_into()
                .map_err(|_| err("commit count overflow"))?,
            open_issues: r.issues.total_count,
            daily_commits: Some(counts(daily)),
        });
    }
    repos.sort_by(|a, b| a.name.cmp(&b.name));
    let window = format!("{}..{}", today - Days::new(29), stamp(now));
    let v = query(
        RECENT,
        json!({"prs":format!("is:public is:pr author:{username} merged:{window}"),"issues":format!("is:public is:issue is:closed author:{username} closed:{window}")}),
    )?;
    Ok(Activity {
        username,
        account_created: created.date_naive(),
        fetched_on: today,
        days: counts(calendar),
        merged_prs_30d: required(&v["prs"]["issueCount"])?,
        closed_issues_30d: required(&v["issues"]["issueCount"])?,
        repos,
        private_contribution_count: None,
    })
}
pub fn acquire(login: &str) -> Result<Activity> {
    crate::cli::owner_name(login).map_err(SkyError::Fetch)?;
    let token = credential(|k| std::env::var(k).ok())?;
    let agent = agent();
    let mut client = Client {
        agent,
        token,
        started: Instant::now(),
        requests: 0,
    };
    let now = Utc::now();
    let activity = collect(login, now, |q, v| client.query(q, v))?;
    if std::env::var("CONSTEL_FETCH_TRACE").as_deref() == Ok("1") {
        eprintln!(
            "public acquisition: {} requests through {} UTC; {} repositories",
            client.requests,
            stamp(now),
            activity.repos.len()
        );
    }
    Ok(activity)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn now() -> DateTime<Utc> {
        "2024-02-29T12:34:56Z".parse().unwrap()
    }
    fn page(nodes: Value, next: Option<&str>) -> Value {
        json!({"nodes":nodes,"pageInfo":{"hasNextPage":next.is_some(),"endCursor":next}})
    }
    fn repository() -> Value {
        json!({"id":"r","name":"sky","visibility":"PUBLIC","owner":{"login":"Ada"},"createdAt":"2020-01-01T00:00:00Z","pushedAt":null,"isEmpty":true,"primaryLanguage":null,"isArchived":false,"isFork":false,"defaultBranchRef":null,"issues":{"totalCount":2},"stargazerCount":4,"forkCount":1,"languages":page(json!([]),None),"repositoryTopics":page(json!([]),None)})
    }
    fn inventory(nodes: Value, next: Option<&str>) -> Value {
        json!({"user":{"id":"u","login":"Ada","createdAt":"2019-06-01T03:00:00Z","repositories":page(nodes,next)}})
    }
    fn recent() -> Value {
        json!({"prs":{"issueCount":3},"issues":{"issueCount":8}})
    }
    #[test]
    fn empty_account_and_credentials() {
        let mut calls = 0;
        let a = collect("ada", now(), |doc, _| {
            calls += 1;
            Ok(if doc == INVENTORY {
                inventory(json!([]), None)
            } else {
                recent()
            })
        })
        .unwrap();
        assert_eq!(calls, 2);
        assert!(a.days.is_empty());
        assert_eq!(a.private_contribution_count, None);
        assert_eq!(credential(|k| Some(k.into())).unwrap(), "GH_TOKEN");
        assert_eq!(
            credential(|k| (k == "GITHUB_TOKEN").then(|| "secondary".into())).unwrap(),
            "secondary"
        );
        assert!(credential(|_| None).is_err());
    }
    #[test]
    fn paginated_renamed_repo_and_attributed_leap_day() {
        let mut r = repository();
        r["defaultBranchRef"] = json!({"target":{"oid":"head"}});
        r["pushedAt"] = json!("2024-02-29T01:00:00Z");
        r["isEmpty"] = json!(false);
        let mut calls = 0;
        let actual=collect("Ada",now(),|doc,v|{
            calls+=1;
            Ok(if doc==INVENTORY {
                if v["cursor"].is_null(){inventory(json!([r]),Some("next"))}
                else{r["name"]=json!("renamed");inventory(json!([r]),None)}
            }else if doc==HISTORY{
                assert_eq!(v["since"],"2023-03-02T00:00:00Z");assert_eq!(v["oid"],"head");
                let commit=|oid,author,date|json!({"oid":oid,"author":{"user":{"id":author}},"committedDate":date});
                let c=commit("a","u","2024-02-29T12:34:56Z");
                let p=if v["cursor"].is_null(){page(json!([c]),Some("history2"))}else{page(json!([c,commit("b","other","2024-02-01T00:00:00Z"),commit("old","u","2023-03-01T23:59:59Z")]),None)};
                json!({"node":{"id":"r","visibility":"PUBLIC","owner":{"login":"Ada"},"object":{"history":p}}})
            }else{
                assert_eq!(doc,RECENT);assert!(v["prs"].as_str().unwrap().contains("is:public is:pr author:Ada merged:2024-01-31.."));recent()
            })
        }).unwrap();
        assert_eq!(calls, 5);
        assert_eq!(actual.repos.len(), 1);
        assert_eq!(actual.repos[0].name, "renamed");
        assert_eq!(actual.days[0].count, 1);
        assert_eq!(
            actual.repos[0].daily_commits.as_ref().unwrap(),
            &actual.days
        );
        assert_eq!(actual.repos[0].primary_language, None);
        assert_eq!(actual.closed_issues_30d, 8);
        let saved = serde_json::to_string(&actual).unwrap();
        assert_eq!(
            crate::export::render_svg(&actual, &Default::default(), false).unwrap(),
            crate::export::render_svg(
                &Activity::from_json(&saved).unwrap(),
                &Default::default(),
                false
            )
            .unwrap()
        );
    }
    #[test]
    fn rejects_partial_private_missing_or_malformed_data() {
        for (field, val) in [
            ("visibility", json!("PRIVATE")),
            ("isEmpty", json!(false)),
            ("createdAt", json!("bad date")),
            ("owner", json!({"login":"other"})),
        ] {
            let mut r = repository();
            r[field] = val;
            let mut calls = 0;
            assert!(
                collect("Ada", now(), |_, _| {
                    calls += 1;
                    Ok(inventory(json!([r]), None))
                })
                .is_err()
            );
            assert_eq!(calls, 1);
        }
        assert!(collect("Ada", now(), |_, _| Ok(json!({"user":null}))).is_err());
        for bad in [
            br#"{"data":{},"errors":[{"message":"sentinel-secret"}]}"#.as_slice(),
            b"sentinel-secret",
        ] {
            assert!(
                !envelope(bad)
                    .unwrap_err()
                    .to_string()
                    .contains("sentinel-secret")
            );
        }
        let mut seen = HashSet::new();
        for c in [None, Some("x"), Some("x")] {
            let was_empty = seen.is_empty();
            let v = advance(
                Info {
                    has_next_page: true,
                    end_cursor: c.map(str::to_owned),
                },
                &mut seen,
            );
            assert_eq!(v.is_ok(), c.is_some() && was_empty);
        }
    }
    #[test]
    fn final_page_error_preserves_existing_output() {
        let path = std::env::temp_dir().join(format!("constel-fetch-{}", std::process::id()));
        std::fs::write(&path, b"previous").unwrap();
        let mut calls = 0;
        let result = collect("Ada", now(), |_, _| {
            calls += 1;
            if calls == 1 {
                Ok(inventory(json!([repository()]), Some("more")))
            } else {
                Err(err("interrupted"))
            }
        })
        .and_then(|a| crate::files::write(&path, &serde_json::to_vec(&a)?));
        assert!(result.is_err());
        assert_eq!(calls, 2);
        assert_eq!(std::fs::read(&path).unwrap(), b"previous");
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn timed_out_transport_terminates_after_three_attempts() {
        let server = tiny_http::Server::http(("127.0.0.1", 0)).unwrap();
        let endpoint = format!("http://{}/", server.server_addr());
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_millis(30)))
            .build()
            .into();
        let mut client = Client {
            agent,
            token: "sentinel-secret".into(),
            started: Instant::now(),
            requests: 0,
        };
        let mut waits = Vec::new();
        assert!(
            client
                .query_at(&endpoint, RECENT, json!({}), |d| waits.push(d))
                .is_err()
        );
        assert_eq!(client.requests, 3);
        assert_eq!(waits.len(), 2);
    }

    #[test]
    fn http_statuses_redaction_and_retry() {
        use tiny_http::{Header, Response, Server};
        for (statuses, delay, ok) in [
            (vec![401], None, false),
            (vec![403], None, false),
            (vec![404], None, false),
            (vec![429], Some("60"), false),
            (vec![503, 200], None, true),
            (vec![403, 200], Some("1"), true),
            (vec![500, 500, 500], None, false),
        ] {
            let server = Server::http(("127.0.0.1", 0)).unwrap();
            let url = format!("http://{}/", server.server_addr());
            let expected = statuses.len();
            let worker = std::thread::spawn(move || {
                for status in statuses {
                    let request = server
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap()
                        .unwrap();
                    let mut response = Response::from_string(if status == 200 {
                        r#"{"data":{}}"#
                    } else {
                        "sentinel-secret"
                    })
                    .with_status_code(status);
                    if let Some(delay) = delay {
                        response =
                            response.with_header(Header::from_bytes("Retry-After", delay).unwrap())
                    }
                    request.respond(response).unwrap();
                }
            });
            let mut client = Client {
                agent: agent(),
                token: "sentinel-secret".into(),
                started: Instant::now(),
                requests: 0,
            };
            let mut waits = Vec::new();
            let result = client.query_at(&url, RECENT, json!({}), |duration| waits.push(duration));
            worker.join().unwrap();
            assert_eq!(client.requests as usize, expected);
            assert_eq!(waits.len() + 1, expected);
            assert_eq!(result.is_ok(), ok);
            if let Err(e) = result {
                assert!(!e.to_string().contains("sentinel-secret"))
            }
        }
    }
}
