# Streamed graph ownership checkpoint

Tile metadata retains the complete source street fields used by DriveGraph and
WalkGraph: topology, lane/speed/surface/parking/kerb/deck information and level
spans. Legacy render-only metadata can still decode without inventing missing
node IDs or widths. A worker prepares a separate navigation input/result. Its
arrays, string capacities and containing PreparedTile are charged to the tile's
CPU estimate in addition to the existing metadata allowance. Numeric/text/point
and graph quota admission happens before live graph mutation.

The native Streaming owner has one shared 128 MiB graph allocation budget for
drive/walk edges, receipts, retained retired geometry and routing-owned scratch.
It supplements the existing 768 MiB retained tile-cache allowance; it is not
included in that old number. Index, static foreground assets and in-flight
decode/build/staging costs remain separate accounting categories. Actual used
graph bytes are reported, not a claim that the cap is eagerly allocated.

Accepted worker completion queues the current generation ticket. At most one
navigation tile installs at a frame boundary, in accepted completion order.
Drive/walk registration is a pair: failure of the walking half releases the new
drive receipt. Graph failure is visible separately from collision/coarse-render
readiness; it does not become an empty ready street. Retry re-attempts graph
admission against the retained input. Changing invalid source files requires a
fresh tile generation, not pretending the cached input changed.

Evicting a CPU tile releases its two owned receipts. Existing routes/actors may
retain immutable Arc edges, and their allocation leases stay charged until actual
drop. Reload gets a new generation and edge identity. GPU/surface reset retains
the CPU graph receipts and does not register them twice. These rules do not
authorize actors to use missing collision/asset inputs or treat missing graph
tiles as empty obstacle lists.

Two CPU integration tests cover reversed completion order, duplicate registration,
surface reset, shared seam references, retained retired edges, reload/stale-ticket
rejection, paired rollback and explicit retry. Two world tests check all street
fields against self-contained captures of real centrum tiles 8_4/8_5/8_6 and
verify the missing-topology gate. Native strict Clippy and shared app/render Wasm
checks pass. Installation has a dedicated trace span inside the existing frame
stream-install timing, so later native qualification can isolate its cost.

`node scripts/rust-navigation-smoke.mjs` serves real Újezd data with one missing
graph start node. All 20 collision/render tiles become ready, 19 navigation tiles
become ready, one named graph failure remains, and human walking still works.
Travel retires that CPU generation. Returning fetches the corrected input and
all 20 navigation tiles converge. The native graph has 311 drive and 1,696 walk
edges, matching actual source DriveGraph/WalkGraph construction from those tile
lists; its reported allocation charge is 3,054,335 bytes in this scene. This is
correctness evidence under ignored `docs/evidence/rust-stage6/navigation-smoke/`,
not full-city/native performance qualification.

Source Route, driving directions and resumable walking searches are merged and
fixture-qualified separately. Native source TileWorld.around candidate order,
walkAccess/fences, navigation UI/scheduling, dynamic actors, full ordinary traffic
obstacle/signal inputs, missing class/body admission, responders and Stage 6
performance/population acceptance remain open. Current graph readiness alone
does not establish a living-city implementation.
