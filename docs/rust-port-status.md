# Rust engine port: remaining-stage ledger

The active goal covers every remaining stage of [plan 042](../plans/042-rust-engine-port.md),
including B1 and browser parity. **Physical is the only handling mode**, per the
user's scope change; do not add Arcade/Street modes from the older Stage 5 wording.
This ledger records implementation and acceptance separately. Pending rows are
required work, not optional follow-ups or claims of completion.

Reference source: `aeab7ce9d6e1c944ebba6c4ee4b166ca2809d2cf`. At the Stage 3 checkpoint
`f14cc32f`, `git diff --name-only <reference> HEAD -- src` was empty. Map builds
are recorded per test; do not assume the Újezd and Praha builds have the same date.
The final cutover must repeat that source-delta audit and reconcile every new change.

| Stage | Implementation | Acceptance / outstanding work |
| --- | --- | --- |
| 0 | Partial: pinned source, Stage 2 traces, Stage 3 diagnostics | Expand the plan's feature inventory into individual behavior/scenario rows; archive full reference scenes, defaults, asset versions and randomness/event ordering |
| 1 | Complete for initial Windows target | [Foundation evidence](rust-stage1.md); other device evidence remains a later release gate |
| 2 | Complete bounded MVP, Physical only | [Playable slice and known differences](rust-stage2.md) |
| 3 | Complete qualification baseline | [Timing and unresolved pacing finding](rust-stage3.md); full-city performance remains unqualified |
| 4 | In progress: native tile jobs, generation cancellation, bounded resident cache/uploads, indexed chunks, camera frustum visibility, labelled lattice/step-line sampling and declared TIN terrain | Full layered road/structure geometry, remaining world builders, countryside/PMTiles and long fresh-district/reuse tests remain |
| 5 | Pending beyond MVP | Complete on-foot actions, all vehicle classes with Physical handling, entry/theft/passengers, full cameras/interiors/mirrors, avatar animation/actions and inputs |
| 6 | Pending | Graphs/traffic/parking/signals, crowds/tours/passengers, police/emergency services, fire/destruction and interacting scenario groups |
| 7 | Pending | Every public transport, boats/flight, fares/economy, missions/jobs/factions, navigation and interruption/time-jump rules |
| 8 | Pending beyond MVP | Material/effect ledger, full weather/lighting/detail, all audio semantics/mixing, complete localized UI/maps/accessibility |
| 9 native | Pending | Save v1/v2 migration, atomic persistence, services, input/lifecycle, Windows/macOS/Linux packaging and real-device matrix |
| B1 / browser | Pending executed runtime | Shared Wasm checks exist; actual WebGPU host, DOM/audio/storage, replay and mobile checks remain. WebGL2/XR require separate implementation and device evidence |
| 10 native | Pending | Final reconciled ledger, scenarios, visual/audio/save/recovery/long sessions, matched complete scenes and release artifact |
| 10 overall | Pending | Browser parity, compatibility/VR acceptance, deployment/rollback and maintenance ownership; retain TypeScript until every required runtime capability works |

## Current Stage 4 slice

Use the existing release build and data folders:

```powershell
./scripts/rust.ps1 build -p sop-native --release --locked
./scripts/rust.ps1 run -p sop-native --release '--' --stream
./scripts/rust.ps1 run -p sop-native --release '--' --stream --data ../public/data/praha_now --at=2.7,-184
node scripts/rust-stream-smoke.mjs
node scripts/rust-tin-smoke.mjs
```

`--stream` opts into the in-progress world path; ordinary launch preserves the
Stage 3 preloaded comparison. Any format-2 index can be addressed, but this is **not
yet a correct whole-city world**: it currently builds the MVP terrain lattice,
road/pavement polygons, IPR buildings and barrier panels. It does not yet implement
lattice-only step mesh clipping, retaining-wall faces, layered road/bridge/tunnel sampling, all fallback buildings,
landmarks, vegetation/furniture, parked vehicles, signs or countryside. Avoid treating
a successfully loaded district as proof of those missing semantics.

The shared scheduler separates collision, coarse-render and fine-detail readiness.
Native starts from one tile, then runs at most two fetch/build jobs. Completed owned
results carry generation tickets; superseded results cannot install over newer data.
Cancelled jobs occupy their worker slots until completion, bounding background work
under repeated travel. Required player/predicted-ground tiles load before optional
camera surroundings. The occupied vehicle and foreground parked car retain collision
coverage. Missing required coarse ground holds simulation rather than permitting a fall.
The HUD shows `LOADING`; tile errors remain visible through the command API and
explicit `retry_tiles` retries them.

