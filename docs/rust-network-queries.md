# Owned source street graphs and queries

This first Stage 6 preparation slice ports source `network.ts` DriveGraph and
WalkGraph admission/removal plus their geometric/query foundation. It creates no
traffic, population, responders, actor identifiers, boarding or movement policy.
[Route advancement and satnav/walking searches](rust-routing.md) are separate
source consumers of these owned graphs.

`network::RawStreetEdge` reads the actual source format: required string id/u/v/hw,
point array and width; optional name, lanes, maxspeed, level/levels, surface,
parking orientation pair, kerb pair and bridge-end deck records; default-false
oneway/bridge/tunnel flags. Nullable source numeric/string fields remain Options.
Unknown rendered-road DTOs must not be admitted by inventing node identifiers or
widths. The integration owner extends the world's existing partial road reader
without breaking old render-only tile fixtures, then converts valid topology.

`DriveGraph::add_batch(Vec<RawStreetEdge>)` and `WalkGraph::add_batch` validate the
entire batch and prepare owned geometry before mutating graph membership, refs,
twins or counters. The first version of an id wins while shared tile references
increment source refs. Drive edges are already directed in the map; the graph
does not synthesize reverse edges for an oneway=false record. Lane offset, kerb
limits, narrow-lane speed, class/maxspeed cap and level-span conversion follow
the source. Walk edges filter NO_STROLLING, retain undirected adjacency and source
road-side offsets. Edge/adjacency order and fresh-walk order stay source ordered.

Successful admission returns a must-use owned `DriveBatch`/`WalkBatch` receipt.
The host retains each receipt for its tile's graph lifetime and consumes it with
`graph.release(receipt)`. Walk receipts expose both complete tile `edges()` and
source `fresh()`. Release decrements refs and returns only edges that left,
repairing reverse twins in source order. A foreign graph returns
`ReleaseError {batch}` intact, so the correct owner can still release it. Dropping
a receipt without release is a caller lifecycle error: membership remains pinned
until the graph drops. There is no hidden automatic forgetting policy.

Edge handles are Arc-owned, with sealed immutable raw/geometry data exposed by
getters. A forgotten edge held by a consumer keeps its path and fields. Source
first-seen `n` becomes graph-local `EdgeSerial`; re-adding the same raw id after
forgetting receives a new serial and cannot alias the old object. Refs and twin
serials are atomic; private weak twin peers support source repair without strong
reference cycles or a growing global weak registry. Public twins expose identity
only. Dereferencing a retired twin's *geometry* (for example the source testkit's
`first.twin` route endpoint) remains an explicit gate; no dependent route consumer
is qualified by this slice. Graph mutation remains owned by its host; individual
atomic field reads do not establish a concurrent whole-graph snapshot contract.

`GraphBudget` can be cloned into drive/walk graphs with `with_budget`. Geometry
leases charge admitted edges, raw/path points and conservative owned-byte costs;
receipt leases charge their reference arrays. Removing graph membership does not
refund retained geometry. Its charge remains until the last Arc actually drops,
including across graph destruction. Geometry fields have no public mutation API
that can resize an admitted path behind that charge. Index capacities and caller
copies are separate host memory; the usage counters are not an allocator RSS meter.

Defaults bound retained edges (250,000), raw+path points (2,000,000), owned-byte
charges (256 MiB), receipt references (1,000,000), incoming edges (65,536), points
per edge (16,384), each text field (4,096 bytes) and query candidates (250,000).
Counters use checked arithmetic and preserve the JavaScript-safe source serial
range. Invalid identities, missing/invalid widths, nonfinite points/fields,
malformed level spans and overflowing geometry are rejected before publication.
These are defensive resource/format gates around source code that assumes valid
pipeline input; they do not replace valid source lane or level rules. Failed
preparation returns partial reservations and leaves prior graph state unchanged.

Pure helpers port Polyline cumulative stations/segment headings/at, offsetLine,
projection, segment distance, slicePath, junction trim/curve, laneLevels,
levelOnLane and roadHint. Junction curves return Result for invalid derived
geometry. Queries require finite normal inputs and admitted paths. Next-edge
selection takes an explicit [0,1) sample and implements source U-turn avoidance,
dead-end fallback, main-road filtering and weighted lean. It allocates no temporary
candidate Vec. No RNG, schedule or driving behavior is invented.

`DriveGraph::start_on` matches source satnav heading-weighted projection and its
25 m gate. `WalkGraph::nearest` matches actual walkingDirections nearest: duplicate
candidate removal, .01 m path cutoff, explicit span/level versus flag-sign filter,
strict radius/tie order and an injected access predicate. That callback is the
future host's actual walkAccess query; this slice does not pretend a line across
walls/levels is accessible. Candidate caps and foreign edge checks are explicit.

The host must retain graphs beyond visible/render tile lifetime. Source TileWorld
joins a tile once, retains streets 500 m beyond its loading radius and around
anchors within 400 m, trims at most about once a second and refuses to forget
loaded/building tiles. Its onEdges/onForget, anchor population and older-map
complete graph path are host producer contracts, not default policies added here.

`scripts/rust-reference-network.mjs` executes actual DriveGraph/WalkGraph add/remove,
nextEdge, Polyline/offset/junction helpers, roadLevels, assist.project,
satnav.startOn, pathfinding.slicePath and AST-extracted private walking nearest.
Sixteen lifecycle transitions cover synthetic duplicate seams, first-wins data,
parallel twins, self loops, unload/re-add and actual centrum 250 m tiles 8_4/8_5/8_6.
Fixtures retain source/real-tile hashes. Tests compare topology, refs/twins/order,
geometry/levels, 2,256 choices, 240 starts and 640 level/access nearest queries,
plus degenerate polylines and backward slices, with exact choices and 1e-9 numeric
tolerance. Separate tests cover atomic format/budget failure, retained geometry,
shared budgets, foreign receipt recovery, serial incarnation and query caps.

Remaining gates: world/streamed graph wiring and source retention policy,
native Route/A*/walking host wiring, spatial indexes/names, access-world queries,
retired twin-data semantics where needed, dynamic actor contracts and all living
city behavior. Native scenarios/device measurements remain serialized under the
integration owner; this CPU preparation slice does not complete Stage 6.
