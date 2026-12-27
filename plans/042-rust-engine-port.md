# 042: Complete Rust port with a custom wgpu engine

Status: IN PROGRESS. Rust replaced the TypeScript game for both targets (`f1c9c59ad`).
See the [milestone ledger](../docs/rust-port-status.md) for individual checks.
Full parity and browser qualification still need separate evidence.

Use Rust and wgpu, prioritizing native desktop third-person performance. Deliver a
playable native MVP at Stage 2, qualify its native TPV performance at Stage 3, then
expand native gameplay and streaming. Browser WebAssembly remains a secondary
supported target, with its own readiness checkpoints and release gates. Browser
work must not block native milestones or force a slower native rendering path.
The Python map pipeline, game rules and source assets remain shared.

**Architecture decision, 29 November:** wgpu is retained for both targets. Native
TPV, on foot and driving, leads design, budgets and acceptance. Native capability
paths may ship before their browser equivalents; overhead and first person remain
parity targets. The [engine/renderer architecture](../docs/rust-engine-architecture.md)
ties the design to the performance logs and specifies frame ownership, forward
passes, spatial batches, visibility, ground, characters and streaming readiness.

Reference inspected for this plan: `aeab7ce9d6e1c944ebba6c4ee4b166ca2809d2cf`.
There were no working-tree changes at inspection. `src/` contains 330 TypeScript
files and approximately 80,000 nonblank lines; this is a substantial runtime
replacement. Existing plans sometimes describe older states or unmerged work:
the pinned source and observed game behavior are the reference, not their status text.

## Execution sequence, 8 December: finish native before browser work

Finish the full required native milestone before resuming browser-specific
implementation, scenarios, device runs, packaging or production builds. This
supersedes the earlier overlapping B1/browser schedule. Native completion includes
all planned gameplay, content, presentation, audio, Physical-only Rapier R1/R2,
applicable platform, performance and product gates; it is not a bounded demo.
Preserve browser branches, unfinished work and failed receipts. B1, WebGPU,
WebGL2, WebXR and the remaining browser parity gates are still required afterward.
Only inexpensive, nonblocking Wasm compilation checks of changed shared contracts
continue where warranted. Shared gameplay, data and Source saves stay compatible.

## Outcome and meaning of 1:1

The finished port must preserve the game's places, content, rules, recognizable
driving character, cameras, presentation, sound, controls, settings, saves and
services. The explicit Rapier migration below permits intentional changes to
physical simulation and trajectories while retaining gameplay behavior and rules.
Windows is the first native test target; macOS and Linux are native release targets,
with real-device validation recorded separately. Browser WebGPU is the secondary
runtime target. Existing browser compatibility, lower tiers and browser VR remain
in the parity ledger, but are browser release gates rather than native blockers.
Secondary means later delivery and separate optimization, not silent feature removal.

