# Source sign placement

The first checkpoint ports traffic-sign style/catalogue operations, `stand`,
`signPosts` and tile ownership over actual decoded Float32 rows. Direction
faces/layout/placement and full worker post packing are the next checkpoint.
No mesh, atlas, vertex range, actor or native provider is invented here.

`Catalogue` owns complete source names and fixed atlas columns. It preserves the
source style patterns, including lexical numeric patterns and JavaScript's
whitespace set, and the exact `signIndex` reuse/free-cell cutoff. Index append
precharges temporary old/new allocation overlap; failures leave names unchanged.
Prepared post indices refer to the caller's immutable catalogue/map snapshot.
Actual raw asset decoding, transport/timeouts and paid-parking sign generation
remain named producer gates; constructor acceptance is not their qualification.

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
slots at 65,536, names at 4,096 and text at 16 MiB. Strings are capped at 4,096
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
