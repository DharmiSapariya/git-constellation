# M-A2 verification — implementation stopped at browser gate

Spectral Medium Italic 500 and Inter 500/600 are implemented as shared glyph outlines.
The approved gate uses glyph-definition bytes. Its original medium result was 1.86×
the WOFF2 payload. The shaped implementation's medium glyph definitions now measure
22,968 bytes, compared with the earlier per-sky WOFF2 payload of 15,422 bytes
(1.49×). That denominator is the recorded pre-shaping WOFF2 experiment, with kern,
liga, clig, ccmp, locl, mark, mkmk and tnum retained.

## Browser and raster results

Chrome 158.0.8127.37 passed local img-element tests. The small probe and medium
image match their inline-outline equivalents pixel-for-pixel at 1× and 2×.
resvg passed the same use/inline comparison exactly. A separate test used an
empty font database and produced identical raster pixels.

Firefox 146.0.1 launched and rendered all the requested images. Its strict
pixel-equivalence comparison has the following differences.

| Image | Scale | Changed pixels | Total pixels | Maximum 8-bit channel difference |
|---|---:|---:|---:|---:|
| github-probe-use | 1× | 1 | 115,200 | 1 |
| medium-static | 1× | 6 | 720,000 | 1 |
| github-probe-use | 2× | 0 | 460,800 | 0 |
| medium-static | 2× | 40 | 2,880,000 | 3 |

These small differences are consistent with rasterization rounding, but their cause
has not been proven. The implementation stopped at the requested browser gate.
No pixel tolerance was silently substituted for the exact comparison.

Safari 26.2 is **not verified**. Its driver rejected session creation because
Allow remote automation is disabled. A native UI verification attempt also
reported that Computer Use permissions are not granted. No Safari settings were
changed. GitHub's image proxy is **not verified**. review/GITHUB-README-TEST.md
and the two small github-probe SVGs are ready for that manual check.

Firefox installation initially stalled in a Node 26 extraction process. The
completed official Playwright archive was integrity-checked and extracted into
the review workspace. The browser runner completed using installed Node 22.
The delivered screenshots identify the actual tested browser versions.

## Before and after byte breakdown

All values are uncompressed UTF-8. Typography includes font/glyph declarations,
placement and accessibility markup. Artwork excludes those typography bytes.
Animation includes the CSS and inserted motion wrappers.

| Fixture | Version | Artwork | Typography | Animation | Total |
|---|---|---:|---:|---:|---:|
| tiny | Before | 41,016 | 51,534 | 550 | 93,100 |
| tiny | Shaped outlines | 41,101 | 23,602 | 550 | 65,253 |
| medium | Before | 89,777 | 55,956 | 10,698 | 156,431 |
| medium | Shaped outlines | 89,696 | 42,327 | 10,698 | 142,721 |
| large | Before | 123,155 | 61,168 | 3,805 | 188,128 |
| large | Shaped outlines | 123,243 | 60,865 | 3,805 | 187,913 |

The large fixture is 187,913 bytes including animation, below the absolute 250,000
byte budget. A relative replacement budget is unnecessary. Tiny, medium and large
have 46, 63 and 65 glyph definitions respectively. Definitions measure 16,755,
22,968 and 23,908 bytes.

A size-only comparison repeating a translation and scale per glyph, using the
same positioned glyphs, measured 70,461 / 155,338 / 212,138 bytes for tiny /
medium / large. The shared per-run coordinate conversion measures 65,253 /
142,721 / 187,913 bytes, saving 5,208 / 12,617 / 24,225 bytes. The production run
uses font-unit x/y offsets and a viewBox conversion, keeping two-decimal
coordinates precise without a tiny rounded scale. The per-letter comparator
uses eight-decimal scales and is included as measurement evidence only.

The small artwork changes come from the new real text bounds feeding label and
background avoidance. The animation overhead is unchanged.

## Contrast at 10.5 px

The existing 4.5:1 mean-background contrast check passed for all seven theme
variants on the medium fixture. Every placed label was tested at 10.5 px.
Colours, opacities and the approved font weights were preserved.

| Variant | Worst ratio |
|---|---:|
| Midnight | 5.45:1 |
| Dusk | 4.54:1 |
| Aurora | 4.63:1 |
| Sakura | 4.75:1 |
| Paper | 6.09:1 |
| Mono dark | 6.91:1 |
| Mono light | 5.88:1 |

The complete existing contrast/brightness/geometry suite also passed. Mono light
is an existing library theme variant. The CLI still exposes its existing six
named theme choices.

## Shaping, accessibility and determinism

rustybuzz 0.20.1 compiled in an isolated compatibility crate with edition 2024
and Rust 1.99.1. Integration added seven packages and removed or upgraded none
of the previously locked packages. See dependency-delta.txt.

The shaper applies kerning and OpenType substitutions; a font parser alone
does not. Kerning is tested with AV. Inter's tnum is tested with 1111/0000 and
1,111/0,000, including equal drawn glyph positions and counters with common prefixes.
The same shaping metrics supply layout advances, ink bounds and clearance.

Shared glyph definitions use a fixed font/glyph-ID order. Coordinates use the
existing fmt helper. Tests compare repeated full output bytes and sorted IDs.
The output includes only glyphs used by the current sky. Each text group retains
the original string in title and aria-label. Those strings are available to
accessibility tools and source-text searches; browser page-find support for
outlined SVG titles has not been verified.

The non-Latin test includes 日本語-🚀. Unsupported code points get hollow-box
outlines and explicit stderr warnings; original names remain in titles and
aria-labels. The font cache is bounded and thread-safe.

Label rasterization is independent of system fonts. The generic SVG converter
keeps its fontdb fallback for arbitrary input SVGs and internal raw-art diagnostics.

## Build, tests and formatting

Actual completed checks:

```text
cargo build --offline --locked
    Finished dev profile

cargo test --offline --locked --no-fail-fast -- --nocapture
    427 passed, 0 failed, 9 ignored

cargo clippy --offline --locked --all-targets -- -D warnings
    Finished dev profile, no warnings

cargo fmt --check
    exit 0, no output
```

The nine ignored cases are existing artwork generators. Full command logs are
included. The new tests cover kerning, tabular alignment, missing glyphs, repeated
bytes, sorted definitions, requested size budgets, seven-theme contrast, empty-
fontdb rasterization, exact use/inline resvg pixels, size/reference lint, and
nested dated-frame glyph reuse.

Three existing tests were updated for explicit specification changes. The
estimated-width formula assertions now test real shaped advances. The card test
checks the outlined group's accessible string. The expected lint count increases
from 10 to 11 for the added shaped-ink/size-floor check. The previous card
title-order failure is fixed by preserving the root title first.

## Screenshots and frames

review/ contains full-sky Chrome and Firefox screenshots at 1× and 2×, all seven
10.5 px contrast inputs and resvg screenshots, social-card and dated-GIF files,
and exact Timeline::frame samples at 0.5, 3 and 12 seconds, at 1× and 2×.
Frames retain aligned outlined labels and render successfully. Existing six-
second motion is unchanged in M-A2. The 24-second master loop belongs to Part B.

## Status

The local implementation and Rust verification pass. The browser gate remains
open for the Firefox exact-pixel discrepancy and Safari's missing verification.
M-B1 has not started. No automatic WOFF2 switch was made. Review the reported
Firefox tolerance and the Safari/GitHub probes before approving further work.
