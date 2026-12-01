<div align="center">
  <img src="docs/readme/banner.svg" width="100%" alt="git-constellation. Your GitHub activity, drawn as a night sky.">
</div>

# git-constellation

Your GitHub profile already has a calendar. **git-constellation gives it a sky.** A repository you keep returning to can shine brighter over time. Repos in the same language gather into constellations. Look behind them and you can trace the past year across the Milky Way.

[Explore the sky](#read-the-sky) · [Render your first sky](#quick-start) · [Use your GitHub activity](#use-your-github-activity) · [Add it to your profile](#add-it-to-your-profile) · [Command reference](#command-reference)

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: light)" srcset="docs/readme/paper-still.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/midnight-still.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/readme/paper.svg">
  <img src="docs/readme/midnight.svg" width="100%" alt="An illustrated full sky with repository stars, five named constellations, a diagonal Milky Way and a smiling moon">
</picture>

<sub>An illustrated sky with fictional repository names. The renderer draws the artwork and animates the stars and background.</sub>

## Quick start

Use Rust **1.99.1** or newer. From the project root, build and render the included fixture without a GitHub token:

```sh
cargo run --release --locked -- render --from-file tests/fixtures/medium.json --out sky.svg
```

Open `sky.svg` in a browser. To install the `constel` command locally:

```sh
cargo install --locked --path .
constel --help
```

## Read the sky

<img src="docs/readme/field-key.svg" width="100%" alt="Four ways to read the sky. Repository stars, language lines, weekly commits and the streak moon.">

Start with a name such as *The Little Crab* and follow its connecting lines. Each point represents one repository. Then look behind the lines. The bright band cuts across the field and tracks weekly activity, so it tells a different story from the size of any single star.


| What you see | What it means |
| --- | --- |
| A bright star | A repository ranked by GitHub stars, attributed commits and push recency |
| Stars joined by lines | Repositories grouped by their primary language |
| A band of light | Weekly density of known public commits across the snapshot’s 365-day window |
| A moon with a face | The phase follows the current streak. Its expression follows recent active days. |
| A shooting star | A recent public pull request authored by the account and merged |
| A dotted ring or orbiting dot | A recent push or a fork count, depending on the marker |
| A ring marked *first light* | The oldest original repository in the sky |

### Why one star shines brighter

A repository's score combines GitHub stars, commits attributed to you in the snapshot window, and how recently the repo was pushed:

```text
score = ln(1 + GitHub stars) + 0.6 × ln(1 + attributed commits) + push recency bonus
```

The logarithm keeps very popular repositories from overwhelming the scene. The renderer limits the brightest tiers and places labels where they have clearance from lines and stars. If the field gets crowded, some labels are omitted. Use `constel stats` to see how many stars were drawn and `constel explain` to inspect a repo's score and selection.

### From activity to artwork

| Stage | What happens |
| --- | --- |
| Capture | Fetch public activity into an `activity.json` file, or start with an existing snapshot. |
| Score | Rank repositories, group their primary languages, and calculate the recent activity and streak. |
| Lay out | Seed the scene from the username. Place related stars near one another and reserve room for the moon and labels. |
| Draw | Render the sky and outline its labels in Spectral Italic and Inter. |
| Export | Save a self-contained animated SVG, a still PNG, or a GIF. |

Use the same snapshot and settings to reproduce the same SVG. Use `--seed` when you want to explore a different arrangement with the same activity data.

## Themes

**Midnight** is the default. **Paper** brings the same layout to a cream background with inked outlines. **Dusk**, **Aurora**, and **Sakura** shift the sky toward rose, teal, and soft pink. **Mono** keeps the constellation readable in grayscale.

<details>
<summary>Browse all six animated SVG themes</summary>


<table>
  <tr>
    <td width="50%"><a href="docs/readme/midnight.svg"><img src="docs/readme/midnight.svg" alt="Midnight theme with blue and violet night colours"></a><br><strong>Midnight</strong></td>
    <td width="50%"><a href="docs/readme/paper.svg"><img src="docs/readme/paper.svg" alt="Paper theme with an inked constellation on cream"></a><br><strong>Paper</strong></td>
  </tr>
  <tr>
    <td><a href="docs/readme/dusk.svg"><img src="docs/readme/dusk.svg" alt="Dusk theme with rose and violet colours"></a><br><strong>Dusk</strong></td>
    <td><a href="docs/readme/aurora.svg"><img src="docs/readme/aurora.svg" alt="Aurora theme with a teal night sky"></a><br><strong>Aurora</strong></td>
  </tr>
  <tr>
    <td><a href="docs/readme/sakura.svg"><img src="docs/readme/sakura.svg" alt="Sakura theme with soft pink accents"></a><br><strong>Sakura</strong></td>
    <td><a href="docs/readme/mono.svg"><img src="docs/readme/mono.svg" alt="Mono theme with a grayscale constellation"></a><br><strong>Mono</strong></td>
  </tr>
