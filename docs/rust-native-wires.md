# Native tram wires and traction poles

This is the Rust port of `src/wires.ts`: contact wires, sagging span wires, traction poles
and wall rosettes, built for each tile from its real tram tracks and buildings. The slice
covers only the standing wires and poles. Native tile preparation, bounded fine-job
coordination and retained renderer installation are connected in source. Strict
native application checks and the integrated release/device scenario pass below.

## Files

| File | What it is |
|---|---|
| `rust/crates/sop-world/src/tram_wires.rs` | CPU preparation: decoding, source placement and geometry. It uses no crate-internal items. |
| `rust/crates/sop-render/src/tram_wires.rs` | Retained GPU bank: per-ticket vertex buffers, two pipeline pairs and the material uniform. |
| `rust/shaders/tram_wires.wgsl` | Wire shader (unlit, fogged) and pole shader (Lambert with `POLE_WEAR`, fogged). |
| `rust/crates/sop-world/tests/tram_wires.rs` | Carrier: compares against the source on real tiles; boundaries, refusals, caps, cancellation. |
| `rust/crates/sop-render/tests/tram_wires.rs` | Carrier: naga validation for all profiles; bank ownership, caps, retirement, culling, zero-allocation visit. |
| `rust/tests/tram-wires-oracle.mjs` and `rust/tests/fixtures/tram-wires.json` | Runs the actual `src/wires.ts` under Node 24 on 16 real tile cases. |

The world module is exported, with `native_wires` providing the actual cold-worker
adapter below. Renderer installation and live device qualification remain Root-owned.
The original component carriers still use `#[path]` to preserve their checkpoint.

## What is preserved from the source

- Constants: `WIRE` 5.6, `SPAN` 30, `ACROSS` 8, `REACH` 11, `POLE_OUT` 3.3, `POLE_H` 8.2,
  `POLE_MAX_OUT` 40, `SLIDE`, `ANCHOR_H` 7, `SAG` 0.35, `THICK` 0.06. The post values
  `POLE_R`, `TOUGH`, `GIVE` and `POLE_MASS` are kept for later.
- Inputs follow `src/tiles.ts`:
  - rails: `t.rails` filtered to `kind === 'tram'`
  - outlines: grounded buildings (`minh < RAISED`), only `noIpr` ones when `withIpr` and
    `t.solid` is present, then IPR `solid`, then `solid` landmarks; each takes `rings[0]`
  - `onRoad`: inside any `road`, `sett` or `dirt` polygon (even-odd `inPoly`)
  - `own`: the tile box, half-open
- Track height is the source `trackAt` (`track_height` and `deck_rail_level`). When
  `deckRails` is absent, the first covering deck is used. When it is present but empty, the
  track is always on the ground. Otherwise the stretch within 2 m names the level.
- Algorithm and order:
  - contact wires are sampled at most 10 m apart and come first
  - spans start at SPAN/2 along each rail, and spans less than 13.5 m from an earlier one
    are skipped
  - `ACROSS` casts find the outer tracks; a wall within `REACH` takes a rosette, otherwise
    a pole steps off the carriageway in 0.5 m steps up to `POLE_MAX_OUT`
  - a pole must stand inside the tile; the `SLIDE` offsets are tried in order
  - each span has 6 sagging segments
  - `Math.hypot` uses the V8 algorithm
- Geometry is bit-identical to three.js r187:
  - the pole is a closed 8x1 cylinder plus an 8x4 sphere, and the rosette is a 0.3 m box
  - three.js order of operations is kept, including `translate` and normal
    renormalisation
  - Float32 storage and `wearH` (local height for poles, 9 for rosettes) match the source
  - the V8 `sin`/`cos` results for the prototype angles are embedded, so the result does not
    depend on the platform's libm
- Every `StandingPole` keeps its source `x, y, z`, its vertex range in `poles` and its span
  wire's range in `wires`. These are the ranges `knocked()` collapses in the source.
- Materials:
  - wires: `MeshBasicMaterial` `#202223`, both sides, unlit, fogged
  - poles and rosettes: `MeshLambertMaterial` `GALVANISED` with `POLE_WEAR`, front faces,
    using the `pole_wear` WGSL spliced in from `stop_signs.wgsl`
  - lighting uses `source_lambert` on source profiles; fog uses `source_apply_fog` on the
    atmosphere profile
  - linear colours match three.js `Color` exactly (checked in the fixture)

## CPU API (`sop_world::tram_wires`)

```rust
let solids = tram_wires::landmark_solids(landmarks_json_or_none, i, j)?;   // tiles.ts marks
let source = tram_wires::Source::decode(&decoded_tile_json, with_ipr, &solids)?;
let wires = tram_wires::prepare(&source, &decks /* impl Decks */, |x, y| h_at(x, y), || cancelled())?;
// or prepare_with(&source, track, terrain, cancelled) with explicit heights
```

