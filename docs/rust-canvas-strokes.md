# Source normal-width Canvas strokes

`Draw::Stroke { lines: &[Ring], width: f32, cap: Cap::Butt | Cap::Square, paint }`
extends `canvas_lines::render_opaque`. Coordinates and width are source Float32
device values. Each command combines all open centerlines into ONE stroke path,
with Canvas's default miter join and miterLimit 10, then fills its generated
outline once with nonzero winding. Separate commands compose in order. The
existing even-odd fill and white-on-transparent mask APIs remain unchanged.
Repeated endpoints are lineTo segments; they never imply closePath.

The admitted **open** normal-width range is strictly 1 < width <= 64 pixels. Source
SkDrawProcs switches widths <= 1 to the separate hairline path, so these and widths
above 64 return Error::Unsupported. The separately qualified `ClosedStroke` range
remains strictly 1 < width <= 32; widening open strokes does not admit wider
closed outlines. Nonfinite/nonpositive widths are Invalid.
Round caps/joins, dashes, transforms and curves are not represented by the API.
No segment-box surrogate, new threshold, width clamp or omitted geometry is used.

A read-only audit of installed map metadata found passage widths in metres:

| Map | Tiles | Passage entries | Width range |
| --- | ---: | ---: | ---: |
| ujezd | 25 | 60 | 1..10 |
| centrum | 234 | 635 | 1..10 |
| praha | 14,595 | 2,644 | 1..13.5 |

These are per-map entries, including overlapping areas, not unique objects.
None were invalid or empty. Actual passages therefore use 2..27 device pixels;
source walls use 0.9 m * 2 = 1.8 pixels. Each map had one exact zero wall segment.
This audit describes current installed inputs; the API validates each admission.

Furniture preparation has different source clearance widths: walk strokes use
`(Math.max(1.5, e.width) + 0.4) * s` and passages use `(p.w + 4) * s`. At `s=2`,
the recorded actual maxima are:

| Map | Furniture walk | Furniture passage |
| --- | ---: | ---: |
| ujezd | 21.3 | 28 |
| centrum | 30.8 | 28 |
| praha | 42.2 | 35 |

The wider corpus runs the actual source width expressions and records the maximum
path/tile/source provenance for each map. Its 775 cases / 10,312,376 raw pixels
also cover 32.000004, 35, 42.2, 48 and 64 pixels, both caps/paints, clipping,
combined/separate/retraced/degenerate paths and near-flat/miter-limit joins.
Every byte matches the already recorded GPU-disabled Chrome 158.0.8127.89 fixture;
the fixture was not regenerated or edited for the port fix.

Eight 42.2-pixel nearly flat square-cap cases exposed a shared scan admission bug.
The resulting tiny outline turn selects the nonconvex route; horizontal clipping
can cull the right-hand edges and leave exactly one analytic edge. Pinned
`SkScan_AAAPath::aaa_fill_path` rejects only zero edges and uses the generic walker
unless convex **and** count>=2. The generic walker closes a one-edge span at the
right-clip sentinel. The port now preserves that branch and sorts/links a single
edge without unsigned count-2 underflow. Outline vertices, joins, caps, clipping
and quarter-pixel arithmetic are unchanged; no epsilon, geometry cut or special
golden-dependent case was added.

The port derives from pinned Skia 3279352fdf1fbbd01a6dd024a52d3f178a6d5f07:
line-only SkPathStroker, MiterJoiner, Butt/Square cappers, source reverse ordering,
and SkPoint/SkPointPriv. Source normalization computes double sqrt/division and
casts each scaled component back to f32; an f32/glam normalization differs.
The teeny threshold is actual SK_ScalarNearlyZero * fInvResScale = 1/16,384 here.
Square zero/teeny handling includes actual remaining-tangent lookahead; skipped
segments do not advance the current point. Inner joins pass through the source
pivot. Nearly straight/reversed, right-angle, miter-limit and blunt branches keep
the source arithmetic/order. Earlier open contours finish with currIsLine=false
at the following moveTo; done() finishes the final active contour as a line.

Actual Chromium Canvas admission precedes this stroker: an exactly zero-width
AND zero-height path is pruned. Canvas PathBuilder uses SkPathBuilder move
replacement and SkPathPriv::TrimmedBounds, so move-only contours do not expand
these bounds. This suppresses an isolated coincident square segment but preserves
zero segments in a nondegenerate combined path. No epsilon is introduced.
Tagged Chromium 158.0.8127.89 source links/hashes and BSD notice are retained under
`rust/third_party/chromium`; additional Skia source hashes/notices remain under
`rust/third_party/skia`. Binary distribution must carry both BSD notices.

Mixed commands receive one global fresh-output preparation budget. Preflight
checks source points, width, contour/command counts, conservative generated point
bound 6*N+8*R, three clipped-edge slots per generated point and complete retained
geometry plus scan scratch. N is input point count; R is input contour count.
Both outer/inner buffers reserve the bound without implicit growth. Source miter
length is bounded by width*5, which must fit inside the admitted coordinate cap;
generated coordinates are checked again. Work charges lookahead scans, geometry
emission and the shared raster, and can expire without publishing partial output.
All temporary buffers drop on failure; only the final red Vec remains on success.
Fill-only calls keep their original six-buffer path and counters.

`rust-reference-canvas-strokes.mjs` runs actual unmodified Geo, fillPolys and
strokeLines in GPU-disabled Chrome 158.0.8127.89, with source miter 10 and exact
butt/square style, over an opaque black canvas. It reads all raw monochrome bytes.
The complete corpus has 1,117 cases / 10,421,633 bytes (31,230,717 decoded JSON
bytes, capped at 64 MiB). Every byte matches exactly. It covers widths just above 1,
1.8, 2..27 and 32, both caps/paints, zero/teeny/lookahead and move-only contours,
reversal/near-180/straight/right-angle/miter-limit joins, clipping, repeated open
endpoints and combined-vs-separate crossing strokes. Twenty-five actual map cases
include four distinct wall tiles and passage tiles from each installed map plus
a real zero-wall path, with tile/index provenance recorded.

Defensive checks cover width/data/coordinate and generated geometry limits,
bounded pathological tangent lookahead, exact work exhaustion and release of all
owned buffers on failure. Scoped allocator checks verify peak bytes remain within
scratch limits, return retains only red pixels, and drop returns all tracked
bytes, including the clipped single-edge case and an open 64-pixel stroke. All
1,117 previous stroke cases, 598 original masks, 1,542 ordered fill images, closed
strokes, red-channel labels and complete tileGrid/work-budget references remain
exact. No
per-path clear/finish optimization was made in that checkpoint. The later
[bounded-region change](rust-canvas-dirty-bounds.md) qualifies it against actual
full tileGrid inputs. The integration owner retains source
tileGrid assembly, >100 threshold, step stamping, seed flood, native publication,
and camera/motion acceptance. This is CPU raster qualification, not FPS evidence.
