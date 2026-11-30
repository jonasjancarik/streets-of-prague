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
The 31,650,331-byte decoded fixture has a strict 64 MiB inflation cap.

The new caller evidence executes the actual `tiles.ts` worker argument expression
and actual `withPatches`/`patios`/hash/ring dependencies. Low polygons are ordered
road, sett, `withPatches(t).parking`, trambed. Parking is preserved from
`t.areas.parking` in both source helper branches; `t.roads.parking` is a distinct
group and is not used. Joins retain structure polygon order, then road bridges,
then area bridges. The earlier scalar fixture's explicitly labelled raw-declared
inputs remain unchanged and do not claim caller recipe equivalence.

`kerb_raster::prepare` consumes complete actual low/join polygons and returns an
owned `kerb_height::Raster`, or the source no-carriageway/no-covered-pixel result.
`prepare_recipe` accepts the distinct ordered source groups above; structure
polygon slices borrow existing geometry rather than reconstructing it. Missing
input selection must fail before calling preparation, never become empty arrays.
The source shade/KERBS predicates and any explicitly disabled layer stay host-owned.

Coverage keeps source dimension ceilings, positive device-y direction, separate
sequential even-odd fills and f64 subtraction/addition/multiplication order before
the Canvas Float32 cast. Low coverage is res4/pad0; joins are res1/pad9. Every raw
pixel is thresholded at >127. Fade initializes Float32 distance to zero or ten,
visits neighbors in source forward/reverse order, computes each visit in f64 and
rounds only its final write to f32. The source smooth fade uses exact positive
JavaScript rounding. A Uint16 horizontal [1,2,1] pass and vertical [1,2,1]/16 pass
form the drop; source cell centers sample the existing scalar's shared private
fade interpolation. The source Math.round primitive is also checked immediately
below/at/above half-integers, including the .5 addition-rounding trap.

One shared budget covers both pictures and all stages: 128 MiB of prepared/input
view bytes and 100 million work units, dimensions 2..4096, combined raster cells
16 Mi, polygons 4,096, contours 16,384 and vertices 131,072. The unchanged kernel
also enforces its derived 3*vertices+2 clipping-edge cap of 131,072 per picture.
World coordinates must be finite within one million and transformed device
Float32 coordinates within 8,192. Visible nested input capacities, device copies,
retained earlier pictures/fade, kernel scratch, distances, row/drop buffers and
fixed frame metadata are charged. Each kernel receives only the remaining shared
work/byte budget. No stage resets a cap or drops geometry to fit it. Dead stage
buffers are freed; an error publishes no partial output. Hosts still own complete
asset pools outside the explicit input views. Final scalar arrays are revalidated
against `kerb_height::Raster`'s 64 MiB retained-output contract.
Structure groups, including empty ones, are capped at 4,096 and charged for
traversal before flattening; they cannot evade a lowered work cap.

All 370 source rasters match, including 4,827,164 complete final drop/fade cells,
all five actual caller recipes and 364,856 final Float32 distance words. Maximum
charged preparation work is 9,955,167 on the recorded Centrum caller recipe. Three
scoped allocation cases peak at 3,071,824 new owned bytes; retained byte counts
match actual allocations and all temporaries release on late work failure.
These are CPU correctness/resource checks, not native performance results.

There is no native provider activation. Same-revision effective geometry selection,
complete parking/structure inputs, exact stack order, streaming leases and map-wide
resource qualification remain integration gates. Source noCanvas behavior is a
separate explicit host decision; unavailable data never silently flattens kerbs.
