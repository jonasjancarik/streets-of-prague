# Rust engine architecture: third-person first

Design proposal, 29 November 2026. Companion to
[port plan 042](../plans/042-rust-engine-port.md). This describes the intended engine,
not the capabilities of the current prototype. No new benchmarks were run here.
Historical measurements identify priorities, not the port's predicted frame rate.

**Physics direction, 1 December:** Rapier is the chosen native physics foundation,
with streamed collision/loose bodies first and migration of driving to Rapier later.
The existing custom vehicle solver remains an interim working baseline. Physical
stays the only handling mode. See the [R1/R2 decision and acceptance](../plans/042-rust-engine-port.md#physics-decision-1-december-rapier-foundation-driving-later);
this documentation does not claim Rapier is already implemented or measured.

**Native third-person view (TPV) performance is the primary target**, walking and
driving, using Rust and wgpu. Browser WebAssembly/WebGPU remains a secondary target
with its own readiness and release gates. First person and overhead remain parity
targets; existing browser VR stays in the browser compatibility backlog. Native
milestones and release do not wait for browser parity.

## Target priority and shared architecture

Keep wgpu for native and browser rendering. Optimize native frame pacing, input
response, streaming and full-content TPV first. The shared simulation, source data,
save formats and material semantics serve both hosts; execution paths, GPU layouts,
worker scheduling and resource budgets may differ.

- Windows leads initial measurement; macOS and Linux remain native targets with
  their own adapter profiles. Native does not mean one assumed GPU feature set.
- A measured native improvement may use native-only wgpu capabilities and ship
  before its browser equivalent. Record the alternative web implementation and
  outstanding checks; do not constrain native to the browser's lowest common limits.
- Execution sequence, 8 December: finish the full required native milestone before
  browser-specific implementation, scenarios, device runs, packaging or production
  builds resume. This supersedes overlapping B1 scheduling; all browser features
  and gates remain required afterward. Preserve existing browser work and failed
  receipts. Only inexpensive, nonblocking Wasm compilation checks of changed
  shared contracts continue where warranted.
- Browser WebGPU leads web work; WebGL2 and WebXR compatibility are separate browser
  completion requirements. Their limits do not determine native material layouts
  or delay native release. They remain unfinished until validated, not silently dropped.
- A native optimization still needs native before/after evidence. Cross-target
  comparisons use the same machine and matched content where possible. A phone
  browser result is a diagnostic clue, not a prediction of native desktop gains.

No direct Vulkan/DX12/Metal renderer replacement is planned. Browser-specific work
can lag, but interfaces and an explicit compatibility ledger keep its future support
concrete. Native completion and overall cross-platform completion are separate claims.

## Recommended architecture

Build a data-oriented simulation and a retained, spatially partitioned **forward
renderer**. Start with CPU visibility and compact direct/instanced draws. Add a
selective building depth pass, bounded material families, batched skeletal
characters, adaptive ground geometry and preparation before assets enter view.
Separate world residency, simulation relevance and render visibility.

The priority is smooth traversal of detailed streets: turning a corner, running
into a crowd, meeting a tram and changing weather. A fast stationary frame with
everything already loaded is not enough. GPU-driven drawing is a possible later
execution path, not a prerequisite for the engine.

## Evidence behind the choices

Sources: [performance log](performance-log.md),
[007–012 findings](optimisation-findings-007-012.md),
[GPU drawing experiment](gpu-driven-drawing-plan.md) and
[occlusion work](occlusion-culling.md). Dates identify log sections.

| Observation | Scope and limitation | Engine decision |
| --- | --- | --- |
| 27 Nov: RTX 5060 Ti TPV spent 15.4–15.8 ms/frame in JS, 8.4–8.6 ms rendering, around 460 draws. Binding/update/encoding dominated render CPU work. | Earlier High 2× revision; subsequent optimizations improved it. | Retain draw metadata/bindings; avoid per-object callbacks and repeated scene walks. |
| 29 Nov: avatar batching improved Pixel 5 High 11.8 → 12.4 FPS with nearly identical triangles. | 5% in that case; desktop results depended on tier, throttling and shadow cadence. | Shared geometry and pose palettes, instance colours, deliberate shadow batches. |
| 23 Nov: adaptive ground reduced square geometry 4.46 M → 0.89 M triangles, frame 55.1 → 40.2 ms on Pixel 5. | 27% there, 7–7.6% in two other scenes; more worker build time. Already enabled in the reference. | Port adaptive ground as baseline, build/cache it away from the frame loop. |
| 23 Nov: merging unlit ground layers with the same triangles did not improve frame time. | One phone scene; merging calls did not remove geometry or coverage. | Reduce vertices and covered surfaces, not just draw counts. |
| 22 Nov: median 87% of draws hidden across 24 eye-height views; ideal hidden-draw removal saved 25% of a Pixel 5 frame. | Static upper bound, not TPV measurement or realistic culler gain. Current culler already recovers part. | Spatially local pages and conservative occlusion; establish TPV-specific baselines. |
| 23 Nov: building GPU pool initially made Pixel 5 frames 33% slower; compact visible calls recovered much of the loss. | About 1,100 tiny indirect calls; later results largely matched the CPU culler. | No mandatory indirect command per tiny piece; make portable submission inexpensive first. |
| 29 Nov: combined avatar/depth work improved Pixel 5 High 11.7 → 13.1 FPS. | Combined result, not a 12.1% isolated depth gain; depth adds triangles. | Selective opaque-building depth with a per-backend/tier off switch and measurements. |
| 27–29 Nov: street first use caused shader and texture stalls; one running route paused up to 850 ms. | Warm controls were also smooth; no proof one fix cures every cold stall. | Explicit decode/upload/pipeline readiness and predictive preparation. |
| 28 Nov: seven rain-mist sheets cost about 9 ms on Pixel 5; three thicker sheets improved that test by 9%. | Measured visual tradeoff, not all weather/views. | Budget transparent screen coverage and avoid repeated almost-full-screen effects. |
| 28 Nov: uniform-disabled Ultra lamp-shadow code made Medium startup unusable on Pixel 5. | Tier-specific compilation fixed that startup issue. | Bound structural shader variants; a uniform-off feature is not always cheap to compile. |
| 007–012: fewer builds/scans often did not prove faster frames; an incremental collision index regressed desktop mean 3.5%. | Separate historical experiments; benefits cannot be summed. | Measure bookkeeping and preparation costs as well as avoided work. |

Rust helps remove part of CPU overhead. It does not remove geometry, texture
bandwidth, transparency or driver compilation. Several successful optimizations
above are already in the reference and must survive the port.

## Ownership and frame flow

```mermaid
flowchart LR
    Input[Input and time] --> Sim[Simulation]
    Jobs[Fetch / decode / build jobs] --> Install[Budgeted installation]
    Install --> World[Resident world and collision data]
    World --> Sim
    World --> Extract[Render extraction]
    Sim --> Extract
    Camera[TPV eye and movement prediction] --> Requests[Streaming priorities]
    Requests --> Jobs
    Camera --> Visibility[Per-view visibility and LOD]
    Extract --> Visibility
    Visibility --> Draws[Spatial and material draw packets]
    Draws --> Render[Explicit passes and presentation]
```

One application owner commits world changes at defined points. Jobs read immutable
inputs and return owned results tagged with tile/asset generations. They never mutate
live GPU resources or gameplay collections. Superseded jobs cannot install stale
geometry, collision data or graph links.

Use typed entity IDs and dense arrays for hot simulation systems. Renderer handles
are separate generational mesh/material/instance/pose IDs. Hierarchies remain useful
for skeletons and articulated vehicles; the entire city should not be an object
graph that every pass traverses and updates.

Extraction reuses buffers and emits changed records. Static geometry/transforms stay
resident. Dynamic instances group by compatible mesh/material and spatial page.
Maintain separate lists for colour, shadows and reflections: camera-hidden objects
can still cast a visible shadow or appear in a mirror.

Start with simulation and rendering coordinated on one thread; parallelize asset
and world preparation first. A simulation thread needs measured benefit and an
input/snapshot latency design. Core algorithms stay independently schedulable;
native worker pools and file/cache paths do not wait for browser worker support.
The browser host supplies its own cooperative/message-based scheduler.

### Physics ownership and streamed readiness

Rapier owns rigid-body motion/contact response for bodies admitted to its adapter;
gameplay owns their stable IDs, controls/AI intent, interaction, damage rules,
animation and persistence. R1 introduces bounded, generation-owned real-world
colliders and loose bodies. R2 later migrates driving, beginning with a real Hatch
route and then heavy/two-wheel vehicles and every admitted road-vehicle class.
Use one movement/contact authority per body, including during transition. A
temporary legacy-driven proxy is not simultaneous authority for a Rapier-driven car.

Physics chunks may differ from download tiles and render chunks. Cook colliders
from actual collision/support surfaces, including bridge/tunnel layers; do not
substitute render LOD or a single flat/height-only ground for layered geometry.
Install and retire at explicit physics boundaries. Required colliders must arrive
before actors enter them and stay owned while resident bodies need them, including
sleeping/parked actors. Renderer recovery must preserve CPU physics and gameplay.
Keep preparation, collider/body counts and memory bounded independently of GPU
resources. Preserve geospatial precision through an explicit physics-space mapping.

Use a fixed physics step with interpolation and explicit input/gameplay/event
phases. Route-based distant actors need not be awake rigid bodies. Keep source
saves at the logical game-state boundary and reconstruct admitted physics owners
on load. New physical trajectories and vehicle tuning are intentional scope changes;
content, gameplay rules, money, actor ownership and compatibility remain required.
Qualify actual routes, contacts, streaming and lifecycle before changing the default;
no performance gain or browser readiness follows from adopting the dependency.

## Render passes and materials

The initial renderer is forward, with the existing sun, ambient/sky terms, light
maps and limited close lights. Logs do not identify hundreds of local lights as
the leading cost, so a deferred G-buffer or clustered-lighting rewrite has no early
priority. This is an architectural inference, not a forward/deferred benchmark.

Start with a small fixed pass graph with explicit inputs, outputs and resource
versions. Do not build a general render-graph framework before the game:

1. Bounded uploads, frame/view constants and pose palettes.
2. Scheduled shadow, light-map and reflection work, each with its own visibility.
3. Selective depth for opaque buildings/landmarks, using identical transforms to
   colour. Exclude cutaways/discards until depth implements the same holes; avoid
   unsafe occluder boxes and indiscriminate foliage/ground depth draws.
4. Opaque colour, coarse front-to-back then pipeline/material grouping. Ground
   benefits from the building depth result.
5. Masked surfaces and sorted transparency: hair/foliage, glass, water and effects
   have explicit policies, rather than batching away their ordering requirements.
6. Tier-appropriate postprocessing, tone mapping and full-resolution UI.

Depth prepass is selectable: measure total cost in lanes, squares, woods and overhead
on each backend. Avoid unnecessary depth store/reload where passes can share an
attachment. Do not assume desktop and tile-based GPUs benefit equally.

Track formats/sample counts and attachment lifetime. Sampled depth needs a valid
representation for the current MSAA path; it cannot simply be treated as ordinary
single-sample depth. Resize/tier switches prepare compatible targets before an
atomic swap and retire old resources safely after submitted use.

Use bounded shader families: terrain, buildings, vehicles, skinned people,
vegetation, water and effects. Material IDs select textures/parameters. A new tile,
car paint or coat colour must not generate a pipeline.

Start with four binding groups: view/pass constants; material textures/parameters;
world-page data; instance/pose data. Final layouts fit each selected native profile.
Native resource arrays/buffer tables may differ from browser layouts when measured
beneficial. The web path maps the same material/instance semantics to supported
buffers, bounded uniforms, vertex data or textures. Do not build a universal layout
that sacrifices native performance merely to accommodate WebGL2.

Pipeline keys include actual vertex/skin layout, shader family, pass, target formats,
MSAA, blend/depth/cull state and structural features. Numerical time/weather/colour
parameters remain data. Heavy features such as close lamp shadows get limited
variants only where needed. Count and cap variant growth.

Retain bind groups, allocations and draw metadata. Combine dirty uploads without
losing previous pending writes. Use distinct/ring-buffer parameter ranges for
queued views so later writes cannot change the constants intended for earlier draws.

Direct/instanced draws are the initial implementation and comparison baseline,
not a permanent ceiling on native submission. Test render bundles for stable opaque chunks
with compatible layouts: they can reduce encoding, but not GPU geometry. Large
bundles can defeat culling; count rebuilds and retained resources before adopting them.

## Spatial organization and TPV visibility

The source's 250 m tiles are **download units**, not mandatory render/culling units.
Build smaller spatial chunks with conservative bounds, material ranges and geometry
error. Measure 32 m and 64 m starting candidates rather than declaring a universal
cell size. Keep large landmarks separately bounded; avoid one draw per tiny patch.

Trees, furniture, parked cars and crowds use local instance pages, so one hidden
block can disappear without retaining a city-wide batch or hiding visible instances.
Dynamic actors use compact visible lists; stable page membership limits repacking.

Cull in order: range/relevance, frustum, conservative building occlusion, projected
LOD, then compact draws. Port the current conservative culler first with native-friendly
arrays and bounded work. Results carry world version and camera validity region.
Stale/uncertain results mean visible; no waiting for a worker or GPU readback.

**Use the TPV eye, not the player's position.** The camera orbits, lifts, retracts
against walls and moves around corners separately from the player. Teleport, rapid
orbit and departure from a validity region invalidate old occlusion. Keep coarse
surroundings ready for disocclusion. Passage openings and roof gaps must remain open.

LOD combines projected size, geometric error and semantic priority. Player, occupied
vehicle, interaction target and nearby responders retain detail. Transitions use
hysteresis and an already-ready coarse representation. Render LOD does not simplify
collision, traffic rules or remove nearby interacting people.

Later, a GPU depth hierarchy/culling path may help if profiling identifies CPU
visibility/submission as a bottleneck. Require conservative bounds, disocclusion
handling, compact outputs and no synchronous readback. Avoid thousands of empty
indirect commands. Native multi-draw and browser submission are different capabilities
and must earn their performance claims independently. A successful native culling/
submission path can ship while the browser retains CPU culling and direct draws.
Keep scene IDs, bounds and material meaning shared rather than forking gameplay.

## Ground representation

Retain error-controlled tessellation, surveyed steps, TINs, road profiles and bridge
levels from the beginning. Share border splitting rules and indexed geometry where
possible. Keep collision sampling independent of render LOD. Close-road shape has
priority over reducing distant detail.

Where layers merely decide which surface wins, a later CPU builder can resolve
coverage into non-overlapping regions/material IDs. Preserve true stacked surfaces,
paint/decals and transparent overlays. First port current geometry as the oracle;
compare any coverage-resolved version for masks, holes and seams. Combining draws
without removing vertices/overdraw is not sufficient.

Share material tables and bounded texture atlases/arrays. Bake large-scale static
variation into tile textures; keep wetness, snow, lighting and view-dependent effects
live. Fade close paving/kerb relief by projected detail with correct derivative use.
Avoid one universal ground shader evaluating every material at every pixel.

Track mesh-build time, bytes, vertices, screen coverage and shading separately.
Cache adaptive geometry by map/builder/material version and error settings; do not
retessellate everything on camera movement. Baking must account for download growth.

## Characters and simulation

TPV makes the player's avatar a persistent foreground asset. Reserve its geometry,
textures and pose slots; do not discover them on the first rendered frame. The MVP
needs one reference avatar, idle/walk animation and basic entry/exit; detailed IK,
clothing and door interactions can follow without delaying the first walk.

Batch nearby skinned characters by compatible geometry/material. Write each pose
palette once and share it across colour/shadow passes; colours belong to instances.
Preserve identity, normals, bone indexing and conservative animated bounds. Use
vertex skinning initially. Compute skinning needs evidence that avoided repeated
skinning exceeds extra bandwidth/dispatch cost. Hair and opaque shadow geometry
have deliberate paths.

Far representations/pose rates follow visual error and existing tier behavior.
The logged reduced-rate pose experiment saved only about 1%; compromising nearby
animation is not a high-priority CPU optimization.

Preserve simulation order, RNG consumption and existing distant-agent schedules
before changing cadence. Separate spatial indices only where query categories
benefit, and verify any incremental index against the existing trace oracle. The
simulation's percentage can grow after rendering improves without its cost increasing.

Retain the legacy compatibility `dt` path as a historical baseline during migration.
The Rapier adapter uses the fixed-step/interpolated path chosen in the R1/R2 plan.
The reference's 0.05 s clamp can slow the world at poor frame rates; preserve explicit
gameplay clock/pause rules and record the new physics timing policy rather than
hiding changed elapsed-time behavior as an optimization. Measure distance per
wall-clock second, not just speedometer.

## Streaming and first-use readiness

```text
requested → bytes → decoded → CPU world built → GPU uploads scheduled
          → required pipelines ready → installable → resident → retired
```

Track **collision, coarse rendering and fine detail readiness separately**. Ground
cannot wait behind a shopfront texture. A ready coarse model stays until its detailed
replacement is ready. Fetch/build completion does not prove upload/pipeline readiness.

Prioritize by player velocity, TPV cone and a surrounding margin. Prefetch farther
ahead while driving; retain coarse surroundings for sudden turns. Track both camera
and player because either can cross a corner or streaming boundary first.

Decode images/build meshes off the critical frame path. Prebuild/cache deterministic
procedural assets when download and storage costs justify it. Bound CPU installation,
upload bytes, worker queue and residency with backpressure; schedule from measured
headroom and required-tile deadlines, not merely N jobs per frame.

Prepare real pipeline/layout/pass combinations before use: shadows, skinning, HDR
and MSAA included. WGSL eliminates TSL graph construction, not driver compilation.
Verify each backend's actual async/worker completion mechanism. Where it cannot
guarantee nonblocking preparation, prepare bounded families at load and retain
ready substitutes during play. Do not warm every hypothetical permutation.

Quality changes prepare replacement resources before switching, without disposing
the entire material set. Versioned handles and submission-safe retirement protect
pending jobs/draws. Bound caches by bytes and report CPU decoded, GPU resident,
reserved-empty and pending-retirement memory separately.

## Light, shadows and effects

Port existing lighting before redesigning it. Give player/nearby moving shadows
priority, with independent light-space culling. TPV-fitting can improve shadow reach
and resolution, but the logged frustum-fitting experiment barely reduced draws
because source casters were tile-sized: useful spatial units matter too.

Preserve cadence first. The logged static-only shadow saving was roughly 3–5%, far
below skipping the entire pass, so a complex static shadow cache is not a starting
priority. Add cascades only if street-view quality needs them, with explicit update,
triangle and shimmering checks. More cascades are not free.

Clustered forward lighting becomes a candidate when measured local-light count/cost
justifies it, with a bounded compatibility path. Reflection views/probes have their
own visibility, LOD and update budgets; wet streets must not unexpectedly multiply
whole-city rendering.

Budget transparency by screen area as well as particle count. Port reduced mist
sheets and test lower-resolution fog/effects with depth-aware edges as an optional
improvement. Keep UI resolution separate. TAA and dynamic resolution need motion,
hair, foliage and railings checks before adoption; neither is an excuse to call
lower image quality a parity-preserving speedup.

## Native profiles and secondary browser capabilities

The first native path uses ordinary indexed/instanced draws and CPU visibility,
giving an inexpensive baseline to measure against. Native profiles may add resource
arrays, compute culling, compact indirect submission, texture compression and
backend-specific caches when capability checks and total-frame measurements justify
them. These are candidates, not assumed wins or mandatory features on every desktop.

The browser path uses the same scene/material descriptions through its own supported
layouts and submission. WebGL2 storage/compute fallbacks belong to browser compatibility
work. Browser worker, memory and download limits govern browser budgets; native can
use its own worker count, prefetch horizon, disk cache and residency budget, bounded
by the actual machine. This never changes game rules or save compatibility.

Checked against wgpu 30.0.2 documentation on 29 November 2026:

- [Render bundles](https://docs.rs/wgpu/30.0.2/wgpu/struct.RenderBundle.html) reuse commands; their granularity must be tested here.
- [PipelineCache](https://docs.rs/wgpu/30.0.2/wgpu/struct.PipelineCache.html) currently supports Vulkan. It is an optional startup aid, not a portable no-stall strategy for all native backends and the web.
- [Feature flags](https://docs.rs/wgpu/30.0.2/wgpu/struct.Features.html) identify multi-draw-indirect-count as native-only. Do not infer browser performance/support from native execution.

Use the same world and gameplay on all paths. Capability changes affect execution,
not which streets and actors exist. The browser does not have to execute every native
optimization to remain a supported target, and native need not wait for those adapters.

## Budgets and implementation gates

Initial aspiration: 60 Hz TPV on the development desktop at 1080p with headroom for
real crowds and traffic. A provisional planning envelope is roughly <=6 ms of
frame-critical CPU work and <=10 ms GPU work in representative steady scenes. These
overlap and are not an additive proof of 60 FPS or measured results. Establish
browser/mobile budgets independently from actual hardware/tier, without silently
cutting reference content. Native acceptance uses native TPV measurements first;
browser frame-rate or compatibility gaps belong to its own release checklist.

Instrument per-family encoding, binding changes, upload bytes, drawn/culled geometry,
simulation/animation, decode, installation, pipelines, worker latency and memory.
Use GPU timestamps where reliable and end-to-end frame intervals everywhere. Track
queue latency/input response; buffering must not conceal an unresponsive camera.

Primary checks are **moving TPV**, on foot and in a vehicle:

- Old Town Square crowds in daylight and wet night.
- Resslova/Karlovo náměstí run encountering a previously unseen tram/avatar.
- Újezd drive through fresh tiles and back through cached ones.
- Narrow lanes, quick orbit, camera wall retraction and vehicle entry/exit.
- Petřín foliage, river vistas, bridges and tunnels.
- Cold launch directly into TPV, tier switch and resize during play.

Match population, geometry, internal resolution, MSAA, shadows and travel distance.
Separate cold/warm, paced p95/p99/stalls and unpaced throughput. Count >50/100 ms
frames and verify ground coverage throughout. No unexplained >100 ms steady-route
stall is a proposed goal; a warm route cannot prove cold traversal is ready.

| Priority | Implementation | Proof |
| --- | --- | --- |
| P0 / Stages 1–2 | Retained resources/material families, TPV camera, adaptive ground, one car, basic on-foot avatar, counters/capture | Playable TPV route; correct camera collision; no per-frame static uploads |
| P1 / Stages 3–4 | Native TPV qualification, spatial pages, conservative visibility, predictive loading, decode/pipeline preparation | Native cold/warm traversal without ground gaps or false culls; bounded installation and memory |
| P2 / Stages 5–8 | Character palettes/batches, complete surfaces, selective depth, shadow/reflection scheduling, full visuals | Matched full-content TPV scenes; per-family and per-pass timings justify choices |
| Conditional native paths | Render bundles, GPU depth hierarchy/culling, indirect compaction, resource arrays, clustered lights, compute skinning | Better total native frame distribution including preparation and memory; web alternatives tracked separately |
| Secondary / B1 and browser milestones | Browser MVP, web scheduling/layouts, WebGL2/XR compatibility and feature parity | Browser-specific smoke, scenario and device evidence; not a native-stage dependency |

This keeps the MVP small while establishing resource ownership and spatial structure
that later performance needs. It does not postpone walking and driving behind a
general engine framework or a complete GPU-driven renderer.