Native provisional limits are 49 wanted tiles, 768 MiB accounted CPU residency,
512 MiB logical GPU residency, and 4 MiB of world uploads per presented frame.
Per-tile decoded accounting is capped separately. CPU accounting includes actual
retained vertex/index/grid/collision capacities plus a conservative 16× source JSON
allowance for metadata allocations; it is not a process-RSS measurement. In-flight
encoded/decoded bytes, builder scratch, the shared index, retained startup snapshot,
driver/allocator reservation and pending resource retirement are separate costs.
Two jobs bound builder concurrency, but peak scratch accounting still needs profiling.

Render chunks use provisional 64 m cells and at most 8,192 triangles per chunk.
Identical positions/normals/colours are indexed without welding seams. Each chunk's
actual bounds drive a conservative homogeneous frustum test using the current
camera matrix. No building occlusion or shadow/reflection culling is claimed yet.
Compare 32/64 m chunking and paced frame tails before selecting the final policy.
Static pages/bindings/pipelines are retained; a tile only becomes coarse-ready after
all its chunks have been uploaded. Retirement removes its exact generation. Device
recovery keeps CPU collision/chunks and requests GPU reinstallation.

The native API adds `travel {x,y,h}` for unloaded destinations and `retry_tiles`.
Travel holds input/simulation until readiness; ordinary `place` still requires safe
ready ground. `status` includes `streaming` counts and `ground_ready`. These test
commands do not replace the later player-facing map/travel UI.

## Recorded checks

The first HTTP integration check injected a missing height payload and a corrupt
height payload while delaying tile metadata. It rejected two superseded completions
after rapid travel, recovered both failures after retry, converged to 20 coarse tiles,
walked/entered/accelerated with Physical handling, and captured third-person,
normal overhead and eye-height views. All three were inspected. Raw records and
images are under `docs/evidence/rust-stage4/stream-smoke/` and remain uncommitted.
This checks the lifecycle, not full-city geometry or native performance improvement.

Shared tests cover priority/duplicate demands, partial map edges, collision/render
readiness, pending-upload reservation, reset/reinstallation, cancellation generations,
failure/retry, real tile decoding, seam-safe collision, chunk bounds/index conservation,
bounded chunks and conservative frustum cases. Keep the existing Physical and ground
reference tests alongside these. The next required work is exact terrain/structure
sampling and builders, followed by fresh-district and warm-return residency captures.

The streamed collision sampler now ports the default `src/terrain.ts` behavior:
Float32 lattice decode semantics and edge clamp, labelled-side corner weights,
cornerless-sliver fallback, flat terrace priority and surveyed step-line blending,
including end facing and disagreement checks. The experimental side-plane option
remains disabled as in the reference. A committed fixture exported by
`node scripts/rust-reference-terrain.mjs` compares 4,726 samples across ten synthetic
and real-tile cases, at 1e-8 m tolerance. These are sampler checks; corresponding
lattice-only step-cut render geometry and higher-level road/structure wrappers remain pending.

Declared TIN1 tiles now load their required `.tin.bin.gz` payloads and build the
reference constrained triangulation on workers. Collision sampling, bare ground
and road/pavement overlays use those actual triangle planes. Malformed lengths,
height counts, vertex references, future formats and inconsistent manifest entries
fail explicitly. Lattice terrain remains the fallback only where the index does
not declare a TIN; a missing declared TIN is a tile failure, not a silent downgrade.

`node scripts/rust-reference-tin.mjs` exports three Praha fixtures with 48,960 height
samples. Tests match initial and constrained triangle indices in order, side labels,
split breaklines and source kept/lost counts exactly; heights match within 1e-5 m.
The larger sample includes every breakline and both nearby sides. An alternative
CDT prototype failed by up to 3.06 m near a few lines, so it was rejected. The
implemented path preserves source quicksort ties and constraint-flip ordering,
including duplicate-point failure behavior. Adapted Delaunator/Constrainautor code
carries its ISC notices; `robust` 1.2.0 supplies numeric predicates on both targets.

A native Praha check converged 25 TIN tiles around V Dolině, initialized Physical
driving on the road, moved safely and captured TPV/normal-overhead/eye views. Those
views were inspected. Logs and state are in `docs/evidence/rust-stage4/tin-smoke/`.
This is a terrain/lifecycle integration check; bare colours, simplified barriers,
missing details, layered structures and full-world readiness remain open gates.
