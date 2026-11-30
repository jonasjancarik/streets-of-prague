# Source tree instance preparation

`tree_instances::prepare` ports the complete source placement and instance-array
pipeline behind explicit raster and pure world-query inputs. It returns owned
Float32 matrices, linear colours, packed yearly values and eight crown-outline
directions. It does not admit live native land/height/deck providers or rendering.
The existing movement raster Geo remains fixed at 2 pixels/metre; the tree view
uses the same metadata fields with its own exact res1 source operation order.

`Raster::new` requires every land cell and either all young-mask cells or the
explicit `Young::Absent` source-data case. Missing cells are Invalid. Outside
the raster is source Grid.at's 255, not an invented empty neighboring tile.
The north/south lookup order is `floor(H-(y+oy))`. A slightly over-250 metre tile
can have 251 columns; dimensions are never forced to a nominal tile size.

`DecodedCanopy` retains the actual south-to-north two-metre cells. Canonical
band0..4/base36 runs are validated before allocation. Source underfill leaves
zeros; overfill is clipped; zero-length runs remain valid. Invalid or truncated
encodings fail explicitly, including invalid unused tail runs. Standing clamps
to the nearest canopy cell, mapping 0 to no leaves, 1 to unknown height, and
2..4 to low/middle/tall. No canopy and no leaves are separate pipeline states.

Limits cap raster/canopy cells at 16 Mi, tree capacity at 65,536, charged work at
100 million and resident input plus preparation bytes at 128 MiB. Callers can lower these limits. Canonical
canopy decoding charges validation, zero initialization and filled cells; work
exhaustion drops unpublished output. World coordinates are finite and bounded.
Public arbitrary noise cell sizes cannot overflow the qualified signed lattice.

Local `Random` is the exact source Mulberry32, including unsigned wrap and imul
order. Tree seed42 and per-location seeds must preserve source branch/draw order;
they do not use the gameplay SessionRandom. Value noise preserves the source
signed integer hash and f64 interpolation order. The trunk helpers' qualified
finite V8 hypot2/hypot3 code is shared unchanged in source_math.rs, retaining
its existing BSD notice, and proximity tests consume that same arithmetic.

`rust-reference-tree-helpers.mjs` executes actual unmodified rng, valueNoise,
conifer, Geo/Grid, canopyCells and the standing arrow extracted from treeInstances.
The fixture pins 768 random draws, 384 noise/conifer probes, 147 res1 raster
queries and 3,360 canopy queries. Random/noise values match at f64 bits. Installed
maps have no canopy or measured-crown tuples, so the full-instance fixtures
also exercise these actual source branches synthetically.

Placement preserves the complete source order: surveyed trees; woods, young
woods and gaps; edge shrubs; orchard rows; removal of neighboring crowns; garden
trees/shrubs; uncovered canopy; surveyed shrub groups; explicit shrubs. Eight-metre
wood margins use the source nearest-interior land/young/canopy lookup and remain
in spacing decisions until the source removal point. Numeric spatial keys and
within-cell insertion/query order are preserved. The source shrub-density
selection and size growth remain intact; no additional tree cuts are introduced.

Stable grouping preserves ordinary broadleaf/fruit/wood records first, then big
broadleaf, shrubs and conifers. The group's original radius determines its class
before room fitting. An entry shrunk to zero still retains its group, index and
RNG draws. `Instances::trunks()` borrows the same actual Float32 matrices/counts
for the already-qualified stampTrunks helper, without regenerating a simple grid.

Composition retains Three r187's sRGB-to-linear palettes, HSL offsets, photo tint,
Euler/quaternion/Matrix4 operation order and Float32 output signs. It does not
replace quaternion composition with full-angle sin/cos. Source yearly assignment
rounds to Float32 before += packs the integral trunk span; this second rounding
is preserved. The derived operations retain Three's MIT notice and exact source
hashes under `rust/third_party/three`.

`Environment` must provide pure fallible room and height callbacks. Room runs
before height once per grouped instance, including zero-scale entries. Finite
positive `Room::Clearance` is an actual overhead clearance; `Room::NoDeck` is a
certified source no-deck case, mapping to Infinity. Missing/invalid data is an
error, never ground zero or unproven infinite room. Actual bridge room is the
minimum positive bridge-groundAt minus terrain-groundAt across source decks.
Native providers must preserve that definition and the source query positions.

Preparation preflights metadata counts/finite values and resident input bytes,
then charges candidate/query/index/array work before mutation. Lattice rectangles
are bounded before iteration. Checked vector growth and a conservative 512-byte
map-node allowance per distinct spatial key include sparse first nodes. All
temporary allocation remains owned by unpublished preparation and drops on any
resource/provider failure. Success retains only the four output vectors. A fresh
attempt requires fresh preparation and pure providers; no actor/world state is
mutated or rolled back. Output retains no borrowed tile/canopy/world references.

The independent `rust-reference-tree-instances.mjs` oracle now records the actual
complete TypeScript pipeline and Three r187 in GPU-disabled Chrome. Its 43 shared cases
contain 11,789 instances and 23,578 ordered room/height calls, with all output
Float32 bits (including negative zero), actual land/young grids and source hashes.
Each case also exposes `land_input` with ordered roads as `[name,polygons]` pairs,
so the separate land-paint producer can reuse exactly these observations. The
main case observations remain unchanged. Three separate `boundaries` cases use
adjacent representable room values immediately below/at/above the source 0.35 fit
branch. In total, all four arrays for 11,978 instances and all 23,956 callback
positions/order match exactly, at Float32 and callback f64 bits. The 9,244,086
decoded JSON bytes are capped at 64 MiB.

The combined test prepares the shared 43 land/young rasters with the actual Rust
`tree_land` recipe, checks their bytes, then prepares canopy and complete instances.
Land/canopy work is subtracted from the same 100-million operation allowance.
Maximum placement work is 355,598; maximum combined land/canopy/placement work
is 2,289,800 across these inputs.
Representative scoped allocator checks measured a maximum new owned peak of
1,264,368 bytes and verify that provider/resource failures release all owned
buffers. Other checks cover missing/invalid input, exact work replay, tiny tiles,
provider stop order and zero-scale fit boundaries. These are preparation checks,
not device performance evidence.

Live gates remain: effective worker building/area inputs; original roads
`Object.keys` order (the current TileMetadata BTreeMap cannot produce it); actual
ground/deck queries; stream lifetime/admission; renderer crowns/materials and
destruction ownership. Explicit ordered fixture roads qualify this recipe only.
Do not publish reduced-density substitutes or infer native camera/motion readiness
from a successful CPU instance build.
