# Make your first constellation

## Install version 0.1.0 and render an included sky

Unpack the source archive. Install Rust 1.99.1 and Cargo, open the unpacked
directory containing Cargo.toml, then run the commands below. The first install
needs access to the locked Cargo dependencies. Put Cargo's bin directory on PATH
(the usual Unix location is ~/.cargo/bin). The macOS ARM64 native ZIP also
contains a standalone constel executable. Verify its companion SHA-256 file,
unzip it, and run chmod +x constel before placing it on PATH. Linux x86-64 and
Windows x64 are CI targets pending hosted verification.

```sh
cargo install --locked --path .
mkdir first-sky
cd first-sky
constel init
constel render --from-file examples/activity.json --out constellation.svg
constel stats --from-file examples/activity.json --json
```

Open constellation.svg in a browser. To watch edits, run
`constel preview --from-file examples/activity.json --port 0` and open the URL
it prints. Ctrl-C stops the server. A malformed edit leaves the last sky on screen.

## Make a GitHub profile sky

Use a personal account. Supply a GitHub token via the environment using your
shell's secret manager. The first nonblank value of GH_TOKEN, then GITHUB_TOKEN,
wins. Public repository metadata, issues, pull requests and contents must be
readable. A token restricted to public data suffices. No write permission is
needed for acquisition. Missing credentials produce an error before connecting.
For example, if already signed in to GitHub CLI, run this in a POSIX shell:

```sh
export GH_TOKEN="$(gh auth token)"
owner="$(gh api user --jq .login)"
constel fetch "$owner" --out activity.json
constel render --from-file activity.json --out dark.svg
constel render --from-file activity.json --theme paper --out light.svg
constel render --from-file activity.json --static --out still.svg
```

Render, stats, card and timelapse also accept the account as their only source.
For example, `constel render "$owner" --out live.svg` starts a fresh acquisition.
Use `constel explain OWNER/REPO --json` for a live explanation. Use a frozen file
to reproduce prior results. Set --date to model a different day with the
snapshot's available history. The acquisition clock always uses current UTC.

In the root of your personal GitHub profile repository, run
`constel init --profile`. Copy the entire unpacked source under
tools/git-constellation/ so the local composite Action and its Cargo manifest
are present. Commit it with the generated workflow and config. Follow PROFILE.md
for the embed. The workflow can run manually and at 03:17 UTC. Repository rules
must allow the publish job to write to the default branch. Only that job requests
write permission. The generate job uses the built-in read token. The first
successful run creates constellation/dark.svg, light.svg and still.svg.

For an artifact-only workflow use the same composite Action and omit the publish
job. Choose exactly one input, account (with token) or snapshot. Optional inputs
are config and output. Paths are relative to the consumer workspace. The output
directory must be dedicated to the three SVGs. Outputs dark, light and still
identify the files. GitHub-hosted Ubuntu, Rust 1.99.1 or newer, Python 3 and
Cargo dependency access are prerequisites. For an unpublished candidate, vendor
the source as described above.

## What GitHub data the sky measures

| Activity field | Source and meaning |
|---|---|
| username, account_created, fetched_on | GitHub User login and createdAt, UTC acquisition day. Organizations are unsupported. |
| repos | User.repositories filtered by PUBLIC and OWNER, checked against canonical login. Forks and archives included. Keyed by node ID. Last observation wins across a rename. Sorted by name. |
| stars, forks, open_issues | Repository stargazerCount, forkCount and open issues total. Pull requests have a separate connection. |
| created, last_pushed | UTC createdAt and pushedAt. A never-pushed empty repo uses its creation day. Missing push time on a populated repo fails acquisition. |
| primary_language, languages, topics | Nullable primary language, sorted language and topic names. More than 100 languages or topics on one repo fails visibly. |
| daily_commits, commits_last_year | Dated commits reachable from the captured default branch head with the user's linked primary Git author identity. Filter by committedDate, starting at UTC midnight 364 days before the fetch day through the captured instant. An empty branch on an empty repo yields a known empty history. |
| days | Sum of the above across owned public repos, deduplicated by commit OID across forks. This is a public commit calendar. It excludes private work, other owners' repos, non-default-branch-only work, unlinked authors and coauthor-only credits. |
| merged_prs_30d, closed_issues_30d | Public search counts for PRs authored by the user and merged, and currently closed public issues authored by the user and closed, from 00:00 UTC 29 days earlier through acquisition. A different person may have merged or closed them. |
| private_contribution_count | Unavailable (null). No private aggregate is collected. |

Inventory pages contain 30 repos and history pages up to 100 commits.
The API has no cross-request transaction. Facts such as stars or issue counts
can change during acquisition. The adapter pins each traversed commit graph to
its observed head. It aborts on required partial data, ownership or visibility
mismatch, invalid cursors or exhausted budgets. Maximum 500 HTTP attempts,
4 MiB per response, 20 seconds per request, 160 seconds before starting a new
attempt, and three attempts per query. Long rate-limit waits return an error.
Wait for GitHub's reset and retry fetch. The last successfully written image
or snapshot remains available. Use a saved file for large histories that exceed
the traversal budget. The shipped query documents are under src/graphql/.

## Output sizes and configuration

The working directory's constellation.toml is optional. Use --config for an
explicit file. Fix any reported invalid key, range or colour and rerun. Width
and height set the ordinary sky viewport from 200 to 4000 pixels per side.
Composition uses a 1200 × 600 viewBox, preserving its aspect ratio. Cards and
dated timelapses have a 1200 × 630 base canvas. Raster scale multiplies the
export size. Spectral Italic and Inter are shaped from bundled fonts and exported as shared glyph outlines. CLI label rendering uses those paths in SVG, PNG and GIF. Unsupported characters use visible boxed placeholders, emit a warning, and retain their original text in accessible titles. A [colors] table,
for example `rust = "#73daca"`, changes the star palette before dormant and
paper-theme adjustments. Explain reports the effective body colour.

Animated sky GIFs have 50 frames. Timelapse accepts 2–50 requested frames
and uses 200 ms per dated frame. Work is limited to 60 million pixel-frames.
Lower --scale or the timelapse frame count when needed. Older snapshots can omit
daily_commits. Earlier frames then use zero known commits for that repo. Stars,
forks, languages and archive status reflect the captured snapshot.
