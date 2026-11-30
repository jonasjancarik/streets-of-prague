# Source tree instance preparation

The first runnable checkpoint provides the full pipeline's source input helpers:
an explicit borrowed raster at 1 pixel/metre, canonical canopy runs/standing
queries, local geo.ts randomness, spatial lattice seeds and wood value noise.
It does not yet generate complete tree instances or admit native tree data.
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
100 million and owned bytes at 128 MiB. Callers can lower these limits. Canonical
canopy decoding charges validation, zero initialization and filled cells; work
exhaustion drops unpublished output. World coordinates are finite and bounded.
Public arbitrary noise cell sizes cannot overflow the qualified signed lattice.

Local `Random` is the exact source Mulberry32, including unsigned wrap and imul
order. Tree seed42 and per-location seeds must preserve source branch/draw order;
they do not use the gameplay SessionRandom. Value noise preserves the source
signed integer hash and f64 interpolation order. The trunk helpers' qualified
finite V8 hypot2/hypot3 code is now shared unchanged in source_math.rs, retaining
its existing BSD notice, so placement can consume the same arithmetic.

`rust-reference-tree-helpers.mjs` executes actual unmodified rng, valueNoise,
conifer, Geo/Grid, canopyCells and the standing arrow extracted from treeInstances.
The fixture pins 768 random draws, 384 noise/conifer probes, 147 res1 raster
queries and 3,360 canopy queries. Random/noise values match at f64 bits. Installed
maps have no canopy or measured-crown tuples, so later full-instance fixtures
must also exercise these real source branches synthetically.

Next checkpoints preserve the complete source surveyed/wood/young/gap/edge/
orchard/garden/canopy/shrub order and all grouped Float32 arrays. Recorded raster
inputs remain an explicit unqualified-producer boundary until the full land
paint recipe, actual ground and certified bridge-room callbacks are integrated.

The independent `rust-reference-tree-instances.mjs` oracle now records the actual
complete TypeScript pipeline and Three r187 in GPU-disabled Chrome. Its 43 cases
contain 11,789 instances and 23,578 ordered room/height calls, with all output
Float32 bits (including negative zero), actual land/young grids and source hashes.
Each case also exposes `land_input` with ordered roads as `[name,polygons]` pairs,
so the separate land-paint producer can reuse exactly these observations. The
9,159,000 decoded JSON bytes are capped at 64 MiB. The fixture itself does not
qualify the Rust placement or native producers before their tests pass.
