# Ordered opaque Canvas fills

`canvas_lines::render_opaque(width, height, &[Draw], Limits)` is a separate
checkpoint for `tileWorker.ts::tileGrid`'s opaque black/white fill operations.
`Draw::Fill { polygons, paint: Paint::Black | Paint::White }` borrows prepared
Float32 device coordinates. Every polygon is a separate even-odd source fill;
ordered draws retain the previous pixels. The fresh destination is opaque black.
The returned `Image { red, width, height, work }` owns raw 0..255 red bytes.
The integration owner applies the source >100 threshold, step stamping, seed
flood, enclosed-cell 254 marking and native publication. None are installed here.

The original `rasterize` white-on-transparent binary API and all 598 actual
Chrome masks remain unchanged. Both APIs share one bounded edge-builder,
classifier, scan and prepared-buffer implementation; there is no duplicate
coverage approximation or per-draw resource reset. Draw count is additionally
capped by `Limits.polygons`, and all actual polygons/contours/vertices/clipped
edge bounds/work share the existing global limits. Work charges draw traversal.
Errors discard unpublished output, including exhaustion after earlier fills.

The monochrome compositor retains actual source primitive dispatch:

- Color32, ordinary AntiH/blitV and A8 mask draws use premultiplied source `a`
  for white or 0 for black, plus `dst * (256-a) >> 8`.
- Unwrapped white Opaque_Blitter H2 uses
  `(255*s + dst*(256-s)) >> 8`, `s=a+(a>>7)`.
- The dedicated Black_Blitter H2 uses `dst*(256-a)>>8`, not white H2's scale.
- The horizontal clipping wrapper dispatches ordinary AntiH. Vertical-only
  clipping retains the fast real blitter; small Mask and RLE snapping retain
  their original branches.

These follow the pinned Skia Color32, Black/Opaque blitters, A8 mask helpers and
Sk4px/SkVx arithmetic. All upstream links/hashes and complete BSD license remain
in `rust/third_party/skia`; notices include the additional 2015 Google copyright.
No general colors, alpha paint, alternate composition, GPU or C++ dependency is
introduced. Binary distributions must carry the retained BSD notice.

`rust-reference-canvas-opaque.mjs` executes the actual unmodified Geo, ringPath
and fillPolys bodies in GPU-disabled Chrome 158.0.8127.89, paints source black
background then ordered black/white fills, and reads raw bytes. It verifies every
pixel remains opaque and monochrome. Device points use exact `Geo.px` order:
`(x+ox)*2`, `(H-(y+oy))*2`, then Float32. The Y expression differs from levelMask's
`(y1-y)*2`; neither path is algebraically rewritten. Tests verify conversion bits.

The complete fixture contains 1,542 images / 16,281,182 raw bytes: both paints
over all 598 existing geometries, 320 successive-fill prefixes and 26 targeted
coverage cases. Values 99, 100 and 101 are explicitly present, alongside tiny
coverage and snapping boundaries. Every byte matches exactly. Inflation is
capped at 64 MiB (50,410,522 recorded decoded bytes). Prefix observations prevent
a later repaint from concealing an earlier compositing error. Global draw/edge
limits, exact work exhaustion and an empty black destination are checked.

The [normal-width stroke API](rust-canvas-strokes.md) now preserves actual
line-only SkPathStroker/MiterJoiner, source normalization, teeny/zero segment
handling and tangent lookahead, open contours, default miter join/miterLimit10,
butt walls and square passages. Generated stroke outlines use nonzero winding,
unlike these even-odd fills. A repeated endpoint is not an implicit closePath.
Hairlines and other stroke styles remain unavailable; the separate stroke
contract records its strict domain and actual Chrome byte fixtures. Segment
boxes or widened fill masks are not substitutes. This checkpoint qualifies CPU
fill/stroke bytes only; complete tileGrid, native motion/camera and device
performance gates remain integration work.
