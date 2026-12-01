> Historical motion-upgrade notes. The current M-A2 typography uses Spectral Italic and Inter with shared glyph outlines. See typography.md.

# Motion and typography update

The animated SVG and GIF now include independently breathing nebula and Milky Way layers, stronger staggered star twinkles, a more visible moon glow, and increased character travel where clearance permits it. The six-second loop remains deterministic. Reduced-motion SVGs show the resting artwork. Use --static for still output.

DM Sans replaces the previous serif and system-rounded lettering. SVG exports carry a Latin subset of the font in a data URI, and raster exports load the bundled full font. Names outside the embedded subset use the fallback font available in the viewer. The font's Open Font License is included in assets/fonts/OFL.txt.

The hard SVG size budget increases from 300 KiB to 400 KiB to accommodate the embedded lettering. This upgrade intentionally changes rendered bytes. Earlier release verification describes the preceding candidate.

Verified using the label/HUD tests and animation tests, including the six-theme/six-fixture geometry checks and decoded static and animated GIFs. All-target Clippy passed. The complete suite has not been rerun for this visual update.

Generate animated output with:
```sh
cargo run --release --locked -- render --from-file tests/fixtures/medium.json --out sky.svg
cargo run --release --locked -- render --from-file tests/fixtures/medium.json --format gif --scale 0.5 --out sky.gif
```