</table>

</details>

Set a theme with `--theme aurora`. Use `--static` for a still SVG or single-frame GIF. Animated SVGs honour the viewer’s reduced-motion preference.

## Use your GitHub activity

For live data, use a GitHub credential with read access to public repository data. If you already signed into the GitHub CLI:

```sh
owner="$(gh api user --jq .login)"
GH_TOKEN="$(gh auth token)" constel fetch "$owner" --out activity.json
constel render --from-file activity.json --out sky.svg
constel render --from-file activity.json --theme paper --out sky-light.svg
```

The saved JSON lets you render again offline. Live collection uses a personal account’s owned public repositories and attributable commits on their default branches. Read the full data contract and setup steps in the [getting-started guide](docs/getting-started.md).

## Add it to your profile

Run `constel init --profile` in your profile repository. This generates `PROFILE.md`, a configuration file, and a refresh workflow. Copy this project's source into `tools/git-constellation/` inside that repository, keeping its `action.yml`, `Cargo.toml`, source, scripts, and font assets. Commit those files, then run **Refresh profile sky** in Actions. The workflow also schedules a daily refresh at **03:17 UTC**.

After the first successful run, add this block to the profile README:

```html
<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="./constellation/still.svg">
  <source media="(prefers-color-scheme: dark)" srcset="./constellation/dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="./constellation/light.svg">
  <img src="./constellation/still.svg" alt="My public GitHub repositories drawn as constellations">
</picture>
```

## Command reference

| Command | Example |
| --- | --- |
| Save live activity | `constel fetch OWNER --out activity.json` |
| Draw a sky | `constel render --from-file activity.json --out sky.svg` |
| Summarize the sky | `constel stats --from-file activity.json --json` |
| Explain a repo’s placement | `constel explain REPO --from-file activity.json --json` |
| Create a share card | `constel card --from-file activity.json --format svg --out card.svg` |
| Animate dated activity | `constel timelapse --from-file activity.json --frames 12 --scale 0.5` |
| View a live local preview | `constel preview --from-file activity.json --port 0` |
| Generate starter files | `constel init --dir first-sky` |

## Export and customize

```sh
# A still for documents or slides
constel render --from-file activity.json --static --out sky-still.svg

# A PNG for sharing
constel render --from-file activity.json --format png --out sky.png

# A smaller animated loop for apps that accept GIF
constel render --from-file activity.json --format gif --scale 0.5 --out sky.gif

# A dated reconstruction from the activity recorded in the snapshot
constel timelapse --from-file activity.json --frames 12 --scale 0.5 --out year.gif
```

Common switches include `--labels none|major|all`, `--include-forks`, and `--no-faces`. Put shared defaults such as theme and viewport dimensions in `constellation.toml`. Preview reloads when the snapshot or config changes. Run it with `--port 0` to let the operating system choose an available port.

<details>
<summary>Troubleshooting</summary>

- **I want a sky without credentials.** Use the included fixture or an existing `activity.json` with `--from-file`.
- **My streak differs from GitHub’s calendar.** Live acquisition counts linked-author commits reachable from the default branches of publicly owned repositories in the UTC window. GitHub’s calendar covers other activity too.
- **A repository or label is missing.** Check the selection using `constel explain`. Filters and the star limit affect which repositories appear. Label placement also depends on available space.
- **GitHub shows a broken image.** Verify the image file exists on the branch used by your README and that the relative path matches its exact spelling. For scheduled updates, check the first workflow run and its publish job.
- **An animated SVG appears still.** The renderer honours reduced motion. A PNG is always still. Open the animated SVG directly in a browser or export a GIF when your viewer needs one.
- **GIF export hits a size limit.** Lower `--scale` or request fewer timelapse frames.

</details>

Find the full data contract, export limits, and configuration guidance in the [getting-started guide](docs/getting-started.md).

## Project status

This source includes M-A2 typography and the existing animation loop. Chrome and resvg matched the inline-outline reference pixel for pixel in local tests. Firefox rendered the images with a small pixel-level difference. Safari and GitHub’s image proxy remain unverified. [Verification report](M-A2-VERIFICATION.md)

The project is [MIT licensed](LICENSE). Font licenses are included with [the bundled fonts](assets/fonts/). The original idea was inspired by [git-koi](https://github.com/yalongwastaken/git-koi).
