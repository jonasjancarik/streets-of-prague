# Source bridge-walk and kerb heights

`bridge_walk` compiles the complete ordered source `RawStreetEdge` walk array,
including the actual nine landing elevations and three directed handrail entries.
It preserves the anchor-way precondition, level/bridge/tunnel filters, clamped
width, segment order, strict 0.001-metre cut and source cumulative-length behavior:
tiny skipped lengths remain in the total but do not advance the running length.
The owned fit exposes its source bounds and segments, including rail direction.
These records do not admit rendered stairs, rails or native collision geometry.

The bridge wrapper calls its base height once before every side/bounds bypass.
Water means precisely numeric label 1 or boolean true. Numeric zero and other
labels retain the source fit behavior. The first nearest segment wins exact ties;
the source smooth blend is evaluated without zero/full-strength shortcuts, even
when the certified base returns NaN or Infinity.

Wrapper side arguments are `Option<road_height::Side>`: `None` is the actual
omitted/undefined argument, distinct from false and numeric zero. An installed
bridge fit normalizes omission to false before the base call. With no fit the
original callback receives omission unchanged. `kerb_height::with_kerbs` forwards
the side unchanged, calls its base first and subtracts the kerb drop for every
side value, including water/true. Missing base data is a propagated error, never
a surrogate finite height or certified source NaN.

`kerb_height::Raster` takes ownership of the complete source `KerbDrop` arrays:
box, dimensions, drop bytes and optional complete fade bytes. It checks the
source resolution/shape, lengths and retained capacities before publishing.
`drop_at` and `street_depth` preserve the source bilinear operation order and
edge clamping outside the box. No fade certifies the source's actual no-fade
result; it cannot encode missing joins. The scalar checkpoint does not produce
the Canvas coverage, twice-weighted kerb smoothing or Float32 chamfer fade.

Bridge preparation caps input edges at 65,536, vertices/segments at 131,072,
metadata text at 4 MiB, preparation bytes at 64 MiB and work at four million
operations. It charges visible input string/vector capacities, owned segments and
reusable per-way length scratch. Returned fits retain only their segment buffer.
Kerb preparation caps combined drop/fade cells at 16 Mi and owned retained bytes
at 64 MiB, including spare capacity. Raster preparation consumes existing buffers
without copying. Hosts own complete asset pools outside these explicit views.
All preparation errors leave no published partial result. Neither query path
allocates. Native query coordinates/references are finite and bounded to one
million; rasters narrower than two cells are explicitly refused rather than
emulating the source's out-of-range array arithmetic with invented cells.

The independent `rust-reference-ground-walk.mjs` executes the actual TypeScript
functions. Bridge fixtures include both installed anchor tiles with their full
walk arrays, ordering/tie/filter/rail cases and tiny/degenerate segments. Kerb
fixtures execute the actual Canvas raster producer in GPU-disabled Chrome,
including holes, diagonal coverage, fractional boxes, ramps, bridge fade and
three raw-declared map recipes. Controlled base callbacks expose omission,
false/numeric-zero/water/other sides, nonfinite results and failure order. Source
hashes are recorded in the compressed fixture; decoding is capped at 64 MiB.
Raw-declared recipe inputs do not prove effective world input selection.
The 13,460,412-byte decoded fixture qualifies 44,244 individual wrapper queries,
29 compiled source segments and 2,148,212 complete raster cells. A further 3,402
queries execute the actual nested `withKerbs(withBridgeWalk(base))` stack,
including active-fit omission normalization and absent-fit identity. Query
allocation checks cover 5,000 prepared bridge/kerb/depth evaluations without
allocating (15,000 scalar calls); resource/capacity and provider-refusal tests
exercise failure paths. The recorded Chrome version is 158.0.8127.89; regenerating
the complete oracle produced identical compressed bytes.

Native integration remains separate: same-revision full walk/structure selection,
complete kerb raster production, actual road/terrain stack order, stream ownership
and provider readiness must be supplied. An absent fit/raster is a certified
source absence, never an unloaded tile. No native provider is activated here.
