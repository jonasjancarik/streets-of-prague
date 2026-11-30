# Source kerb raster preparation

The raw channel prerequisite is qualified independently of the producer. Actual
`covered()` paints white polygons over transparent Canvas and thresholds alpha
strictly above 127. Its opaque-white-over-black red channel matches every raw
alpha byte in 740 complete Chrome images (7,144,376 cells), including 1,102 cells
near the 127/128 boundary. The existing Rust line/opaque kernel matches all those
alpha bytes exactly. The alpha-positive level-mask API is not used.

`rust-reference-kerb-raster.mjs` executes the actual `covered`, `fadeFrom` and
`kerbDrop` functions in a blank GPU-disabled Chrome 158.0.8127.89. Its 370 cases
include the prior scalar inputs, three full installed-map caller recipes,
conflicting area/road parking inputs, both `withPatches` return branches,
threshold-adjacent thin/overlapping fills, holes, retracing/self-intersecting
contours, clipped geometry and small/large raster paths. It retains complete
low/join alpha bytes, final drop/fade bytes and final Float32 distance bits.
The 31,649,819-byte decoded fixture has a strict 64 MiB inflation cap.

The new caller evidence executes the actual `tiles.ts` worker argument expression
and actual `withPatches`/`patios`/hash/ring dependencies. Low polygons are ordered
road, sett, `withPatches(t).parking`, trambed. Parking is preserved from
`t.areas.parking` in both source helper branches; `t.roads.parking` is a distinct
group and is not used. Joins retain structure polygon order, then road bridges,
then area bridges. The earlier scalar fixture's explicitly labelled raw-declared
inputs remain unchanged and do not claim caller recipe equivalence.

At this checkpoint there is no native kerb raster producer or provider activation.
The source's Float32 chamfer, twice-weighted smoothing, bounded stage ownership,
same-revision effective data selection and streaming readiness remain gates.
