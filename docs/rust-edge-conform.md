# Source mesh station conformity

`ground_subdivision::conform` inserts the exact source tile-edge stations after
subdivision/refinement. It preserves Float32-normal classification, clipped edge
endpoints, world-aligned station order and reversed edges. Cached cuts retain the
first source orientation's alpha interpolation and side ownership. Changed
triangles use the original centroid fan; its strict area test and unreferenced
source vertices remain intact. New y coordinates are zero until final draping.

The independent oracle imports `terrain-edges.ts::conformTerrainEdges`. All 83
cases match 12,243 complete output vertices and 45,426 indices, plus every optional
alpha value and side label. Cases cover fractional/large coordinates, inset
doubles, Float32-collapsed bounds, shared/reversed edges, clipped outside edges,
empty/collinear triangles, signed zero and certified nonfinite alpha arithmetic.
All f64 bits match, with NaNs compared as NaN. The fixture records the source hash
and occupies 593,883 decoded bytes.

The input is a previous `Prepared` subdivision/refinement result. Its charged
work and peak carry forward into the same limits; conformity cannot reset them.
All current geometry/side capacities, both live index buffers, station/ring
workspace and cut lookup growth count together. Native box coordinates are
finite within ±1,000,000, spans at most 4,096 m and spacing 0.125–4,096 m. The
source ground caller uses 2 m. Existing vertex/index caps still apply.

The corpus's maximum observed requested heap is 407,680 bytes and maximum
cumulative charged work 72,671. Every case stays within the declared logical
peak and returns to zero after drop. Exact byte/work replay, one-unit refusal,
prior-work refusal and late vertex exhaustion release all unpublished staging.
Provider-owned inputs, complete job overlap, process/allocator reservation and
the work/peaks of earlier unconnected builders remain host accounting.

Conformity and the separately qualified shared edge-height profile must both be
used by the complete source ground builder. Step crossing/cuts, raster-road
refinement, all layers and final height draping still require source-order
integration. This CPU slice does not activate native adaptive ground or establish
rendered seam/performance acceptance.

```text
node scripts/rust-reference-edge-conform.mjs --check
scripts/rust.ps1 test -p sop-world --test edge_conform --locked --offline
```