- `PreparedWires { wires: Vec<[f32;3]>, poles: Vec<[f32;7]>, standing, bounds, counts }`.
  Positions are in render space `(east, height, -north)`. Pole vertices are
  `[px,py,pz,nx,ny,nz,wear_h]`.
- Errors are explicit:
  - `Invalid`: malformed JSON, non-finite coordinates, a building without rings, an empty
    road polygon, or a non-finite sampled height
  - `Limit`: input caps, 262144 wire or pole vertices, or the work budget
  - `Allocation`
  - `Cancelled`: nothing partial is returned
- `retained_bytes()` and `gpu_bytes()` are for budget accounting.

## Renderer API (`sop_render::tram_wires` once declared)

- `ReadyTramWires::new(Inputs { device, camera_layout, surface_format, source: Option<SourceTarget>, colours }).await`
  builds every pipeline, layout and uniform once.
- `matches(Option<(SourceProfile, samples)>)`: rebuild the bank when this returns false.
- `install(ticket, Geometry { wires, poles, bounds })` validates, then uploads both streams
  in one step. It refuses `Duplicate`, and `TileResident` when another generation of the
  tile is still resident. Limits are `MAX_TILES` 128 and `MAX_GPU_BYTES` 64 MiB. An empty
  tile is recorded as resident with nothing to draw.
- `retire(ticket)` removes that exact ticket only. `retire_tile(tile)` removes every
  generation.
- `set_wear(&queue, wear)` takes 0..1 (the stop-sign `material.control.z` value) and writes
  the uniform only when the value changes.
- `draw(&mut pass, source, view_projection, &mut DrawCounts)` binds groups 1 and 2 only.
  The caller owns group 0 (camera) and, in source scenes, group 3 (shared light or
  atmosphere). Culling reuses `Chunk::visible` on each tile's bounds. Drawing creates no
  resources and allocates nothing; the carrier checks the `visit` path with a counting
  allocator.

## Initial component integration sketch (historical)

This records the original component handoff. The actual native implementation
uses the `NativeKnown` adapter and generation-owned host described below, rather
than treating an analytic test sampler as the live world's height provider.

1. `sop-world/src/lib.rs`: add `pub mod tram_wires;`. In
   `sop-world/tests/tram_wires.rs`, replace the `#[path]` module with
   `use sop_world::tram_wires::*;`. In the sop-render carrier, replace `mod cpu` with
   `use sop_world::tram_wires as cpu;`.
2. Tile preparation (`tile_job::build_with_sources`, on the worker):
   - Decode `Source` from `decoded_metadata`. In the native profile, `with_ipr` is
     `tile.ipr.is_some()`, since IPR bytes are required when declared and OSM-buildings mode
     is off.
   - Get `solids` from landmarks.json. `TileSources::fetch` already reads it but keeps only
     Hus. Either keep the `solid` polygons per tile there, or call `landmark_solids` with the
     bytes.
   - After the `World` exists, call `prepare` with the deck and terrain samplers (see the
     gaps below).
   - Keep `wires: Result<Arc<PreparedWires>, String>` on `PreparedTile` and charge
     `retained_bytes()` to `cpu_budget_bytes`. An error stays an error; never substitute an
     empty tile.
   - Have the job's cancellation flag back the `cancelled` closure.
3. Renderer:
   - Add `pub mod tram_wires;` and `tram_wires: Option<tram_wires::ReadyTramWires>` to
     `Renderer`.
   - Construct the bank after the source scene and lighting are ready, as `prepare_ground_bags`
     does. Use `SourceTarget { profile, shared_layout, samples }`, where `shared_layout` is the
     atmosphere layout for `BaseLightingAtmosphereNoPost` and the lighting layout otherwise.
     `colours` are `linear_rgb(WIRE_SRGB)` and `linear_rgb(POLE_SRGB)`.
   - Clear the bank in `begin_streaming`.
   - `shader()` currently reaches the source light prefix through `ground_bags::shader`.
     Inside the crate, Root may switch it to `source_shaders` directly.
4. Streaming:
   - Install with the same ticket right after the tile's page commits
     (`commit_tile*`), so wires appear with their tile.
   - Call `retire(ticket)` next to `retire_tile(ticket)`.
   - A new generation must retire the old ticket first.
5. Draw:
   - Legacy pass (`lib.rs`): after the world/stone chunk loops, before `stop_signs`, call
     `w.draw(&mut pass, false, camera_matrix, &mut counts)`.
   - Source pass (`source_scene.rs`): after the facade loop resets groups 1 and 2, call
     `w.draw(&mut pass, true, camera.view_projection, &mut counts)`, then reset groups 1 and 2
     to `source.empty`.
   - Add `counts` to `DrawStats`.
