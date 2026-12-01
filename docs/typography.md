# Shaped outline typography, M-A2

The renderer uses Spectral Medium Italic for constellation names, captions and
first-light notes, and Inter 500/600 for repository labels and the HUD. The
fonts and their OFL licenses live in assets/fonts/.

rustybuzz 0.20.1 was compiled with this project's edition 2024 and declared
Rust 1.99.1 before integration. It turns a string into glyph IDs and positions,
applying kerning, ligatures and OpenType features. Its ttf-parser re-export
reads the glyph curves. Inter is shaped with tnum, so changed HUD digits retain
equal advances. Metrics and rendering use the same positioned glyphs.

Each image includes paths only for its used glyphs. A BTreeMap sorts definitions
by font and numeric glyph ID. Every letter references its glyph with an internal
use element. A run shares a viewBox conversion from font units to pixels, so
the two-decimal SVG formatter does not round a tiny scale factor incorrectly.
Kerning positions, ink bounds and the halo feed the label clearance boxes.
The linter checks that shaped ink fits its box and labels meet the 10px floor.

OnceLock initializes the run cache once. Mutex allows concurrent renderers to
access it safely. The cache is bounded; clearing it changes performance only.
Glyph ordering and output do not depend on cache insertion order.

Unknown characters produce visible boxed placeholders and warnings naming the
Unicode code points. The original string stays in each group's title and
aria-label, preserving accessibility and searchable source text. The normal
SVG, card and dated-frame labels render as paths. Their rasterization does not
need system fonts. The generic SVG rasterizer retains fontdb support for
arbitrary external SVGs and internal text-based art diagnostics.

M-A2 verification found pixel-identical use/inline output in Chrome and resvg.
Firefox renders the images, with a small strict pixel-comparison discrepancy.
Safari remains unverified because remote automation and native UI access were
unavailable. See M-A2-VERIFICATION.md in the delivered review package for the
exact results. The implementation stopped at that browser gate. M-B1 is pending.
