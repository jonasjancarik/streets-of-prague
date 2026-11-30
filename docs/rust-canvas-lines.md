# Pinned line-only Canvas masks

`sop_world::canvas_lines` is a pure Rust, bounded data-preparation raster for the
actual `ground.ts::levelMask` path: line-only closed rings, a separate white fill
per polygon, even-odd contours, identity Canvas transform and a transparent
destination. It returns owned binary occupancy cells. It is not a general Canvas
renderer and admits no curves, strokes, other paint/blending modes or clip paths.
The separate [opaque fill API](rust-canvas-opaque.md) reuses the walkers while
preserving this white-on-transparent occupancy API and its 598 reference masks.
The integration branch now uses this kernel in `levels::Mask`; its production
world-coordinate adapter passes the complete corpus without a boundary tolerance.
See [integrated mask qualification](rust-canvas-masks.md). The standalone kernel
does not establish complete native world/camera/movement readiness.

The implementation derives from Skia revision
`3279352fdf1fbbd01a6dd024a52d3f178a6d5f07`, used by the recorded Chrome
`158.0.8127.89`. The complete upstream BSD terms are retained in
`rust/third_party/skia/LICENSE`; `sources.json` records original-file hashes
and pinned upstream links. Derived modules retain the source copyright notice.
Binary distributions must include that BSD notice/terms/disclaimer alongside
their other third-party notices. There is no shipping C++ compiler/library or
new package dependency. The integration owner's ignored C++ study is only an
investigation checkpoint over the original ten masks, not the expanded oracle.

The public API is `rasterize(width, height, &[Polygon], Limits) -> Result<Mask,
Error>`. `Point = [f32; 2]`, `Ring = Vec<Point>` and `Polygon = Vec<Ring>` are
already in Canvas device coordinates. `Mask` owns `cells`, `width`, `height` and
the charged `work`. The separate world adapter must compute `(x - x0) * 2` and
`(y1 - y) * 2` as f64, then convert each result once to f32. The source function
passes those same device values to moveTo/lineTo with no Canvas transform.
All recorded local/device points are checked for bit-exact conversion, alongside
pixel equality. Source readback tests red >127; white-on-transparent premultiplied
pixels unpremultiply to white whenever a nonzero channel survives. The port
therefore preserves the exact branch-specific zero/nonzero result, rather than
using a fitted coverage/area threshold.

The port includes source 26.6/16.16 conversion and quarter-pixel Y snapping,
quick division, source vertical-edge merge/cancellation, line clipping that
adds boundary segments, Convexicator classification, exact pinned Introsort tie
order, convex and generic walkers, small Mask/large RLE accumulation and the
small fat-rectangle fast path. The 1,024 nonzero quick_inverse table values were
checked against the integer quotient used by this line-only implementation.
Edges use a bounded owned index arena; sentinels preserve source null-link tests.
There is no unsafe code in the production raster and no per-trapezoid allocation.

The source blitter dispatch matters even for binary occupancy. Unwrapped
Opaque_Blitter::blitAntiH2 uses scale a+(a>>7), so white alpha1 truncates to0.
Ordinary blitV/AntiH uses a+1 and alpha1 survives. SkScanClipper wraps the real
blitter only when horizontally clipped; SkRectClipBlitter inherits the base
blitAntiH2 implementation, which dispatches ordinary AntiH. Vertical-only
clipping retains the fast H2 behavior. This exact upstream distinction resolved
the last expanded-corpus differences; no epsilon or widened edge was introduced.

Limits default to dimensions 4,096, 16 Mi cells, 4,096 polygons, 16,384 contours,
131,072 input vertices, 131,072 worst-case clipped-edge slots, 128 MiB total owned
buffer bytes and 100 million work units. Clipping can produce three segments
per input line, so the conservative global edge check is 3*vertices+2; the arena
reserves only 3*the-largest-polygon+2. Fixed-point safety also imposes hard maximum
dimension 4,096 and absolute incoming device coordinate 8,192. Configurable limits
can tighten these ranges. Nonfinite values are Invalid; exhausted limits return
Limit and allocation failures return Allocation. There is no clamping fallback.

Preflight checks sizes and all points before output/scratch allocation. Six exact
capacity buffers cover the output, additive alpha, edge arena, sort indices and
two row scratches; total buffer capacity is checked against scratch_bytes.
Initialization, edge/scan/linked-list loops, comparisons and pixel writes consume
checked work units. Work can also expire after preparation; all output remains
private and is discarded on error. There is no resumable partial mask. Limits
cover caller-owned input counts but do not charge storage the caller already owns.

The integration owner's `canvas-masks.json.gz` runs the unmodified actual
levelMask body in GPU-disabled Chrome, with original masks, 24 additional real
structures and 564 synthetic cases. All 598 masks / 7,866,982 cells match exactly.
Coverage includes thin fractional edges, small-Mask/large-RLE thresholds, convex
and concave paths, stars/bowties, holes, nested even-odd paths, overlap versus
sequential fills, clipping, retracing/collinear/disjoint/degenerate contours.
The largest charged work in this corpus is 2,036,946 units. Inflation is capped
at 32 MiB. Defensive tests verify every admission cap, exact work exhaustion,
1,000 deterministic self-intersecting inputs and extreme admitted coordinates.
A scoped allocator check finds exactly six allocations per raster call for
convex, self-intersecting, clipped and actual map cases; no extra allocations
occur per edge/trapezoid. A work-zero rejection allocates nothing. These are CPU
correctness/resource checks, not native camera/motion, GPU or performance gates.