6. Frame: call `set_wear(&queue, dirt)` with the value the stop signs get.
7. GPU loss or recreation: the new renderer builds a new bank and reinstalls every resident
   ticket from the retained `Arc<PreparedWires>`. CPU geometry survives; nothing is
   re-prepared.

## Checks (CPU only)

```
powershell.exe -NoProfile -File ./scripts/rust.ps1 test -p sop-world -p sop-render --test tram_wires -j 2 --locked --offline
powershell.exe -NoProfile -File ./scripts/rust.ps1 clippy -p sop-world -p sop-render --test tram_wires -j 2 --locked --offline -- -D warnings
node rust/tests/tram-wires-oracle.mjs   # regenerates the fixture from src/wires.ts and public/data
```

The oracle covers 12 ujezd tram tiles (deckRails absent, empty and present) and praha
22_64 (IPR `solid`, IPR and OSM modes), 51_42 and 44_63. Each tile's input FNV and SHA-256
are recorded, and the test fails if the local data changes.

## Gaps (not done here)

- **Terrain and deck samplers:** source `hAt` is the composed main-thread ground: relief,
  TIN, road profile, road surfaces, magistrala, bridge walk and kerbs. Source decks are
  `onLevels` (land-worker level masks plus `withMagistrala(withRamps(heightSampler))`).
  Root must provide samplers proven equal to these, possibly `ground_height::Owned::sample`
  and `levels`/`World::raw_level_height`. This slice does not claim that equivalence. The
  oracle uses analytic heights.
- **Landmark solids:** `TileSources` now retains actual solid polygons in source
  manifest order under its existing caps and accounts their nested capacities.
- **Shadows:** the source casts shadows from wires and poles. The native renderer has no
  shadow pass yet.
- **Knocked-down poles:** posts, collision, the falling body and collapsing span ranges are
  not implemented. Only the metadata is kept.
- **Countryside tiles:** they have no rails, so they get no wires.
- **Device scenario:** the native TPV walk and drive along the tracks at eye height and
  overhead, streaming retirement and GPU recovery belong to Root. No GPU, game or
  performance run was made here.

## NativeKnown cold-worker checkpoint

The new exported native_wires module consumes the actual World sampler used by
native geometry/support, including its real TIN/terrain/grade composition and
individual declared deck masks+grid/ramps/grades. It does NOT certify complete
Source hAt parity (road-profile/surface/bridge-walk/kerb installation remains a
separate native-world gap). Native heights already use the native map-reference
coordinate frame; no extra reference offset or analytic replacement is added.

PreparedTile now retains source_digest (fingerprint of exact original encoded
metadata/height/IPR/TIN/levels) and wires: Result<Arc<native_wires::Receipt>,Error>.
Receipt.geometry is the original PreparedWires packet, with actual tile/JSON
fingerprint, NativeKnown profile, work count and owns_world identity check.
Errors keep usable coarse geometry; missing source manifests and unsupported
coverage are errors, never empty placements. Actual absent optional landmark
manifest is certified only through existing TileSources::fetch/decode(None).

Root's bounded follow-up worker seam:

1. Capture actual current Cache Tickets and payloads, and construct at most8
   native_wires::Coverage::from_prepared(ticket,payload) values. Each owns only
   a temporary World Arc for the CPU job; account temporary_bytes until completion,
   including retirement during that job. Require actual adjacent same-index owners.
2. Call TileBytes::build_with_sources_and_coverage(index,sources,&coverage,cancelled).
   Existing build/build_with_sources wrappers use empty coverage; the additive
   build_with_sources_cancellable also retains that default.
3. Validate returned receipt.neighbors() ticket+source_digest values against the
   captured/current cache before publication, plus normal home ticket admission.
   No ticket/revision is invented by preparation. Cancelled discards the whole job.
4. Install geometry.wires/poles/bounds in the retained renderer bank under the home
   ticket; retire/recover with that ticket and the CPU receipt. Missing wires do
   not block the ordinary native collision/coarse tile.

Coverage is closed only over real owned geometry domains, home first then actual
neighbors. Unknown samples never reach World's outside-zero fallback. Declared
decks retain source absent/empty/present deckRails semantics and stable positive
level order. Neighbor Worlds are NOT kept in baked output: only bounded value
provenance remains. Home World is already owned by PreparedTile.

The first real2_2 cold attempt correctly refused a rosette sample at
[-108.77318377796888,-24.50420747960711],0.323m west of its home box. Supplying the
actual1_2 native World resolves this:900wire vertices,4956pole/rosette vertices,
19standing poles,1,234,209charged work in the focused check. No rounding/clamp or
zero-height substitute was added. The test verifies real pole ground heights,
foreign neighbor refusal, genuine empty2_1, missing-manifest refusal, cancellation
and that retiring the neighbor releases its World after baking.

