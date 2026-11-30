# Recorded sign wall mounting

`sign_placement::geometry::mount` ports the actual `src/signs.ts` `mountOnWalls`
redraw and private `wallAlong` triangle query. It accepts only `RecordedPacket`.
There is no native wall-mount API: complete effective IPR/facade arrays, their
ownership/revisions and same-frame native admission remain a separate producer
checkpoint. Native `Packet`, rendering, post/grid data and application wiring are
unchanged.

The source caller in `src/tiles.ts` passes precisely `[iprArrays, roofArrays]`,
filtering `null` entries in that order. It does not pass landmarks or collision
proxies. `Slots` preserves this distinction: two `None` entries mean actual source
absence; `Some` with empty attributes is a present object. The latter initializes
source `mounted` zeros even without a hit. `RecordedWallsInput::Unready` and
`Failed` refuse the preparation rather than certify empty geometry.

A `RecordedWallsOwner` retains one immutable packet and actual recorded Float32
position/normal buffers in scene axes `(x,height,-y)`. Replacing its arrays creates
a new identity-backed revision; snapshots retain old revisions. Inputs require
matching position/normal lengths and complete vertices. One or two trailing
vertices are retained; the source tests only complete triangles. Nonfinite scalar
values are retained for CPU/source parity, rather than mislabeled as missing.

A `RecordedMountOwner` references that exact `Arc<RecordedPacket>`. Its initial
positions alias the packet and applied offsets are absent. `prepare_recorded`
returns an owned candidate without changing current state. `commit` checks both
the exact prior mount revision and current wall owner/revision. Stale/foreign
refusals return the intact candidate. A same-owner wall revision preserves source
cumulative Float32 positions/offsets; changing the wall owner requires a new mount
owner/source boundary. Equal contents or caller numeric tokens cannot authorize
another packet or owner. Snapshots and consuming `retire` methods keep storage
alive explicitly until the final reference drops.

The port preserves both arm rays at source `BOTTOM + .25` and `BOTTOM + .55`,
`REACH = 1.4`, bbox padding `.01`, determinant cutoff `1e-9`, first-vertex normal
cutoff `-.3`, source triangle/array tie order and movement cutoff `.005`. It keeps
original mount coordinates and offsets in Float32, accumulates each translation
through Float32 stores, and leaves prior translations intact on no hit/empty
redraws. Only position, applied offsets and (when moved) the bounding sphere
change. Normals, UVs, colors, mounts, ranges, posts and post grouping stay on the
original packet. Direction arms intentionally use the same traffic `BOTTOM` as
the source caller. Source NaN results, including the pinned V8 `Math.min` signed
NaN Float32 store, remain in recorded output; `validate_numbers` refuses them.
That check validates numbers only and cannot certify a native world producer.

Default hard caps are 2,000,000 total wall vertices, shared 128 MiB and 100 million
work units. Lower limits may be supplied; larger limits are refused. Owned Vec
capacities, conservative 1 KiB metadata allowances, the complete base packet's
charged bound, retained old wall/state buffers and fresh buffers overlap within
the same job byte budget. Separate atomic lifetime ledgers charge each immutable
wall version and mounted buffer until its last Arc drops; snapshots do not make
retired storage free. Preparation includes all retained storage in both involved
owners, including outstanding candidates. Unrelated owners are independent jobs.
Input buffers are already owned before admission, so their existing capacities
are charged even when larger than length. No source arrays are truncated.

Before any ray execution the job charges both rays for every mount, each present
wall slot and every complete triangle: twelve units per triangle reserve its nine
position scalars, two first-normal scalars and visit. This is a conservative work
unit, not a CPU instruction estimate. Applied copies, per-mount work, full position
copies, changed ranges and both source sphere passes are then charged cumulatively
without per-mount resets. Cancellation is checked at entry, before every budget
growth, per ray/slot/triangle and before publishing. Resource/provider/cancel
errors drop fresh output and leave the owner unchanged. No epsilon, ray shortcut,
geometry reduction or guessed provider result is used.

Run `node scripts/rust-reference-sign-mount.mjs` to execute actual AST-extracted
source functions and actual installed Three bounding-sphere code. Source constants
are extracted too. The fixture binds hashes of `src/signs.ts`, `src/map/signs.ts`
and the complete earlier source sign geometry fixture, plus Node/V8/Three versions.
Its walls are explicitly synthetic recorded arrays, never effective-native proof.
The seven packets cover real decoded traffic signs, all traffic shapes, direction
plates, slopes and source quantized angles. Their 105 cumulative redraws check all
343,620 vertex positions, every applied offset, unchanged attributes and bounds
bit-for-bit. The 27 direct query cases cover reach ends, both slot orderings,
first-normal Float32 threshold neighbors, split-arm minimum/one-arm heights, determinant neighbors,
trailing vertices, empty arrays and nonfinite source math.

CPU tests additionally cover missing/failed inputs, malformed replacement
atomicity, exact work/byte frontiers, cancellation, stale and foreign candidates,
correct-owner retry after foreign refusal, all 1,031 cancellation boundaries for
a representative packet, zero-allocation constructor refusals, full owner retirement and allocation
cleanup. Fresh two-redraw allocation peak was 13,600 bytes within the conservative
50,638-byte complete retained/preparation charge; cancellation peak was 6,636
bytes. The largest oracle step charged 600,946 bytes and 78,576 work units.

This checkpoint does not qualify source building-array production, native
same-frame readiness, native wall mounting, atlas pixels/text, materials, GPU
resources, visual placement or performance.
