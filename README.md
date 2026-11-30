<div align="center">

<img src="docs/hero.svg" alt="A night sky where repositories are stars, languages are constellations, and a year of commits glows as the Milky Way. A small moon sleeps in the corner." width="100%">

<br><br>

# git-constellation

*Your GitHub history isn't a list of repositories. It's a universe you've been building, one commit at a time.*<br>


<sub>A Rust CLI that draws your GitHub profile as a night sky. Version 0.1.0 release candidate.</sub>

</div>

<br>

<img src="docs/divider.svg" alt="" width="100%">

<br>

I wanted my first Rust project to be cute. Not a todo app, not a tool that renames files. Something you'd actually want to put at the top of your profile.

Then I found [git-koi](https://github.com/yalongwastaken/git-koi), a little pixel koi that swims around a GitHub README, and I couldn't stop thinking about it. Same energy, I decided, different animal.

My first try was a garden, with every repo as a plant. It looked like clip art, so I deleted it.

Then I looked up. A night sky is already a data visualization. Stars have brightness and colour, constellations group things together, and the Milky Way is literally a band of density. A GitHub profile is the same thing: a pile of repos, some bright, some dusty, a few you forgot about. So that's the project.

**What it does**

- Each public repo becomes a **star**. Louder repos shine bigger, and the colour comes from the main language.
- Repos in the same language get joined into a **constellation**, with a name like *The Little Crab* or *The Gentle Serpent*.
- Your last year of commits becomes the **Milky Way**, brighter in the weeks you were busy.
- A **moon with a face** keeps track of your streak. It falls asleep when you do.
- Everything is seeded from your username, so your sky is yours, and rendering the same data twice gives you the exact same file.

<br>

<div align="center">
<img src="docs/h-read.svg" alt="How to read a sky: what every glow, colour and line means" width="100%">
</div>

<br>

<div align="center">
<img src="docs/dictionary.svg" alt="A legend showing five star sizes from quiet to flagship, ten language colours, five moon phases tied to streak length, and icons for shooting stars, pulsing rings, sleeping repos and forks" width="100%">
</div>

<br>

A star's size comes from one small formula:

```
score = ln(1 + stars) + 0.6 × ln(1 + commits_last_year) + recency_bonus
```

Stars matter most, commits count for a bit less, and a repo you pushed to this week gets a little boost. I take the logarithm so one repo with 3,000 stars doesn't flatten everything else into dust.

There's also a rule I added after looking at my own test data: **only about 8% of stars can be the biggest size, and about 20% the next one down.** Without that cap, half the sky came out as flagship stars with big flares, and a sky where everything is special is a boring sky.

<details>
<summary>The same legend as plain text, if you can't see the picture</summary>

<br>

| In the sky | What it means |
|---|---|
| Star size, tier 1 to 5 | How loud the repo is (formula above) |
| Star colour | Main language: Rust peach, Python blue, JS/TS yellow, Go mint, Java coral, C/C++ lavender, HTML/CSS pink, Shell lime, Jupyter cyan, everything else white |
| Constellation | A group of repos sharing a language, joined by thin lines |
| Milky Way | Your last 365 days of contributions, 53 weekly slices |
| Moon phase | Current streak: new at 0 days, crescent at 1 to 3, half at 4 to 9, gibbous at 10 to 29, full at 30+ |
| Moon's face | Active days in the last week: sleepy, content, happy, delighted |
| Shooting star | A pull request merged in the last 30 days (up to six) |
| Pulsing ring | A repo pushed to in the last day or two |
| Dim, dashed star | A repo with no pushes in 180+ days, or an archived one |
| Tiny orbiting dot | A fork (up to three per bright star) |
| Ringed star | Your oldest original repo, "first light" |

</details>

<br>

<div align="center">
<img src="docs/h-hood.svg" alt="Under the hood: from an API response to a constellation" width="100%">
</div>

<br>

<div align="center">
<img src="docs/pipeline.svg" alt="Five stages in a row: fetch, rules, layout, art, export" width="100%">
</div>

<br>

The pipeline is deliberately boring. **Rules** decide *what* exists, **layout** decides *where* it goes, and **art** decides *how it looks*. None of them know what the others are doing. That separation is what let me test the layout engine properly before writing a single line of drawing code.

Constellations are the fun part. A real one looks like a stick figure, not a scatter plot, so the layout is built to produce that:

<details>
<summary>How a constellation gets its shape</summary>

<br>

1. **Anchors.** Each constellation gets a home, placed using a Halton sequence (a low-discrepancy sequence, which spreads points out more evenly than plain random). Anything that crowds a neighbour is rejected. The brightest group is steered toward the middle-left, where your eye lands first.
2. **A growing walk.** Stars are placed one at a time. Each new star turns by a random angle from its parent, then I generate 40 candidates and keep the one that stays *furthest* from every existing star. That one rule is what stops clumping.
3. **Relaxation.** 30 rounds of gentle spring repulsion even out whatever is left.
4. **Lines.** A minimum spanning tree (Prim's algorithm) joins each group. Then a few extra edges are added, but only if they cross nothing and don't make a sliver-thin angle. Lines never cross. That is a hard rule, and a test checks it.
5. **Labels.** For each label I score eight candidate spots against stars, lines, other labels and the edges, and take the cleanest. If nothing fits, the label is dropped. A missing label is better than a label on top of a star.

All the randomness comes from a ChaCha8 generator seeded with a hand-written hash of your username. I wrote the hash myself because Rust's built-in one is allowed to change between versions, which would quietly change everyone's sky.

</details>

<details>
<summary>The "sky linter", a test suite for taste</summary>

<br>

Generated art drifts toward ugly without anybody noticing, so the project grades its own pictures. A linter runs on six fake accounts (from completely empty to 150 repos) and **fails the build** if it finds:

- stars closer together than their glows allow
- a label overlapping a star, a line, another label, or the margin
- crossing constellation lines
- a constellation name that sits closer to its neighbour than to its own stars
- a lopsided composition, or any NaN hiding in the coordinates

It also prints softer warnings, with numbers: how much of the canvas is covered, the biggest empty gap, and (once there's art) how bright the rendered picture is.

</details>

<br>

<a id="where-things-stand"></a>

<div align="center">
<img src="docs/h-status.svg" alt="Where things stand: an honest progress report" width="100%">
</div>

<br>

The eight-command CLI accepts saved snapshots and can acquire public activity for a personal GitHub account. These stills use the synthetic medium fixture. Install the candidate and generate your first sky with the [getting-started guide](docs/getting-started.md).

<div align="center">

<img src="docs/preview/sky-medium.png" alt="A generated night sky: five constellations of glowing stars joined by thin lines, repo names beside the brightest stars, and a soft Milky Way band behind them" width="92%">

<sub>The midnight theme. Brighter and bigger means a louder repo, dim and dashed means a sleeping one, and the dotted ring marks a repo pushed to recently.</sub>

<br><br>

<img src="docs/preview/sky-paper.png" alt="The same sky in the paper theme: inked stars and thin ink lines on cream paper with soft watercolour washes" width="92%">

<sub>The same account in the paper theme, the light-mode sky.</sub>

</div>

<br>

<div align="center">
<img src="docs/h-use.svg" alt="Using the local constellation CLI" width="100%">
</div>

<br>

From the crate root, render the included activity snapshot:

```sh
cargo run --locked -- render --from-file tests/fixtures/medium.json --out sky.svg
cargo run --locked -- render --from-file tests/fixtures/medium.json --static --out still.svg
cargo run --locked -- render --from-file tests/fixtures/medium.json --format gif --out sky.gif
cargo run --locked -- render --from-file tests/fixtures/medium.json --format gif --static --out still.gif
```

For a README, include both SVGs so the page can switch immediately when the reader changes their motion preference:

```html
<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="still.svg">
  <img src="sky.svg" alt="My constellation">
</picture>
```

The animated SVG also checks the reduced-motion preference internally. Some image viewers only apply the preference when they load an embedded SVG. PNG captures the original still composition. Choose static GIF for readers who need a single frame. An animated GIF contains 50 full frames with one shared palette. On a crowded sky, a sprite, shooting star or orbit stays still when its movement would touch a neighbor. Use `--scale 0.5` for a smaller raster export.

Build once with `cargo build --locked`. From the crate root:

```sh
bin=./target/debug/constel
input=tests/fixtures/medium.json
"$bin" stats --from-file "$input"
"$bin" explain mira-codes/tidepool --from-file "$input" --json
"$bin" card --from-file "$input" --out card.png
"$bin" timelapse --from-file "$input" --frames 12 --scale 0.5 --out year.gif
"$bin" init --dir starter
"$bin" preview --from-file "$input" --port 0
```

The summary reconciles input repositories with drawn, filtered and overflow counts. Explain accepts a bare name or a qualified name within the supplied snapshot. Both reports support `--json`. Cards default to 1200 × 630 PNG, and `--format svg` writes a static vector version.

Timelapse reconstructs up to 365 days ending on the snapshot date or an earlier `--date`. Each dated frame uses known contributions and repositories created by that day. Earlier commit counts come from per-repo daily history when available; missing history contributes zero known commits. Popularity, language and archival state are held at snapshot values. Undated recent PR and closed-issue totals appear only at the snapshot endpoint. The default is 24 frames at 200 ms each. Short windows use one frame per available day. Use `--static` to export only the end date.

Preview prints its loopback URL when ready. Edit the JSON or config and the browser refreshes automatically. During a malformed edit the last good image stays visible with an error message. Stop the server with Ctrl-C. Init creates a sample snapshot, config and manual Actions workflow. In a standalone project place the complete crate in `tools/git-constellation/` for that workflow. A second init preserves identical files and reports conflicts.

Run `constel init --profile` in your profile repository to generate the scheduled workflow and the matching dark, light and reduced-motion embed. Follow the generated `PROFILE.md`.

The output is one self-contained SVG: CSS animation only, no scripts, no external fonts, no external images. That's the only way it survives being shown inside a normal image tag on GitHub.

<br>

<div align="center">
<img src="docs/h-skies.svg" alt="Six skies: themes, from midnight to watercolour paper" width="100%">
</div>

<br>

<div align="center">
<img src="docs/themes.svg" alt="Six small sky cards labelled midnight, dusk, aurora, sakura, paper and mono, each with a tiny constellation in that theme's colours" width="100%">
</div>

<br>

`midnight` is the default. `paper` is the one I'm most curious about: it's the light-mode sky, drawn like ink and watercolour on cream paper instead of glowing on dark. `mono` is for people who don't want any colour at all, no judgement.

<br>

<div align="center">
<img src="docs/h-open.svg" alt="Still figuring out: open problems, unfiltered" width="100%">
</div>

<br>

Things I haven't solved yet, in no particular order:

- **Is the brightness fair?** A repo with 400 commits and no stars versus a repo with 15 stars and three commits. The formula says they're about equal. I'm not sure my gut agrees.
- **Busy skies.** With 150 repos, labels get dropped to avoid overlaps. I can prove nothing overlaps. I can't yet prove it still *feels* good.
- **GIF size.** The timelapse of your year could easily be five megabytes. GitHub will happily show that, but nobody will want to load it.
- **Paper theme.** It renders now, and I like how it looks, like ink and watercolour on cream paper. It hasn't met a real profile yet, so I'm holding off on celebrating.
- **Cute without being childish.** The moon has a face. The stars might get faces. I'm still deciding where the line is.

If you've got opinions about any of these, or a really good constellation name, open an issue. I'd love to hear it.

<br>

<div align="center">
<img src="docs/footer.svg" alt="A smiling moon asleep in the corner of a starry sky, with the words goodnight, commits" width="100%">

<br>

<sub>Public data only. MIT licensed.</sub>
<sub>A tiny universe under construction, built with 🤍 by Dharmi.</sub>

</div>