1:1 means equivalent player-visible behavior and appearance, with measured
tolerances for floating point and rendering differences. It does not require
identical pixels across GPU backends, identical private classes, or reimplementing
the Python pipeline in Rust. It does require recording every omitted behavior:
an attractive city viewer, or a game missing transit, audio or VR, is not complete.
Existing limitations are documented rather than silently redesigned during the port;
the [Rapier physics decision](#physics-decision-1-december-rapier-foundation-driving-later)
is an explicit exception to legacy solver/trajectory parity, not to content, money,
interaction, ownership or save requirements.
Native completion and full cross-platform completion are separate claims: a native
release can precede browser parity, while the overall port remains open until its
browser requirements are met or the user explicitly changes that scope.

Pin code, data build/version, assets and reference scenarios together. Track changes
made to the TypeScript game after that pin in a migration ledger. At final cutover,
reconcile the ledger against the agreed release revision so the port has not merely
caught up with a months-old snapshot.

## Execution priority, 30 November: playable integration first

For Stages 4–10, prioritize a visibly more complete native game. Deliver small
playable slices through ordinary controls, then use focused checks to fix the
problems they expose. Isolated reference fixtures support that work; accumulating
more fixtures or reproducing every intermediate floating-point value is not a
milestone. Preserve Physical as the only handling mode and keep browser work on
its secondary track.

### Next integration checkpoint

Use one reproducible real Prague route: cold launch into TPV, walk, enter the car,
drive across streamed tile boundaries, return, exit, pause/resume and save/reload.
Connect the prepared world geometry, representative materials, avatar, HUD and
audio to the running native game. Check ground continuity, collision/support,
camera behavior, loading and retirement on that route. Record missing content
honestly; this checkpoint does not declare Stage 4 or the full port complete.

Then extend that same integrated build with real traffic and pedestrian behavior,
followed by responders and transit according to their actual dependencies. Each
worktree's next slice must name the observable behavior it will add to that build
and its integration command/scenario. Land the smallest runnable version before
expanding its isolated qualification corpus.

### Verification proportional to risk

- Keep strong regression checks for data/save compatibility, money and rules,
  interaction/event order, collision and geometry integrity, crashes, ownership,
  cancellation and bounded resource use. Floating-point simulation comparisons
  should use tolerances appropriate to gameplay and reference repeatability.
- Judge rendering by faithful player-visible appearance: material identity,
  lighting, silhouettes, animation, text readability and consistency at normal
  TPV, pedestrian/first-person and overhead views. Missing draws, seams, flicker,
  broken normals and visibly wrong shading remain defects. Cross-backend pixel
  identity, half-float distance and tiny texture-filtering differences are not
  general feature integration or release gates.
- Check audio through real events, timing, pause/mute/activation, spatial behavior
  and offline loudness/quality measurements. Exact PCM comparisons can diagnose a
  codec or DSP bug; they are not a universal prerequisite for connecting sound.
- For each slice, run the required build checks, affected regression tests and a
  relevant integrated smoke/scenario. Expand testing when a failure, material
  risk or unresolved concern justifies it. Reserve exhaustive visual, platform
  and long-session qualification for the corresponding completion/release gates.
- Measure native performance on matched scenes and workloads, with actual
  content/counts and equivalent visible quality. Keep device measurements
  serialized and pause competing builds for timings. Passing tests does not
  establish a performance gain, and missing content cannot count as one.

Existing exact pixel/sample probes and their failed results remain diagnostic
records. Do not rewrite a failed comparison as a pass or alter frozen evidence.
Record the revised acceptance policy separately, review representative in-game
views, and distinguish visually immaterial backend differences from actual bugs.
An immaterial numerical mismatch alone must not hold a feature indefinitely in an
uninstalled state. This policy supersedes stricter ad hoc qualification gates;
it does not waive gameplay, visible-quality or resource-safety defects.

Park further backend-precision investigations when no visible defect or concrete
integration blocker remains. Choose the native backend for performance, stability
and target support; reproducing a browser backend's internal rounding is not a
reason by itself to change it.

## Physics decision, 1 December: Rapier foundation, driving later

**User-authorized direction:** adopt Rapier as the native physics foundation.
Move driving to Rapier in a later migration phase as well. This supersedes the
earlier instruction to port and retain the legacy custom collision/rigid-body
solver. Rapier is not limited permanently to loose furniture. Physical remains
the only player-selectable handling mode; do not introduce Arcade/Street or a
permanent legacy-versus-Rapier handling menu.

This is a plan change, not a claim that Rapier is already installed or qualified.
Substantial custom physics already exists in the working Rust build. Keep that
build usable as an interim baseline while replacing responsibilities in bounded
slices. Preserve existing reference traces and failed receipts as historical
evidence; do not relabel them to imply acceptance of the new backend.

### R1 — streamed collision foundation and loose bodies

Introduce a narrow native Rapier adapter with explicit body/collider ownership,
stable gameplay-ID mapping and bounded preparation, installation and retirement.
Use the real prepared world: road/terrain surfaces, kerbs, walls, bridge decks,
tunnels and other collision layers. Collider preparation/readiness is distinct
from render detail; missing collision support never becomes invented flat ground.
Keep required colliders resident while bodies need them, including sleeping or
parked bodies. GPU recovery must not reset physics or gameplay ownership.

Prove one real loose-prop/contact slice on a Prague street, then extend it. New
generic rigid-body/contact work should target Rapier rather than continuing a
second custom solver. Gameplay breakage thresholds, damage, health and related
notifications remain game-owned rules. If interim legacy-driven cars have Rapier
proxies, make the authority and any impulse exchange explicit; do not let both
solvers independently resolve the same body's movement.

### R2 — move driving to Rapier later

Once the collision/streaming adapter is stable, migrate the player car and nearby
interacting vehicles to Rapier-owned chassis motion and contact response. Start
with one Hatch on the actual native route, using raycast suspension and a tuned
vehicle controller as the first candidate; then cover a heavy Van and Bike/Moto
before extending every admitted road-vehicle class. Driving migration is planned
required work for completed native Stage 5/10, not an optional debris experiment.

Retain vehicle identity, authored dimensions/axles, controls, drivetrain/steering
intent, animation, damage rules, entry/exit, passengers, jobs and source-format
saves. Source tuning is input/reference material, not proof that its constants
have identical units or meaning in Rapier. Suspension, grip, braking, balance,
lean/fall and vehicle-specific forces still need deliberate gameplay tuning.
Rapier does not supply traffic AI, boarding, missions or complete driving feel.
Route-based distant traffic can remain inexpensive logical/kinematic simulation;
choose nearby body roles explicitly and preserve population/interaction coverage.

Keep logical saves independent of Rapier's internal serialization. Reconstruct
admitted bodies on load while preserving source-compatible fields and real actor
ownership. Each migrated body has exactly one movement/contact authority. Remove
its old custom solver path after the Rapier slice passes; migration coexistence
is transitional, not a reason to maintain both solvers indefinitely. Character
move-and-slide, camera/world queries and other bodies can follow the same adapter
as their gameplay contracts are ready, without replacing authored action logic.

### Acceptance and sequencing

Keep native TPV/wgpu primary and browser delivery secondary. Use the existing
worktree/integration ownership rules for this lane; continue compatible playable
feature work while the adapter is prepared. Stages 1–3 remain historical accepted
legacy-backed milestones, and versioned previews can retain that interim backend.
Full native completion requires the later Rapier driving migration and its evidence.
Track shared Wasm compatibility and eventual browser physics integration separately;
native adoption does not require waiting for a browser equivalent.

Use a fixed physics timestep, initially 60 Hz with render interpolation; preserve
pause and explicit gameplay/event phases. Accelerated correctness tests still run
every physics step. Check acceleration/braking/steering usability, kerbs and slopes,
bridge/tunnel support, wall/car/prop contacts, rollover, streamed seams, collider
retirement, pause, save/reload and passenger/job outcomes through ordinary controls.
Keep strong money, rules, ownership, collision integrity and resource-bound checks.
Legacy exact physics trajectories are diagnostic references, not required Rapier
outputs; record and judge intended physical differences against the new baseline.

Measure physics CPU cost, awake-body/contact counts, memory and collider arrival/
preparation hitches on matched routes/content. No automatic FPS gain is promised.
Pin the actual library/features during the adapter slice; use Rapier directly in
the custom engine without adopting a full game engine. The older browser-only
[plan 041](041-knockable-furniture-rapier.md) is background context, not the native
scope, dependency version or rule that cars must stay outside Rapier.

## Recommended technical direction

Use Rust with wgpu and WGSL for a game-specific engine. The current game already
uses WebGPU through three.js (`src/renderer.ts`, `src/webgpu.ts`): this project buys
control of simulation, memory, scheduling, resource lifetime and drawing. It is
not automatically a frame-rate improvement, and GPU-heavy effects will still cost.

Use libraries for windows, math, file formats and platform integration. Do not
build an editor, a general-purpose engine framework or a new physics model before
the first playable slice. Do not adopt Bevy or another complete game engine under
the custom-engine label.

| Piece | Planned choice | Boundary or decision gate |
| --- | --- | --- |
| GPU | wgpu, explicit WGSL shaders | Native profiles lead; capability-selected native optimizations and a separate browser-compatible path |
| Window/input | winit on desktop; canvas/browser adapter on web | Shared action commands, platform-specific focus and event loop |
| Math | glam-style vectors/matrices | Preserve JS double precision in sensitive simulation and geospatial calculations initially; convert to GPU floats at extraction |
| Data | serde JSON, gzip decoder, explicit little-endian binary readers | Read the existing versioned map; validate lengths/counts before allocation |
| Models/textures | glTF/GLB, image and meshopt decoding libraries | Audit every extension/texture format actually used; validate native and Wasm builds |
| Simulation | Explicit systems and typed entity handles | Match current update ordering; add an ECS library only if a concrete need appears |
| Physics | Rapier foundation, followed by Rapier driving | R1 adds streamed colliders/loose bodies; R2 replaces legacy-driven body motion/contact response. Physical only; preserve gameplay/saves, accept intentional solver/trajectory changes |
| UI | Keep the browser's DOM/CSS shell; native widgets over wgpu | A lightweight UI library can provide layout/text/input, but current game styling and flows remain the acceptance reference |
| Sound | Shared sound events/parameters, native mixer and Web Audio adapters | Preserve procedural synthesis, spatialization, buses and recorded clips |
| Jobs and I/O | Async requests and owned job results | Native workers; browser cooperative execution or message-based workers; no blocking render loop |
| Tests | Shared commands, state snapshots, scripted inputs and image capture | Native and browser adapters run equivalent scenarios |

The UI library, native audio implementation and codec versions are selected by
small compatibility tests in Stage 1. They are not reasons to postpone Stage 2.
A debug overlay may use egui; that does not establish final UI parity.

### Code boundaries

Add an isolated Cargo workspace under `rust/`. Start with a few crates, not one
crate per feature. The names below describe intended responsibilities:

```text
rust/
  crates/
    sop-core/       input commands, simulation, coordinates, save DTOs, RNG
    sop-world/      map readers, terrain, graph and mesh construction, tile jobs
    sop-render/     wgpu resources, materials, passes, render extraction
    sop-app/        loading, game lifecycle, audio/UI commands, test interface
    sop-native/     desktop entry point, files, HTTP, audio, window integration
    sop-web/        Wasm entry point, fetch, DOM bridge, storage, browser audio
  shaders/         WGSL source and reusable material functions
  tests/          small fixtures, replay traces and parity checks
```

`sop-core` does not depend on wgpu, winit, the filesystem or the DOM. World builders
produce CPU data; the renderer owns GPU resources. Simulation produces render and
audio descriptions, not mutations of a three.js-like scene graph. Platform adapters
deliver input, time, loaded bytes and persistence results through narrow APIs.

Keep gameplay authority in Rust on both targets. JavaScript remains legitimate
platform glue for DOM UI, maps, Web Audio, permissions and existing web services.
Do not cross the Wasm/JS boundary once per person, vertex or sound sample: exchange
batched commands and compact view models. A retained HTML screen is not a second
game simulation.

The application owns the tick policy. The legacy baseline reproduces the reference's
order and `dt` semantics: a frame `dt` clamp of 0.05 seconds, settings/map pause and
test override. Retain its exact step records as historical references. The Rapier
lane uses the fixed physics step described above, with explicit gameplay/event
phases and render interpolation. Pause, input handling, timers and rule outcomes
must remain correct; intentional new solver trajectories use a separately recorded
baseline rather than an unchanged-legacy-integrator acceptance gate.

### Shared boundaries and secondary browser support

- Keep a shared-core `wasm32-unknown-unknown` CI check from Stage 1 to catch accidental
  platform coupling. Executed browser validation belongs to checkpoint B1 and later
  browser milestones; native feature completion does not require web execution parity.
- Device creation, fetch, decode jobs and persistence are asynchronous. No filesystem
  assumptions, native-only executor, blocking waits or mandatory thread pool in shared code.
- Keep core algorithms independently schedulable. Native uses worker pools and its
  own I/O/cache budgets; the web adapter uses cooperative or message-based workers.
  Shared-memory Wasm threads need a separate hosting/dependency audit. Browser
  scheduling limitations do not cap native concurrency.
- Select graphics capabilities per backend. Native can use resource arrays, compute
  culling, indirect submission or compression when supported and measured beneficial.
  Record the web alternative and implement it in the browser track; its absence does
  not block a native optimization. Game rules, save formats and source data stay shared.
- Treat Wasm memory, peak decompression memory, copies and download size as budgets.
  Stream data; do not embed Prague or eagerly load the full city into a Wasm heap.
- Preserve HTTPS/CORS/range-request behavior, audio activation, pointer lock,
  touch/gamepads, visibility changes, resize/DPR and storage failure handling.
- Verify WebGL2 fallback separately. wgpu offers it, but with feature restrictions;
  compiling for Wasm does not prove the reference game's fallback works.
- Treat WebXR as a browser feasibility check and browser completion requirement.
  The reference's `src/vr.ts` currently uses WebGL. WebGPU XR bindings are a distinct
  integration: do not assume wgpu's ordinary canvas surface supports an XR layer.

The wgpu documentation confirms native/browser backends and the restricted WebGL2
fallback; winit documents its canvas host. The wasm-bindgen threading guide explains
the additional worker and blocking constraints. See the dated references below.

## What can be reused

The data contract is a useful separation already present in the game:

- `src/contracts.ts`, `src/data.ts`: format 2 index/tile metadata and versioned URLs.
- `src/tileBinary.ts`: payload validation; `src/terrain.ts`: terrain decoding.
- `src/tileWorker.ts`: IPR geometry decoding and worker-built render arrays.
- `src/map/geo.ts`: local metres, east/north; render axes `(east, up, -north)`.
- `pipeline/`: source downloads, GIS processing, surveyed geometry and map export.
- Existing models, textures, atlases, audio, schedules, translations and source credits.

For example, the locally available Újezd map has 25 tiles of nominal size 250 m,
63 × 63 terrain samples per tile, and `iprRef = 180`. Heights are unsigned 16-bit
values with the metadata's unit (default 0.1 m), offset by 100 m above sea level;
render heights subtract the reference. IPR vertices are signed centimetres relative
to the tile corner horizontally, with their existing vertical reference. Terrain
labels, bridge levels, byte alignment, material bytes and north/sign conventions
must be ported explicitly, not guessed from a screenshot.

Keep source data formats stable for the first stages. A versioned, disposable mesh
cache can be added later with keys for source data, builder version and material
layout. If a TS exporter is used to extract a procedural vehicle for the early MVP,
it is a build tool with provenance, not a shipping dependency on the old runtime.

## Staged delivery

Each native stage ends in a runnable build with missing features listed. Numbered
stages give the native dependency order; browser checkpoint B1 and later browser
parity work run as a secondary track. Check visual and sound parity as features
arrive. Completion requires recorded evidence, not the presence of prototype files.

From Stage 5 onward these are **acceptance milestones, not strict start barriers**.
The dependencies below describe integrated completion. Independent feature slices
can start earlier once their actual interfaces and fixtures are ready; see
[Parallel implementation after Stage 4](#parallel-implementation-after-stage-4).

| Stage | Deliverable the user can try | Depends on |
| --- | --- | --- |
| 0 | Reference build, feature ledger and reproducible comparison routes | Current game |
| 1 | Native window drawing a real Prague tile; shared crates compile for Wasm | 0 |
| 2 | **Native MVP: walk and drive around Újezd in third person** | 1 |
| 3 | Native TPV performance baseline, frame pacing and capability profiles | 2 |
| 4 | Stream and explore the whole city with correct ground and buildings | 3 |
| 5 | Walk, enter vehicles, drive all vehicle classes; full camera modes | 4 |
| 6 | Living streets: traffic, crowds, police, emergency services and destruction | 5 |
| 7 | Public transport, boats, aircraft, jobs, money and progression | 6 |
| 8 | Complete visual, audio and interface parity | Feature-by-feature work from 4–7; finish after 7 |
| 9 | Native product completeness and packaging; separate browser readiness | 4–8 for native; B1 and feature parity for browser |
| 10 | Native parity release, followed by independently accepted browser cutover | 9 plus each target's reconciled ledger |
| B1 (secondary) | Browser WebGPU MVP and compatibility feasibility report | 2; not a dependency of native Stages 3–10 |

### Stage 0 — establish the reference

1. Pin a reference checkout and data/asset versions. Record active feature flags,
   default settings and graphics tiers. Distinguish shipped behavior, optional
   experiments in the pinned source, and proposals that have never been implemented.
2. Make a parity ledger with one row per observable feature, source owner, scenario,
   reference evidence, target stage and native/browser status. The inventory below
   seeds it; audit all `src/` modules, UI entry points and scenarios to close omissions.
3. Capture third-person walking and driving: Újezd, an Old Town crowd, the Resslova/
   Karlovo náměstí running route, bridge/underpass, transit, countryside and night/rain.
   Include cold startup, fast camera orbit and wall retraction. Keep first-person
   and overhead reference views too. Record state and counts with screenshots.
4. Record default and alternate handling, frame-step sequences, input timing, random
   choices and system order. Introduce test-only seeded randomness/recorded results
   where reference behavior is nondeterministic; do not claim reproducible replay yet.
5. Record CPU/frame time, cold start, data bytes and memory on the initial desktop.
   Obtain a browser baseline on the same machine. Select representative mobile and
   desktop devices for later acceptance; no invented performance claims.

**Exit:** the reference runs reproducibly enough to check the first slice; the full
inventory and remaining uncertainties are written down. Time-box this stage: a
complete screenshot archive of every feature is not a prerequisite for Stage 1.

### Stage 1 — engine and data foundation

1. Verify the current Rust toolchain, native linker/SDK and shared-core Wasm target;
   install only missing prerequisites. Pin the selected toolchain and compatible
   dependencies, commit `Cargo.lock`. Check current workspace progress before
   repeating setup performed after the original planning inspection.
2. Create the workspace, a winit window, wgpu initialization, resize/suspend handling,
   depth buffer, camera, coloured mesh pipeline and GPU validation/error reporting.
3. Load the existing Újezd index and one tile from a configurable local data directory.
   Decode JSON/gzip, terrain and IPR mesh data with format and size checks.
4. Add an asynchronous asset-source boundary with local-file and HTTP implementations;
   test one HTTP request so the native path is not designed around disk-only access.
5. Add structured logging, a compact frame/geometry counter and a capture command.
   Check native builds and shared-crate Wasm compilation in CI.
6. Define native capability profiles and isolate backend-dependent layouts. Record
   browser WebGL/XR questions for B1; their implementation is not a Stage 1 gate.

**Exit:** a real tile is visibly correct in position, scale, winding and height, with
terrain and buildings aligned; malformed files produce useful errors. Native window
resize/minimize works. This is the first visible result, not yet the playable MVP.

### Stage 2 — first playable native MVP

Build the smallest slice for a third-person walk and drive. This stage describes
the completed legacy-backed baseline; the later R1/R2 Rapier migration does not
retroactively change its evidence:

1. Load the bounded Újezd area (up to its 25 tiles initially), then construct terrain,
   road/pavement surface geometry and IPR buildings. Use recognizable source colours
   and simple daylight shading. A preloaded bounded area is acceptable at this stage.
2. Port one everyday car's reference handling, steering, braking, reverse and handbrake,
   and the relevant static collision/ground-sampling path. Preserve its tuning constants.
   Use the current car mesh or a reproducibly exported version of its procedural model.
3. Match the third-person chase camera, including orbit and wall retraction. Add
   basic on-foot movement with one existing avatar and idle/walk animation, and a
   simple enter/exit transition. Full door choreography and avatar detail stay in
   Stage 5. Add keyboard controls, pause, reset, speed readout and basic sound.
   Keep the overhead camera as a secondary view and geometry diagnostic.
4. Choose a repeatable street route with corners, a slope and tile boundaries. Include
   a wall collision. Use ground-level roads first; guard the playable boundary and do
   not route the MVP over bridge/tunnel/terrace logic it has not implemented.
5. Add scripted input and state output through the shared test API. Provide a native
   run command and a packaged development build with data-location instructions.

**Exit / MVP acceptance:** launch directly into TPV, walk, orbit the camera near a
wall, enter the car, accelerate, steer, brake, reverse, hit a wall, exit, reset,
pause and resume. Complete a ten-minute walk/drive without a crash or falling through
valid ground. Check camera collision, foreground avatar/car and street geometry
in TPV, then check readability at normal top-down zoom and surfaces at eye height.
Record remaining visual/handling differences and cold first-use stalls.

For the scripted slice, compare acceleration, braking distance, turning and ground
height against the reference at recorded time steps. Set tolerances from the
reference's repeatability before scoring the port. The provisional usability target
is smooth 60 Hz play on the initial development machine at 1080p; measure p95/p99
and stalls too. A sparse MVP is not evidence the complete port is faster.

**Explicitly later:** general city streaming, traffic/crowds, transit/jobs, full
first-person detail, advanced lighting/weather, all vehicles and final UI. These
remain mandatory for the complete port. Do not let them delay this first drive.

### Stage 3 — qualify native TPV performance

1. Profile the release native MVP on the first desktop target, on foot and driving.
   Record CPU simulation/extraction/encoding, GPU work where measurable, input
   response, raw frame intervals, cold loading and CPU/GPU memory.
2. Run cold and warm routes, camera orbit/retraction, resize and first encounters
   with available model variants. Correct frame-critical decode, pipeline or upload
   stalls before increasing content; record the MVP's remaining coverage limits.
3. Define native adapter profiles and a baseline direct/instanced path. Trial native
   features only for measured bottlenecks, checking total frame time, memory and
   preparation cost. No raw Vulkan/DX12/Metal renderer is planned.
4. Carry the provisional native 60 Hz/1080p target into later full-content stages.
   Record missing CPU/GPU headroom without cutting gameplay to make results green.

**Exit:** a reproducible native TPV baseline, actionable bottleneck report, capability
selection and verified frame diagnostics. This qualifies the MVP, not performance
of the complete city. Stage 4 proceeds independently of browser readiness.

### Checkpoint B1 — secondary browser MVP and compatibility

Schedule an early bounded portability check after Stage 2 when it does not displace
native-critical work. Keep the adapter and compatibility backlog explicit; browser
support is maintained work, not an assumption based on successful Wasm compilation.

1. Run the same Rust simulation, world reader and WGSL pipelines in an actual browser,
   using asynchronous device creation and fetch. Serve the same map and assets.
2. Attach the canvas to a minimal web shell; connect keyboard/pointer, resize/DPR,
   pause/visibility, audio activation and a small save/load round-trip.
3. Replay Stage 2's inputs on native and Wasm; compare simulation state, scenery
   counts and matched captures. Verify cold load and first input on real browser GPU
   adapters, not only headless software rendering.
4. Exercise a WebGL2 build of the same slice and identify required alternative
   shader/buffer paths. Prototype rendering a stereo scene to the supported WebXR
   presentation path, including entering and leaving a session on actual hardware.
5. Test release Wasm size, peak memory and startup timing; record basic mobile browser
   behavior. Preserve a last-working browser smoke scene and expand it at browser
   milestones. Track newer native features as pending web parity, with named adapters
   or fallbacks, rather than delaying their native delivery.

**B1 exit:** the MVP is playable in browser WebGPU with a working nonblocking host.
Fallback/XR feasibility is a separate report with an implementation route and estimated
remaining scope. If wgpu cannot present to a required legacy XR target, budget an
explicit custom WebGL/XR render adapter or a narrowly maintained wgpu integration;
do not pretend standard WebGL2 support solves XR interoperability. An unresolved
route blocks the claim of eventual 1:1 compatibility, not continued native work.

The old game can remain the public compatibility version during migration. Serving
it as a fallback does **not** count as finishing the Rust port of that capability.

### Stage 4 — correct, streamed Prague

Port the tile lifecycle: prioritized requests, decode/build jobs, cancellation,
bounded uploads, installation, visibility selection, retirement and reuse. Preserve
collision and graph availability independently of render visibility. Required ground
must be ready before the player enters it; optional detail may arrive progressively.

Bring over the full world builders: ground layers, road profiles, surveyed surfaces,
TINs, steps/retaining walls, bridge levels, underpasses, tunnels, stairs, passages,
IPR and OSM fallback buildings, roofs, landmarks, water, rails, wires, vegetation,
furniture, parked vehicles and signs. Port triangulation/clipping/geometry semantics
and validate holes and seams against the source, not only against flat test tiles.

Add countryside generation and its join to the city, PMTiles/range access, elevation,
geographic transforms and the existing arbitrary-location mode where enabled.
Any data preprocessing introduced must retain source attribution and versioning.

**Native full-city cache budgets.** Use the existing Graphics menu and presets.
Auto follows the accepted quality tier. Manual presets and Custom use the accepted
view distance, texture resolution, detail, shadows and population settings to
estimate the working set. Higher demand may use more available memory for visible
assets, prefetch and retention. Keep the hardware safety ceilings independent of
quality. In Custom, offer an optional streaming memory limit, defaulting to Auto.
A manual limit may lower the cache target but cannot override available headroom.

Sample available RAM at cache creation and refresh both ceilings when binding or
recovering the active GPU. Reassess targets after accepted settings changes and
on sustained memory pressure. On Windows,
use the smaller of available physical RAM and remaining commit. Reserve at least
2 GiB or one eighth of installed RAM, whichever is larger. Limit the remaining
pool to one third of installed RAM.

- Integrated or uncertain adapters share that pool, split 60% CPU and 40% GPU.
  Never add advertised shared GPU memory to RAM. For a confirmed discrete GPU,
  cap CPU use at the smaller of the pool and one quarter of installed RAM.
- Limit GPU use to the adapter's local budget less current usage, also capped by
  dedicated VRAM on discrete devices. From that amount reserve the larger of
  256 MiB and one quarter of the local budget. Floor subtractions at zero.
- If either probe is unavailable, cap CPU and GPU at 2,048 and 1,280 MiB
  respectively, retaining any tighter detected limits. Round down to whole MiB.
  Keep the 2 GiB ceiling on 32-bit targets. On 64-bit targets allow measured
  demand above 4 GiB once checked byte accounting, allocation and device limits,
  queue retirement and recovery have been verified across that boundary.

Treat per-tile allowances such as the 1 MiB tram geometry allowance as soft
targets. Charge excess against unused global capacity before allocating it.
Bound pathological inputs separately. Expensive projections may yield at a work
slice boundary and resume with their progress and charges intact. Preserve
timeouts, cancellation, ownership checks and complete geometry.

Record the inputs, targets, ceilings and charged bytes. On refresh distinguish
additional headroom from total capacity so current allocations count once.
Under pressure defer optional work and evict unused resources first. Apply both
limits together only when retained resources, fixed allocations and outstanding
queue leases fit. Verify Auto, manual presets and Custom on shared, discrete,
low-memory and unavailable-probe cases. Test large tiles, pressure and recovery.
Compare matched routes for frame times, streaming stalls, reloads and peak memory.

**Exit:** a long drive through new districts and repeated out-and-back routes has
continuous ground, correct collision layers and bounded cache growth. Test teleport
and cancellation during partial installation, cold/warm loading, missing/corrupt
tiles and recovery. Required tiles converge after movement stops. Compare bridges,
tunnels and retaining walls at both overhead and eye height.

### Stage 5 — player, vehicles and cameras

Port walking/running/jumping, footing, stairs, falls, health, interaction selection,
entry/exit/theft and passenger transitions. Keep Physical as the only handling mode.
Following R1, complete the later R2 Rapier driving migration: retain recognizable
control/vehicle character, per-view behavior, suspension/wheel presentation,
two-wheel balance/falls, rollover and gameplay damage while allowing a new physical
response. Bring across every road vehicle class, not only its model. Preserve
steering assistance intent and gamepad/touch semantics. The already-ported custom
vehicle solver is the interim baseline, not the final physics implementation.

Implement first person, third person, follow/heading-up and crash cameras; camera
collision, interiors, mirrors and photo mode. Import avatars, skinning and clips,
then movement/action blending, seating, gaze and view-dependent body presentation.
Keep the established overhead scale/readability and concentrate fine detail where
the street cameras show it.

**Exit:** entry/exit, handling, crash, walking and avatar scenarios pass through
ordinary interactions, including the Rapier driving/backend acceptance above.
The fixed-step simulation remains usable across render frame rates, with bounded
and documented physical differences from legacy. Compare animated subjects from
above and at eye height.

### Stage 6 — the living city

Port drive/walk graphs, pathfinding, lanes and spatial queries; traffic spawning,
parking, lights, crossings, queues, yielding and horns; pedestrians, crowds, tours,
waiting passengers, couriers and bags. Preserve off-screen simulation policy and
population densities rather than lowering them to reach a frame target.

Port police witnesses, wanted/search/chase behavior, PIT/roadblocks, foot pursuit,
arrest and custody. Add fire and spread, fire crews/cannons, ambulances, refuse
collection, towing and emergency interactions. Port knockable furniture, lamps,
signs, trees and shelter glass, debris and their collision/query consequences.
Use the Rapier foundation for new generic contacts/loose-body simulation; standing
and broken geometry must update the actual navigation/collision consumers. Preserve
logical off-screen traffic policy rather than making the entire city awake bodies.
Preserve the optional pistol and other developer-enabled interactions as recorded
in the reference ledger.

**Exit:** traffic/crowd and responder scenario groups pass, including interactions
between systems (siren yielding, blocked traffic, wrecks, arrest from a car, fallen
furniture avoidance). Match actor counts and route coverage in performance captures.

### Stage 7 — transport, activities and progression

Port trams, scheduled buses, metro, funicular, ferries, cruises and controllable boats,
helicopters and parachuting. Preserve schedules, tracks/routes, platforms/stops,
doors, boarding/alighting, passengers, fast waiting, takeovers and vehicle interiors.

Port taxis, shared bikes, wallet, tickets, inspectors/fines, rentals, jobs, mission
state machines, factions/reputation, markers, navigation and walking directions.
Keep the existing rules for time jumps, map travel, interrupted rides and saves;
do not invent persistence for activities the reference deliberately resets.

**Exit:** each transport can be used end-to-end through normal controls; time jumps
and edge cases pass; each implemented job can be accepted, completed, failed and
declined with matching money/reputation outcomes on native. Run equivalent browser
checks as those systems enter the secondary build; track any lag in the ledger.

### Stage 8 — finish presentation, audio and UI parity

Most work here starts alongside Stages 4–7. Keep an explicit material/effect ledger
mapping `src/webgpu.ts`, `src/webgpu/*` and remaining GLSL customizations to WGSL or
compatibility implementations. Port the visual math and inputs, not just diffuse
colours. Match colour spaces, tone mapping, fog, depth/blend conventions and ordering.

Complete facades, street relief, roofs, tree/grass/hedge detail, avatar batching and
clothing, vehicle finishes/wear, windows, water/reflections/wakes, sky/clouds,
weather, seasonal changes, precipitation cover, lamps/beacons, shadows, ambient
occlusion/cutaways, particles, postprocessing and all quality tiers. Warm and cache
pipelines by actual usage; no runtime TSL compilation is needed in the new renderer.

Complete procedural and recorded sound: engines, rolling surfaces, horns, impacts,
sirens, footsteps, transit, weather, ambience, radio and mixing. Share semantics and
mix parameters; measure loudness offline and test spatial/occlusion behavior in-game.

Match start/map screens, HUD, menus, dialogs/portraits, settings, help, English/Czech,
controller prompts, touch layout, minimap/navigation, photo export and accessibility.
Retain the browser's MapLibre integration where practical; the native host needs an
equivalent map/search flow (a bounded embedded web map is an acceptable platform
adapter if chosen and tested, not a substitute for the native game renderer).

**Native exit:** every native visual/audio/UI row has evidence at applicable tiers
and views, using the [integration-first verification policy](#execution-priority-30-november-playable-integration-first).
Faithful appearance and sound are required; cross-backend pixel identity and
universal sample-by-sample audio identity are not. Browser-only UI, touch and
presentation adaptations have separate browser acceptance. Capture top-down,
first and third person, day/night, wet/snow and seasons.
Do not label incomplete materials or fewer shadows as a performance improvement.

### Stage 9 — platform and product completeness

- **Persistence:** import existing save versions 1 and 2 and preserve slots, autosave,
  settings and character/radio preferences. Saves currently preserve player state,
  not a whole running city. Keep browser storage keys compatible on the same origin;
  offer explicit export/import for native or a different origin. Use atomic native
  file writes and handle quota, corrupt data and newer formats without data loss.
- **Web services:** retain weather, radio, geocoding/maps, feedback/screenshots,
  newsletter/Turnstile, telemetry preferences, update notices, credits and source
  availability. Native browser-only challenges may use a hosted form; verify that
  the player can complete the same action. Keep services and the Python pipeline
  outside the runtime rewrite unless a specific adapter change is necessary.
- **Browser compatibility track:** finish WebGL2 and XR work identified in B1, controller and
  headset input, haptics, mobile touch and accessibility. Preserve existing browser
  headset use; native OpenXR is an optional extension unless needed for a specified
  native headset target, not a substitute for browser VR.
- **Lifecycle:** handle device loss, suspend/resume, alt-tab, resize, audio interruption,
  network changes, permission denial and interrupted downloads without corrupt saves.
- **Distribution:** package Windows/macOS/Linux builds, data cache/download behavior,
  versioned assets and the browser Wasm shell. Native installer signing/update policy
  is a release decision; no silent installer or updater is required for the MVP.
  Integrate with existing hosting, CSP, Wasm MIME/caching and version publication.
- **CI:** native checks/tests and release builds; browser compilation and executed
  smoke/scenario tests; GPU validation and real-device sessions recorded separately.
  Report native and browser readiness in separate jobs/checklists. Native release
  gates cover native behavior and shared-data correctness; browser execution and
  compatibility gaps gate browser release. Keep shared-core portability regressions
  visible and fix accidental coupling rather than hiding failures.
  Run existing TypeScript/pipeline gates for any shared files changed during migration.

**Native exit:** candidates work on the native platform matrix, legacy saves are
usable, native services/input/lifecycle work and licences/credits are carried forward.
**Browser exit:** the browser matrix, web services, storage, fallback and VR have
their own device evidence. Browser failure does not block the native release;
untested platforms and remaining browser features stay explicitly listed.

### Stage 10 — parity audit and cutover

Audit the ledger against the final source revision. Run all relevant scenario groups,
matched visual/audio checks, save migration, offline/recovery and long-session tests.
Resolve or explicitly agree changes to every discrepancy; no silent scope reduction
to make the checklist green. Compare representative complete native scenes with the
pinned reference before native speed/memory claims. Repeat on the browser runtime
when it reaches that milestone; do not infer browser results from native performance.

Release native once its ledger and performance gates pass. A separate browser
preview follows its own readiness, sharing versioned map data. Promote the browser
build only after browser acceptance; retain a rollback artifact and
protect save compatibility. Retire TypeScript gameplay/rendering only after every
required capability works in the Rust runtime. Browser host glue, Python tooling
and independently useful web services can remain in their existing languages.

**Native exit:** native ledger complete, data/save compatibility and packaging proven.
**Overall exit:** browser parity also complete, browser deployment/rollback verified
and maintenance ownership documented. Native release does not imply browser completion.

## Parallel implementation after Stage 4

Stages 5–9 contain substantial independent work. Use worktrees per cohesive subsystem
or deliverable, not one long-lived worktree per numbered stage. Stage 8's materials,
audio and UI need not wait for all Stage 7 gameplay; Stage 9's save readers and
packaging checks need not wait for complete graphics. Stage 10's fixture collection
and test adapters can begin early, but final integrated acceptance remains a gate.

This is an execution proposal, not authorization to launch workers or create
worktrees automatically. No worktrees were created for this review.

### First establish a small common foundation

The inspected Rust code already separates `sop-core`, `sop-world`, `sop-render` and
host crates. `play::Ground` is a usable query boundary, including terrain/level
sampling and revisions. However, `sop-core/src/play.rs` still combines player flow,
view state and chase-camera code, while `sop-native/src/main.rs` wires the running
game. Current world/render changes are also in progress. Crate separation alone
does not establish that every subsystem interface is ready for parallel porting.

Before starting dependent feature branches, land the smallest shared contracts
needed by their first slices, with real call sites and fixtures:

| Contract | What must be agreed | Unblocks |
| --- | --- | --- |
| Actor identity and state | Stable IDs, transforms, velocity, ground level, lifetime and ownership; distinguish actor state from render instances | Crowds, traffic, passengers, rendering, saves |
| World queries | Collision/support queries, readiness and tile/graph revision; no references into retired tiles | Player handling, navigation, traffic, furniture |
| Commands and events | Input/interaction commands; collision, damage, boarding, crime and job outcomes as needed; ordering, timestamps and ownership | Audio, UI, economy, police, transit |
| Render extraction | Actor/model IDs, pose/action inputs, material parameters and bounds; renderer owns GPU resources | Avatar/model work independently of gameplay |
| Clock and replay | Simulation time, controlled randomness, reference-step replay and inspection commands | Transit schedules, AI, parity tests |
| Persistence/UI projection | Versioned save data and read-only UI state; commands for mutations | Save migration, HUD, settings, menus |

Define these incrementally for the next two or three slices. Do not spend a whole
stage building a universal event bus or entity framework. In particular, events
must have explicit ordering and delivery semantics that preserve the source game;
adding asynchronous delivery everywhere would change gameplay.

### Worktree lanes and genuine dependencies

The branch names and module scopes below are proposed ownership, not existing APIs.
New feature modules can stay inside current crates; extra crates are optional.

| Lane / proposed branch | Work that can proceed independently | Required foundation | Completion evidence |
| --- | --- | --- | --- |
| Player/vehicles — `codex/rust-player-vehicles` | Stage 5 handling, walking, interaction, entry/exit and cameras; owns the player state machine | World query contract and the MVP; stable ground/level semantics for route tests | Handling, doors, falls, camera collision and entry-order scenarios |
| Presentation — `codex/rust-presentation` | Stage 5 avatar/animation rendering plus Stage 8 material families, lighting and effects, one slice at a time | Render extraction and shader/binding ownership; fixture actors/poses | Matched TPV captures, lifecycle tests and native timings |
| Audio — `codex/rust-audio` | Stage 8 mixer, procedural sounds, spatialization and event mapping | Sound-relevant event/state fields and recorded traces | Offline mix/loudness checks plus actual in-game events and pause/resume |
| Persistence/UI — `codex/rust-save-ui` | Stage 9 v1/v2 save migration/storage; Stage 8 HUD/settings/localization | Save schema and UI command/view-model boundary | Old-save fixtures, storage errors and integrated UI/save flows |
| Navigation/traffic/crowds — `codex/rust-city-agents` | Stage 6 graph readers, routing, signals and actor scheduling, followed by traffic and pedestrians | Stable actor IDs, world revisions and a controlled vehicle/walker interface | Graph/query fixtures, seeded traces, queues/yielding and population checks |
| Transit — `codex/rust-transit` | Stage 7 timetable parsing and clock logic can start early; movement, boarding and passengers follow later | Clock for early slices; graph/vehicle and interaction/passenger contracts for integration | Schedule/time-jump fixtures, then full boarding/ride/exit scenarios |
| Activities — `codex/rust-activities` | Stage 7 wallet, fares, faction state and mission rules using recorded events | Clock, save fields and outcome events; actual transport/responders for final scenarios | Exact money/reputation outcomes, then normal accept/complete/fail flows |
| Response/destruction — `codex/rust-response` | Stage 6 police, fire/ambulance and loose-object behavior, delivered as separate slices | Traffic/walking/damage/crime contracts; player transitions for arrest; world mutation for debris | Pursuit/arrest, responder access, fire and collision-aftermath scenarios |

Audio and persistence are particularly good early lanes. Transit schedule and
economy logic can use recorded fixtures before traffic is finished, but those tests
do not establish a working ride, job or arrest. Never count an unconnected subsystem
as complete merely because it passes its own fixture tests.

### Recommended concurrency and merge order

Start with **three feature worktrees plus one integration owner**, not all eight
lanes at once. This is a practical limit on shared-interface churn and integration
attention, not a claim that additional developers cannot help.

1. **First wave:** player/vehicles, presentation, and audio. If sound event semantics
   are still unsettled, use save migration as the third lane first. The integration
   owner lands minimal shared contracts, maintains app wiring and admits small slices.
2. **Second wave:** as player/world contracts settle, start navigation/traffic/crowds;
   keep one presentation lane and one audio/persistence/UI lane active. Pure timetable
   and economy fixtures can replace a completed lane without waiting for every car
   class or finished shader.
3. **Third wave:** transit, activities and responders can separate once the movement,
   boarding and event contracts they consume are integrated. Police arrest must use
   the established player entry/exit state machine; bus movement must consume the
   vehicle controller rather than implement a conflicting copy.
4. **Every wave:** integrate a visible end-to-end slice as soon as it is ready. Keep
   release packaging and relevant regression checks current. Stage 10 validates the
   combined game; it is not the first time these branches meet.

Apply the [integration-first verification policy](#execution-priority-30-november-playable-integration-first)
to each lane. Progress updates should lead with newly working behavior in the
integrated build and the next missing player-facing capability. Fixture counts
and diagnostic precision are supporting evidence, not substitutes for that progress.

Keep application update order, entity ownership, world mutation and renderer pass/
binding layouts under one explicit owner each. Initially the integration owner
coordinates `sop-native/src/main.rs`, app wiring, shared module exports, Cargo
manifests and dependency/lockfile changes. The presentation owner controls the
renderer. Other lanes propose small changes to these shared files rather than
independently redesigning them. Split mixed modules only where the next slice needs it.

### Worktree and integration rules

- Start from a named, tested integration commit. Worktrees do not inherit uncommitted
  files: commit the intended foundation deliberately, without sweeping unrelated
  active work into it. Give every branch its own small scope, owned files, prerequisite
  commits, demo command and acceptance checks.
- Land shared-contract changes first, then update dependent branches to that commit.
  Keep feature branches short and merge complete slices frequently. Do not pass
  ad-hoc copies of evolving interfaces between worktrees.
- Give each worktree its own Cargo target directory, generated assets, save/cache
  sandbox and capture paths. Share installed toolchains/download caches if configured,
  but do not run concurrent installs or overwrite a shared executable under test.
  `scripts/rust.ps1` looks for `.local-rust` relative to its checkout, so verify
  toolchain access in each worktree instead of assuming setup is inherited.
- Reuse map data read-only through a deliberate link or data path. Do not rebuild
  or replace the shared map underneath another branch. The existing worktree setup
  script helps with data links and separate Vite ports, but is not a complete Rust
  toolchain, artifact-directory or save-isolation setup.
- Run CPU fixture/unit work independently. Serialize GPU scene checks and performance
  runs on each device, using the project game lock where the runner supports it and
  verifying native launches are covered. Pause competing builds for performance
  captures too. Separate worktrees do not isolate CPU/GPU contention.
- For each merge, check the affected feature and its cross-system boundary. Examples:
  changed boarding tests player entry and transit; changed collisions test driving
  and knockable objects; changed extraction tests avatars and shadow visibility.
  Recheck native TPV on the integrated build before claiming combined performance.
- Fixtures and fake event sources unblock development only. Milestone acceptance
  requires real commands through the integrated game, with native parity/performance
  evidence. Browser adapter work remains a secondary lane and cannot consume a
  native-critical slot by default.

This schedule preserves the native-first priorities while overlapping much of
Stages 5, 8 and 9, and preparing independent portions of Stage 7 before Stage 6 is
complete. Interacting gameplay still follows its actual dependency graph.

## Initial feature inventory

These are groups, not a declaration that every behavior has already been audited.
Stage 0 expands them into individually testable rows. Each row will track native,
browser WebGPU, compatibility mode and applicable graphics/camera tiers separately.

| Group | Reference starting points | Main completion stage |
| --- | --- | --- |
| Startup, retry, loading, graphics tiers, updates | `main.ts`, `startup.ts`, `renderer.ts`, `graphics.ts`, `loadProgress.ts`, `modelWarmup.ts`, `update.ts` | 1–3, 9 |
| Data and streaming | `data.ts`, `contracts.ts`, `tileBinary.ts`, `tiles.ts`, `tileWorker.ts`, `tileWorkers.ts` | 4 |
| Terrain and road topology | `terrain.ts`, `tin.ts`, `ground.ts`, `roadProfiles.ts`, `roadLevels.ts`, `stepEdges.ts`, `src/map/*` | 4 |
| Buildings/landmarks/countryside | `facades.ts`, `customLandmark.ts`, `src/map/buildings.ts`, `countryside*.ts`, `castleHorizon.ts` | 4, 8 |
| Static world and vegetation | `furniture*.ts`, `mappedFurniture.ts`, `trees.ts`, `wires.ts`, `signs.ts`, street detail modules | 4, 8 |
| Car simulation and collisions | `car.ts`, `streetHandling.ts`, `physicalHandling.ts`, `driveTune.ts`, `rollover.ts`, `twoWheel.ts` | 2, 5 |
| On-foot player and interaction | `people.ts`, `playerFooting.ts`, `getin.ts`, `driverExit.ts`, `guns.ts`, `pistol.ts` | 5–6 |
| Cameras, avatars and interiors | `streetView.ts`, `followCamera.ts`, `figures.ts`, `rocketbox*.ts`, `lifesize.ts`, cabin modules, `photo.ts` | 5, 8 |
| Traffic, crowds, parking, signals | `network.ts`, `pathfinding.ts`, `traffic.ts`, `parking*.ts`, `signals.ts`, `streetCrowd.ts`, `tours.ts` | 6 |
| Police, emergency and damage | `police.ts`, `arrest.ts`, `fire.ts`, `brigade.ts`, `ambulance.ts`, `refuse.ts`, `looseFurniture.ts`, fall/knock modules | 6 |
| Public transport and passengers | `trams.ts`, `tramdrive.ts`, `buses.ts`, `busPilot.ts`, `metro.ts`, `funicular.ts`, `ferries.ts`, `passengers.ts` | 7 |
| Boats and flight | `boats.ts`, `river*.ts`, `swanBoat.ts`, `helicopter.ts`, `parachute.ts` | 7 |
| Economy and activities | `taxi.ts`, `money.ts`, `inspector.ts`, `bikeshare.ts`, `missions.ts`, `jobs.ts`, `factions.ts`, `bags.ts` | 7 |
| Time, seasons, weather and wildlife | `clock.ts`, `season.ts`, `weather.ts`, `liveweather.ts`, `sky.ts`, `birds.ts`, `streetBirds.ts` | 6–8 |
| Materials, lighting and effects | `webgpu.ts`, `src/webgpu/*`, `shading.ts`, `lamps.ts`, `mirror.ts`, `probe.ts`, `post.ts`, `occlusion.ts` | 4–8 |
| Audio and radio | `audio.ts`, `soundmix.ts`, `crashsound.ts`, `radio.ts`, `radio-preferences.ts` | 2–3, 8–9 |
| Inputs, UI, maps and localization | `touch.ts`, `gamepad.ts`, `haptics.ts`, `i18n.ts`, `cs.ts`, `settings.ts`, `startscreen.ts`, `startmap.ts`, `minimap.ts`, `satnav.ts` | 3, 5, 8–9 |
| Persistence and online services | `save.ts`, `characters.ts`, `feedback.ts`, `newsletter.ts`, `telemetry.ts`, `credits.ts`, `install.ts` | 3, 9 |
| VR and compatibility | `vr.ts`, `renderer.ts`, WebGL customizations and tier-specific paths | 1/3 proof, 9 completion |
| Developer tools and reproducibility | `testkit.ts`, `dev.ts`, `scenarios/*`, `scripts/scene.mjs`, `scripts/bench.mjs` | 0 onward |

Paths in this table are relative to `src/` unless explicitly prefixed. Generated
assets and small source modules must also be assigned in the full ledger; omission
from this overview is not permission to drop a feature.

## How parity will be verified

Use the existing [scene-testing skill](../.agents/skills/scene-testing/SKILL.md)
and [performance skill](../.agents/skills/performance/SKILL.md) for the reference.
Native requires a new adapter, not a claim that today's Chrome runner already tests
Rust. The current TypeScript scenarios can keep their driver where practical and
send typed commands to either runtime; scenarios that access private JS objects
need equivalent explicit test commands. Assertions remain independent of renderer.

| Layer | Evidence |
| --- | --- |
| Data | Small golden fixtures for real tiles, height queries, normals, graph connectivity, material IDs and malformed input |
| Simulation | Controlled initial state/RNG/clock/input; legacy traces retained as references. Rapier uses its fixed-step baseline and intended physical tolerances, with strong gameplay event/order/outcome assertions |
| Interaction | Drive, walk, board, pay, finish/fail a job and recover through ordinary controls, not only direct test setters |
| Rendering | Matched camera/world/time/weather/tier and object counts; faithful appearance in TPV, normal overhead zoom and pedestrian/first-person views; small backend numerical differences allowed |
| Audio | Event/parameter traces and offline loudness measurements; in-game spatial, pause and activation checks |
| Persistence | Old-save fixtures, upgrades, round-trip, wrong-area/corrupt/newer-save and storage-failure cases |
| Loading | Cold/warm, retries, cancellation, teleport and missing data; required tiles visible and collidable before use |
| Performance | Release builds, matched work, raw frame intervals, CPU breakdown, p50/p95/p99/worst, startup/bytes and retained memory |

Long chaotic simulations need bounded behavior/outcome checks rather than exact
floating-point trajectories. Seeded randomness alone does not make asynchronous
arrival or hash-map iteration deterministic: stabilize ordering and job installation
in replay tests. Set and document tolerances before running candidate comparisons.
Use the [integration-first verification policy](#execution-priority-30-november-playable-integration-first)
when deciding which checks block a feature. Existing stricter diagnostic failures
stay recorded; they do not override the revised player-visible acceptance criteria.

Measure one actively rendering game at a time. Compare both run orders, verify
unchanged-baseline noise when differences are small, and retain genuine stalls.
Test warm tile reuse separately from exploration into new districts. GPU timer
queries are optional diagnostics, not a universal measurement assumption.

Keep local captures/traces in `docs/evidence/` or `screenshots/`, uncommitted as
required by AGENTS.md. Commit compact reproducible fixtures and assertions where
appropriate, plus summaries identifying reference and candidate revisions.

## Keeping the early MVP early

The critical path is **toolchain/window → real tile → bounded streets → TPV camera,
one car and basic avatar → collision/sound → playable build → native TPV profiling →
streaming/full content**. B1 checks the browser slice separately after the MVP;
it is not a gate before city-wide streaming or native renderer improvements.

Stage 1 and Stage 2 should each be split into small runnable changes. In order:

1. `rust/` workspace, native window, GPU validation, Wasm compile check.
2. Map readers and one real tile with a diagnostic camera.
3. Újezd ground/road surfaces and bounded loading.
4. Player car and basic walking avatar, reference controls, TPV camera and collisions.
5. Basic sound, pause/reset, route replay and the first packaged MVP.
6. Native TPV performance qualification, then streamed native world development.

Secondary checkpoint: run that MVP in the browser and record compatibility work,
without interrupting the native critical path.

No full-city rebuild, editor, new asset format, full ECS, replacement physics engine
or polished menu is on this critical path. Correct geometry and a car that actually
drives are. If a dependency blocks a slice, record it and reduce presentation scope
instead of starting an unrelated large subsystem.

This describes the already-delivered first MVP, not a permanent ban on replacing
physics. The user-authorized R1/R2 Rapier migration follows that baseline and is
part of complete native delivery, including the later driving migration.

Treat the complete port as a multi-month project for one developer, not a few days
of translation; that is a planning assumption, not a delivery estimate. Put a
calendar estimate on the MVP after Stage 1 has established build/toolchain and data
costs. Re-estimate native delivery after Stage 3 and browser delivery after B1,
using separate schedules and readiness evidence.
Until then, the stage exits and first playable build are the useful commitments.

## Principal risks and responses

| Risk | Response |
| --- | --- |
| Three.js quietly supplies more than drawing | Inventory skinning, asset decoding, shader behavior, tone mapping, shadows, culling, resource lifetime and XR before marking replacements complete |
| Rust native succeeds but Wasm needs a redesign | Check shared-core compilation from Stage 1; execute B1 early when feasible; isolate native paths and track web alternatives without blocking native milestones |
| WebGL2 or WebXR cannot use the chosen render path | Early device spike; reserve an explicit compatibility backend/integration; keep 1:1 status open until proven |
| Rapier migration changes driving or breaks gameplay | Use the explicit R1/R2 lane; tune/qualify real routes and representative classes, retain one authority per body, preserve rules/saves and distinguish new physics acceptance from historical legacy traces |
| A simple height grid loses real Prague topology | Bound the MVP route, then port labels, levels, TINs, road profiles and step semantics before full-city claims |
| Faster demo merely draws less | Match actor/geometry/effect counts and screenshots before comparing timings |
| Work disappears into engine infrastructure | Accept runnable slices; add abstractions only to serve the next feature |
| Reference keeps changing | Pin a baseline and maintain a change ledger; reconcile before release |
| Data download or cache dominates native startup | Reuse versioned remote data, stream/cache boundedly, distinguish installed assets from optional map download |
| Browser UI/services need JS | Keep narrow platform adapters; Rust owns gameplay, adapters preserve the existing experience |

## External references checked for this plan

Renderer/platform references checked 29 November 2026; Rapier references checked
1 December 2026. Pin/recheck library versions and features when their adapters land.

- [wgpu project and native backends](https://github.com/gfx-rs/wgpu).
- [wgpu browser, WebGL2 and Wasm setup](https://wgpu.rs/doc/wgpu/documentation/platforms/web/index.html).
- [winit event loop](https://docs.rs/winit/latest/winit/) and [web canvas integration](https://docs.rs/winit/latest/winit/platform/web/index.html).
- [wasm-bindgen threaded Wasm constraints](https://wasm-bindgen.github.io/wasm-bindgen/examples/raytrace.html).
- [WebXR WebGPU binding explainer](https://github.com/immersive-web/WebXR-WebGPU-Binding/blob/main/explainer.md)
  and [Immersive Web's WebGPU XR samples](https://immersive-web.github.io/webxr-samples/webgpu/).

- [Rapier Rust vehicle controller](https://rapier.rs/docs/user_guides/rust/vehicle_controller/).
- [Rapier Rust colliders](https://rapier.rs/docs/user_guides/rust/colliders/).
- [Rapier Rust controllers](https://rapier.rs/docs/user_guides/rust/character_controller/).
- [Rapier determinism requirements](https://rapier.rs/docs/user_guides/rust/determinism/).

These establish available interfaces, not tested support on the game's target devices.
