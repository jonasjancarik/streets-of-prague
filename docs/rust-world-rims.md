# Source world rim query and cache

`sop_world::rims::{RimCache,RimWorld}` ports actual TileWorld.rimAt independently
of the Physical solver. It preserves finite-deck and collision short-circuiting,
ordered eight-direction drop probes, deck-top/fascia bounds, outside edge normals,
roof/below-height exclusions, and known Clear/Air/Wall results. The constants
remain source PARAPET=1 m, PARAPET_W=.35 m and FASCIA=1.2 m.

The source memo is part of behavior. Its numeric Float64 key includes level and
floored 1/8-m x/y; it retains the first result in a key bucket, including when z
changes. Native preserves source arithmetic/key aliasing and SameValueZero
semantics. A source terrainRevision*1024+loaded.size stamp invalidates the memo.
Entry 100001 is allowed, and the next positive-level query clears it. Level<=0
returns known Clear before consulting or invalidating the memo, matching source.

Preparation reserves the complete bounded map before any query. A conservative
bucket/control/alignment budget is reported and capped at 16 MiB; the current
64-bit build charges about 8 MiB. Queries, hits, inserts and capacity clear retain
the allocation. Tests count both allocations and frees across the first query,
100001 entries and the following clear: zero. No simulation random stream is used.

The required borrowed provider distinguishes a known absent deck/roof from
unready evidence. It must supply levelAt, cellAt, below height and complete
rooftopAt coverage; missing tiles, generated roofs or landmarks are errors, not
Clear/Air. Unready/invalid results are not memoized. Below-height NaN and roof NaN
are rejected rather than becoming known empty geometry. The owner must establish
the entire query footprint and revision before calling, including on cache hits.
This module supplies no default or incomplete native provider.

`node scripts/rust-reference-world-rims.mjs` extracts and executes the actual
TileWorld.rimAt method and source constants. Its eight recorded provider scenes
exercise edges, corners, sloping decks, built/open ground, low drops, roofs,
symmetric normals and rooftop-level numeric keys, with changed z and revisions.
The 1,043 calls retain every one of 3,276 ordered provider queries. Rust validates
all query kinds/arguments and all cached results within 1e-12. Complete capacity,
missing-provider and invalid-input cases pass separately. These are exact-input
kernel/cache tests, not qualification of a synthetic provider as real map data.

The [Physical rim solver](rust-physical-rims.md) separately passes its complete
source query tape; its discontinuous analytic-edge limitation remains recorded.
The [landmark support preparer](rust-landmark-roofs.md) now separately qualifies
the existing survey/custom GLB geometry and bounds against actual source queries.
Native integration still requires complete generated/landmark roofs and close-up
facade steps, real actor-aware level/gz/overboard views, source revision ownership,
the full moving probe lease, bridge/shore providers and mapped exact-point cases.
The current native MVP movement loop is not switched by this helper.