The existing100M host work envelope is partitioned between the kernel and native
height/deck probes, after cold input work. Standalone400M remains unchanged for
its original component entry points; it is not the host allowance. Scratch,
output capacities, source copies, temporary pinned inputs and old/new staging
are preflighted under the existing tile byte cap. No budget or geometry density
is raised/reduced, and this introduces no per-frame preparation work. The original
16tile source oracle is unchanged; native CPU checks are not device qualification.

The optional retry may instead avoid rebuilding the coarse World entirely:
TileBytes::prepare_wires_for_existing_world(&self,index,sources,&home_snapshot,
&neighbor_snapshots,cancelled) accepts a minimal home Coverage captured from the
actual home ticket/payload. It verifies all original encoded component fingerprints,
tile/bounds and immutable index owner BEFORE sampling, then uses that exact home
World Arc. No full PreparedTile/chunk clone or cache payload mutation occurs.
The typed result is Arc<Receipt>; Root's bounded per-ticket fine sidebank can own
it until retirement, validating home ownership, digest and captured neighbor
provenance at publication. Temporary Coverage snapshots stay in the CPU job only. The baked receipt keeps
only the same home World owner already present in its cache payload; neighbor
Worlds are never retained by the output.
The focused regression confirms equal geometry over the same original World and
refuses changed encoded heights or a foreign map owner without any coarse loss.

## Native host and resource lifecycle

The host retains one fine CPU receipt per actual tile ticket. A retry pins only
the existing home World and the needed adjacent coverage; it does not rebuild
or copy the coarse mesh. Publication checks home/neighbor tickets, component
digests and World ownership. Retirement cancels the worker, while its slot and
temporary memory stay charged until its completion or acknowledged failure.
Only changed actual coverage retries a coverage refusal. Permanent source
failures remain visible in diagnostics without a repeated IO loop. The ordinary
explicit Retry action can retry transport/worker failures once; malformed
immutable source is not silently retried. The real-cache lifecycle regression
checks a failed fetch followed by explicit retry and successful same-World
publication.

Fine work shares the existing two-worker limit and 768 MiB native cache CPU cap.
Its conservative temporary reservation covers the kernel's 256 MiB envelope,
pinned inputs and bounded refetch allocation; it is released before charging the
retained receipt. Refetch permits only the original tile's five possible encoded
components, checking total length/capacity against its original admission. The
standing bank additionally caps geometry at 64 MiB. Uploads share the existing
4 MiB per-frame allowance and 512 MiB tile GPU cap. Missing detail keeps the
collision/coarse tile usable. The cache's current fine marker certifies this
connected family, rather than completion of every future world detail builder.

The renderer prepares pipelines and shared light/fog bindings cold for the actual
device, scene and sample count. Each ticket installs both streams together;
retirement removes that exact ticket. GPU loss keeps the CPU receipts and
reinstalls coarse pages and wires on the new renderer. Draw selection uses the
camera frustum, and status/captures expose actual wire draws and triangles.
Standing placement does not yet implement pole collision, knockdown or shadows.

Four actual-cache lifecycle tests pass for same-World preparation, cancellation
and memory in transit, stale/panic acknowledgments, shared worker limits and
neighbor revalidation. Strict integrated native all-target Clippy also passes.
The practical route observer's `--wire-check` passes receipt
`1796092063899-14152`, binary `ffc07bc88db4e5c0cdcd18d7e4dfbbb6577a2471d23ee9c1fdecbd283f5fb055`
from `cdfe0b46`. It loads a genuine noon foot save, walks, boards normally, drives
the existing 450 m Physical route across tile boundaries and back, exits/remounts
beside the wires, checks pause/settings/saves and recovers the actual GPU. All
initial 20 wire rows upload without permanent preparation errors. The bank holds
1,072,584 bytes; two coverage retries retain 247,056 additional CPU bytes.
The TPV capture draws six wire/pole batches (4,108 triangles); the genuine
pedestrian-eye capture draws eight (4,528 triangles). TPV, normal overhead and
pedestrian-eye captures were reviewed, including Czech HUD and menus.

The run completes 12,676 fixed 1/60-second steps, 210.77 simulated seconds in
13.27 seconds of command processing, with zero readiness retries. That roughly
16× command throughput is accelerated correctness testing, not game FPS or an
audio/performance qualification. The first observer receipt `1796091758799-43780`
is preserved: it incorrectly expected the fresh starter Hatch x=1 after a saved
foot resume, whose existing placement is walker.x−2. The observer was corrected;
gameplay and binary stayed unchanged. Earlier passing `1796091829490-28656`
preceded the extra genuine pedestrian-eye exit/remount check.
