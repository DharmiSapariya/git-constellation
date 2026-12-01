<div align="center">
  <img src="docs/readme/banner.svg" width="100%" alt="git-constellation. Your GitHub activity, drawn as a night sky.">
</div>

# git-constellation

A Rust CLI that turns public GitHub activity into an illustrated sky. Repositories become stars, languages become constellations, and the Milky Way brightens around weeks with more commits.

[Quick start](#quick-start) · [Read the sky](#read-the-sky) · [Themes](#themes) · [Use your GitHub activity](#use-your-github-activity) · [Add it to your profile](#add-it-to-your-profile) · [Command reference](#command-reference)

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: light)" srcset="docs/readme/paper-still.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/midnight-still.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/readme/paper.svg">
  <img src="docs/readme/midnight.svg" width="100%" alt="Sample sky with repository stars, five constellations, a diagonal Milky Way and a moon in the upper right">
</picture>

<sub>Rendered from the included synthetic activity snapshot. The animated SVG uses the same renderer as the CLI.</sub>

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

| What you see | What it means |
| --- | --- |
| A bright star | A repository ranked by GitHub stars, attributed commits and push recency |
| Stars joined by lines | Repositories grouped by their primary language |
| A band of light | Weekly density of known public commits across the snapshot’s 365-day window |
| A moon with a face | The phase follows the current streak. Its expression follows recent active days. |
| A shooting star | A recent public pull request authored by the account and merged |
| A dotted ring or orbiting dot | A recent push or a fork count, depending on the marker |
| A ring marked *first light* | The oldest original repository in the sky |

<img src="docs/dictionary.svg" width="100%" alt="Illustrated legend showing star sizes, language colours, moon phases and repository activity markers">

The layout uses a seed derived from the username. With the same snapshot and options, repeated SVG renders produce the same bytes. Spectral Italic and Inter are drawn as shared SVG glyph paths. The animated images contain their own artwork and motion styles.

## Themes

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

<details>
<summary>See the social card</summary>

<img src="docs/readme/card.svg" width="100%" alt="Sample constellation social card with a footer showing the username, 22 stars, five constellations and a 12-day streak">

</details>

For PNG or GIF output, add `--format png` or `--format gif` to `render`, and give the output the corresponding extension. For configuration and export limits, see the [getting-started guide](docs/getting-started.md).

## Project status

This source includes M-A2 typography and the existing animation loop. Chrome and resvg matched the inline-outline reference pixel for pixel in local tests. Firefox rendered the images with a small pixel-level difference. Safari and GitHub’s image proxy remain unverified. [Verification report](M-A2-VERIFICATION.md)

The project is [MIT licensed](LICENSE). Font licenses are included with [the bundled fonts](assets/fonts/). The original idea was inspired by [git-koi](https://github.com/yalongwastaken/git-koi).
