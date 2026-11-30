# Source sign placement

The module ports traffic-sign style/catalogue operations, `stand`, `signPosts`,
tile ownership over actual decoded Float32 rows, direction faces/layout/placement
and full worker post packing.
The separate [CPU geometry packet](rust-sign-geometry.md) qualifies source meshes
and real ranges. No atlas pixels, actors or native providers are invented here.

`Catalogue` owns complete source names and fixed atlas columns. It preserves the
source style patterns, including lexical numeric patterns and JavaScript's
whitespace set, and the exact `signIndex` reuse/free-cell cutoff. Index append
precharges temporary old/new allocation overlap; failures leave names unchanged.
Prepared post indices refer to the caller's immutable catalogue/map snapshot.
The [source raw reader](rust-sign-reader.md) now prepares complete immutable
asset receipts. The [parking-input helper](rust-parking-signs.md) qualifies source
generation and transactional catalogue candidates. Transport/timeouts and actual
effective host/provider admission remain separate gates.

`select_points` preserves the actual half-open tile test after global Float32
conversion. The global receipt cap is 262,144 rows, enough for Praha's complete
69,812 rows; local rows are capped at 65,536. Selection runs during tile
preparation, not per frame. `prepare_tile_posts` combines selection and placement
under one budget while global rows, catalogue, selected capacity and sort/post
buffers overlap. Direct helpers support already-ready worker snapshots.

`Environment` requires fallible `on_road`, `inside` and `height` methods. The
provider owns separately bounded, complete, same-revision collider/height data;
its receipt must cover up to 4,096 polygons, 16,384 rings and 131,072 vertices,
and the actual source tile sampler/clamping behavior outside the tile. An empty
callback is not a missing-data fallback. Provider failure aborts fresh output at
that exact call. Certified source nonfinite height retains the source guard;
unready data must return `ProviderError::Unready`, never NaN.

Stand retains repeated probes and short-circuit order: push up to 8m in .25m
steps, pull up to 4m, stand .5m from the kerb, then backtrack out of a wall in
.125m steps and bisect to the source .01m stopping threshold. Post grouping keeps
stable rank/input ordering, first eligible post search, strict distance<1.2 and
heading<.5, at most two nonplates and duplicate checks. Plates use the source
`x*1e5+y` key, including its numeric collisions, and final parent/rank ordering.
No alternate spatial search changes ties or callback order.

One job budget caps visible inputs/new allocations at 128 MiB, charged work at
100 million, provider calls at four million, local posts and cumulative sign/from
slots at 65,536, names at 4,096 and source text at 16 MiB. Combined posts are
capped at 131,072; traffic alone remains bounded by its 65,536 rows/slots.
Strings are capped at 4,096
UTF16 units. Finite input coordinate/angle admission is within one million; source
malformed/nonfinite decoded receipts fail explicitly. Sort work is reserved
before a bounded pure sort; each search, lexical style visit, buffer movement
and callback is metered. All nested visible capacities and temporary overlap are
charged. Output owns its post/sign/from buffers and retains no provider reference.
`validate_native_data` checks numeric data only, including finite f64 height that
overflows f32; it does not assert asset, collider, world or rendering readiness.

The independent Node oracle executes actual source `loadTrafficSigns`,
`readDirections`, style/catalogue/stand/posts, `onPolygons` and the actual tile
ownership loop. All three global asset receipts are retained (2,523 / 9,790 /
69,812 rows), with source hashes, decoded direction records and turn entries.
The 5,126,728-byte decoded fixture is capped at 64 MiB. Forty-seven placement
cases match 424 posts and 9,968 ordered Float64 provider calls exactly, including
strict joins, walls/holes, plates/duplicates/key collisions, source height guards
and f32-overflow admission. Scoped owned-allocation cases peak at 14,052 bytes
and release all temporaries on provider/late-work failures. Full global selection
and combined jobs preserve every selected row; local resource refusal never
truncates the asset. These are CPU correctness checks, not native performance.

Dense-tile oracle scenes use explicitly labelled raw-declared collider inputs.
They do not qualify effective IPR/landmark/hidden-building selection or the live
provider. Native activation additionally needs the actual asset/parking producers,
catalogue/atlas binding, exact source ground stack, streaming lifetime, mesh/atlas
and range preparation, wall mounting and loose-post coordination.

## Direction layout and full worker metadata

Owned direction DTOs preserve fractional lane fields, branch/panel order, colours,
symbols, all label/ref/turn arrays and source indices. Layout retains every face,
including signs later rejected by placement. UTF16 character counts, source width
and height arithmetic, point direction and shelf packing match `signFaces` and
`directionLayout`; source width 1024 and exact height remain unchanged. No atlas
pixels are allocated or downscaled. Label access rejects out-of-range metadata.

Direction placement keeps the no-face stand calls, wall rejection and ordered
three-point board clearance, paired board posts and actual gantry center/edge
probes. Gantries retain source road-width fallback, fractional lane width, arm
selection, both leg samples, minimum finite base (including signed zero), accepted
source index and derived truss metadata. Body transforms have their real accepted
source part indices; no virtual vertex ranges or geometry readiness is supplied.

`prepare_worker` stages traffic, direction layout/placement and final packing with
one budget. Traffic worker posts retain original f64 positions/heights. Direction
post positions first become Float32, then the worker samples height at those
quantized coordinates after every direction has been placed. That second sample
has no finite guard: certified NaN/Infinity and all list slots are preserved, and
the separate numeric native-data validator rejects them. Final `sign_post_list`
is Float32 again, including traffic positions; eventual actor registration must
use that list rather than the higher-precision solid-stamping positions.

Worker solids use the exact .06m half footprint and combined post order. Fixed
gantry parts are -1 and still consume a post index; ordinary parts use
`POST_OWNER + index`. Source (mesh, part) groups retain paired board legs and their
owner order, with no city actor IDs or registration. The actual source generates
parts monotonically, so equal group keys remain adjacent even when wall/fixed
parts are omitted. This invariant is checked instead of inventing new identities.
Explicit `source_ground_absent` models the actual old source branch; it is never
a provider-error/unready fallback.

The shared limits additionally cap directions at 16,384, faces and total
branches/panels at 131,072, and label/ref/turn entries at 262,144. Empty strings and
groups are charged before traversal/copying. Visible input capacities, owned DTO
copies, whole layout, body/mid/leg metadata and all packing/group/solid buffers
share the 128 MiB / 100 million work / four million query budget across stages.
Output retains no provider reference. Pure collider/height work and storage remain
the host's separately bounded, ready receipt, not an unbounded callback promise.

The second independent oracle executes actual `signFaces`, `directionGeometry`,
Three CPU geometry and land-worker statements. A read-only observer captures
gantry derived variables after their actual source computation. The actual
`SignFalls.addTile`/knocked constructor prefix observes grouping against real
source ranges, with registration/release sinks; it does not qualify live actors.
Its 78 cases match 229 exact faces, 3,565 ordered calls and 112 final posts,
including Float32 rows/parts, full worker solids, source groups, signed zero and
nonfinite resamples. All source-case outputs release their exact owned allocations;
the largest tracked new-owned peak is 14,329 bytes. Provider refusal, late work and
the byte-admission frontier leave no partial output. No native/GPU scene or
performance measurement is included.
