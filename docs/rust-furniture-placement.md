# Source furniture preparation

`prepare_enabled` ports complete inferred furniture, mapped items, tree grates,
worker bench/bin replacement order and all twenty matrix buckets. It consumes
complete recorded/qualified res2 zones and pure fallible height queries. This
does not admit native scenery or certify a native zone/height producer.

Kinds retain source indices 0..19, including wall post boxes, stolpersteine and
tree grates. `Kind::size` is the actual unpadded source half footprint;
`flat`/`knockable` retain source collision classifications. Final spot indices,
not per-kind matrix offsets, are the tile-local owner indices for solid stamping.
No dynamic actor identity or substitute model is allocated here.

Matrices preserve actual Three.makeRotationY arithmetic, source z-0.04 position
and ground-plane slope shear. The existing Three r187 source hashes/MIT notice
under `rust/third_party/three` cover these operations. Source CPU z/slope NaN and
Infinity remain in the returned arrays and index counts. The separate
`Output::validate_native_data` rejects those values without deleting objects;
success is a data-only check, not a renderer/world-ready flag. Missing source
inputs will be Err(Unready), never NaN or an automatic disabled layer.

`Source` requires the actual zone inputs: areas, explicitly ordered roads,
furnitureBuildings, structures, walls/fences/passages, all raw walk edges,
Float32 reserved lamp pairs and retained source tree matrices. `Input` separately
requires the actual collision-building rings, mapped Float32 rows, surveyed tree
tuples and worker box. Missing raster cells fail explicitly. Outside the complete
local raster is the source Grid's 255. No missing neighboring world tile is
reinterpreted as clear. The actual source inferred Context.clear is always true;
there is no invented independent collision callback masking missing zone inputs.

Inference retains the source map-fixed 14m lattice, 12m inset, local Mulberry32
seed/salt and short-circuit draws. Nearest path selection ranks edge distance,
then projected x/y and half width, preserving its exact tie clauses. Bridges,
tunnels and other walk classes remain excluded from path selection, while their
geometry still belongs in the recorded zone paint. Each padded footprint sample
calls height before its zone/finite checks, including the point that rejects it.

Mapped post boxes traverse every actual collision-building ring/segment in source
order, retain the first equal-distance wall, turn outward and stand 13cm off it.
Other mapped items retain the source inside-building/on-road exclusions. Accepted
mapped benches/bins remove only same-kind inferred items at strict distance <12m;
survivors stay first, followed by all mapped rows and then surveyed tree grates.
Duplicates remain distinct spot/owner indices. Source matrices are emitted in
kind order without changing final spot order.

Grates retain half-open tree ownership, the exact green/square area lists and
first road probe at radii 1.5/3/4.5/6m, east anticlockwise in eight directions.
Their five height queries preserve source order. Equal-magnitude slopes choose
the negative-side estimate; a certified nonfinite chosen rise becomes zero by
the actual source guard. A nonfinite center height is retained in the spot and
matrix, so native-data validation rejects the whole output rather than dropping
that grate. Inferred nonfinite centers are skipped by the actual source guard.

Limits cap cells at 16 Mi, vertices at 131,072, contours at 16,384, polygons at
4,096, walk segments at 65,536, reserved/mapped rows at 65,536 each, spots at
65,536, work at 100 million operations and prepared bytes at 128 MiB. Input views,
visible nested vector/string capacities, conservative
input map nodes (including an empty retained root), query caches and every fresh
buffer are charged. Fresh output is unpublished; any provider/resource failure
drops all temporary geometry and arrays. Success retains only final spots and
twenty matrix vectors, with no borrowed world/geometry references. The host owns
complete asset pools and world-provider memory outside these explicit views.

The independent `rust-reference-furniture.mjs` oracle executes the actual source
furniture functions, actual worker replacement statements, actual ownership loops
and actual asset decoders. GPU-disabled Chrome paints the complete zone grid,
including genuine Canvas arcs, then records spot order, matrix bits and ordered
height calls. Its 34 cases contain 480 spots, 6,238 height calls and 3,758,828 zone
cells. Separate component cases cover all twenty matrix buckets and the strict
12-metre bench/bin replacement branch at adjacent representable mapped positions.
The 14,459,904 decoded JSON bytes are capped at 64 MiB. Full Rust output matches
all 480 spots, all matrix bits and all 6,238 callback positions/order exactly.
Fourteen direct source path cases pin ties, filtering, zero segments and
unreachable queries; six direct grate cases pin linear/kerb/ridge slopes and
nonfinite source guards. Main-case observations remain unchanged from the first
matrix checkpoint. Resource checks include exact work replay, retained metadata
capacity, missing cells, provider stop order and complete failure cleanup. Three
representative scoped allocator cases peak at 7,928 new owned bytes. Maximum
charged worker preparation is 732,186 operations across the recorded cases.
These are CPU correctness/resource checks, not a native performance result.

The complete `prepare_zones` producer now reproduces all 3,758,828 recorded zone
cells. It retains the actual ordered land-use/road fills, combined building
clearance, walls/fences, individual passage/walk strokes, Float32 tree transforms
and surveyed lamp circles. It uses the qualified source conic/analytic coverage,
including 35-pixel passage and 42.2-pixel walk clearances. Existing fixture pixels,
spots and callback observations are unchanged.

`prepare_complete_enabled` joins zone production and placement under the same
128 MiB / 100 million work cap. Visible collision/mapped/survey input overlap is
charged while the zones are built; the live zone bytes and metadata stay charged
during placement. The final output retains only spots and matrices. All enabled
source fixture cases run through this complete path with unchanged 480 spots,
matrix bits and 6,238 ordered height queries. Maximum standalone zone work is
10,902,975 units. Three representative complete-path allocator checks peak at
3,172,978 new owned bytes; exact-work replay, late work refusal and provider
failure release all temporary buffers. Strict Clippy and shared Wasm pass.

Original roads order, reserved lamps, structures and distinct furnitureBuildings/
collision-building inputs remain explicit source contracts; unavailable evidence
never silently cuts density. Source-disabled/ground-absent worker behavior is a
separate explicit case.
Live admission additionally requires same-revision effective input selection,
original road ordering (the shared road_order decoder supplies order, not a
geometry-revision proof), actual lamp/mapped asset availability, source ground,
stream lifetime, model/material readiness and subsequent
loose-object behavior. Sign/direction placement and solid/post stamping remain
owned by their integration helpers; they are not invented by this module.
