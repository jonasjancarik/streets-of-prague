# Native navigation indicators

Source `blinkers.ts` with `satnav.ts` `signal()` (wired at `main.ts:3503`): the
car you drive indicates on its own before a turn of the visible driving
directions. Shared rule/clock, Native adapter, rendered Glow and a focused
observer extension. No Cargo, game, GPU or browser run was made in this lane;
nothing here is compile, device, visual or performance acceptance.

## Behaviour

- Signal: only a driving line actually shown on the road (Core `drawn()` is a
  Drive way while driving, Native ribbon geometry present, Metro inactive).
  First turn with `at - station > -12`; on when `at - station <= max(35,
  speed*4)`, speed being Source `Car.speed` (planar hypot). Right/keep-right
  are right; left/keep-left/back are left. No route or line: no signal.
- Body: the driven, occupied road vehicle (`game.driving`, not boarding),
  identity `(scene_epoch, Original | City(CityActorId))`. Bicycles and burnt
  bodies never indicate; Source motorbikes do. Passenger rides, aircraft and
  Metro are excluded (their visible vehicle is not this Car). No new car.
- Clock: 1.5Hz, lit at once then half of each beat; advanced only in the
  completed fixed-step tail after Satnav with game dt (0 when paused/map).
  Owner change restarts the phase; no signal/car/pose, bicycle or burnt reset
  it; Scene reset/rebind reset it; GPU recovery keeps the CPU phase.
- Glow: two flat 1.6m planes of the indicated side at `L/2-.1`, `W/2-.1`,
  `H+.05` (left `-z`), FrontSide on the up face, unlit, fog-free, alpha
  blended, depth test without write, drawn right after the route ribbon. The
  literal Source canvas gradient is evaluated procedurally. Authored vehicle
  shader lamps are untouched. `toneMapped:false` has no per-material switch in
  the Native post chain (as with the Police corona port). From the driving Eye
  the planes are back-facing and hidden, as in Source.

## Pose contract (Source `pool.matrixOf`)

`BodyContext::extract` records `BodyFrame.controlled`: the one
`car_transform(&game.car, &game.car_support, world)` success of that
extraction, only while driving (the held/retired original-Hatch fallback is
never published as `controlled`). It is the only transform the glows use.
This tree has no separate R2 presentation interpolation of the controlled car
(searched); physical/R2 cars return the solver's own `origin/axes`.

Publication moved to the end of `refresh`, after every body view of the frame
(cycle, Police, aircraft, heavy, medical, fire, refuse, bus, near/Source
Hatch). Glows are drawn only when the bank that actually draws the controlled
body holds this exact identity at exactly that transform, via readonly
receipts (no gameplay state touched):

| Class (bodies.rs order) | Receipt |
|---|---|
| Original Hatch | `actors[1].visible`; formed: `hatch_pose_ready` and `ForegroundPoses::hatch_pose_model() == controlled.render_matrix()` (portable actor slot: written from the same value) |
| Two-wheel SELF | mounted `cycle.id == id` and `CycleView::player_picture(renderer, id) == controlled.render_matrix()`: the cycle owner's single SELF receipt `{id, committed frame, renderer owner}`, recorded only after `render_with_player_and_inspector` succeeded on a ready bank, cleared before every attempt and on `reset_scene`, valid only while that renderer is current and its committed cycle ids still hold the id |
| Ambulance / fire | `ambulance_body_drawn` / `fire_engine_body_drawn`: id published and a published row at exactly the f32 model |
| Bus / heavy | `bus_body_model` / `heavy_road_body_model` (published f64 row for the id) `== controlled.render_matrix_f64()`; both banks are posed from the retained Motion transform, so any difference hides the glow |
| Police | `police_body_drawn`: committed input with this id and exactly the f32 model |
| Source Hatch city | `source_hatch_id() == id`; published earlier in this refresh from the same call, failure returns before presentation |
| Other city four-wheel (near/far, formed Sedan/Coupe) | controlled packet `matches_body(id, class, driven_input())` and `near_city_body_drawn`: committed (not pending) ids hold the id and a tagged row for it, or a far row, sits at exactly the f32 model |

A missing, stale or moved picture yields no pose: the phase resets and the
glow hides, as Source `matrixOf` failure. Full identity `(scene_epoch, Original
| City(CityActorId))` is unchanged. A stale picture can only pass if it is at
exactly the same transform, i.e. the body is drawn exactly there. The cycle
receipt is one fixed field of the existing `CycleView`, paid by its existing
`size_of::<Self>()`-based coordinator invoice; no registry, readback or second
pose authority. The browser host shares `native_cycle_view.rs`: it records the
same CPU receipt but has no indicator consumer.

## Resource contract (NEW family delta only)

The pre-existing route ribbon/minimap buffers stay as they were: counted in
renderer status, not Cache-credited. Only the indicator delta is funded:

- `native_navigation_indicators::Credit`, a Gpu field declared after the
  Renderer (resources drop before permits refund), reserved from the same
  streaming Cache on the event-loop thread BEFORE the cold renderer task, in
  the same cold path used for GPU recovery:
  - GPU 384B = 96B uniform + 3 staged 96B Queue images.
  - CPU retained = kit headers (`Option<Kit>`: buffer, bind group, pipeline,
    staged uniform Mutex, owner tokens) + bind-group/pipeline layout handles
    + the credit's own slot + the inline Native `State` (≤512B, no heap; the
    refusal text is static).
  - CPU cold = 3 × WGSL length + module handle, returned by `prepared()` only
    after the LIFO error scopes popped clean, the device owner was checked and
    the actual invoice fit; on refusal nothing installs and the whole credit
    stays with that Gpu until it retires.
  Refused funding prepares no kit; nothing else in the GPU changes.
- Queue contract: refresh only stages the uniform on the CPU. At the render
  boundary (beside LightFx, before the frame's single submit) at most one 96B
  `write_buffer` happens, and only when the staged picture differs from what
  the buffer holds. wgpu keeps that staging until its submission completes.
  Presented frames: surface acquisition blocks beyond
  `desired_maximum_frame_latency` (2 from `get_default_config`; no code sets
  it), plus the frame being recorded: 3 images. Captures are serialized
  readbacks: submit, then `device.poll(Wait { submission_index: None })`
  before returning, which retires every earlier staged write too, so they
  never add an outstanding image. Cold preparation refuses the kit if the
  configured latency would exceed the funded images.
- Lifetime: recovery retires the old Gpu (renderer, then its credit) and the
  same cold path re-funds and re-prewarms.
- Incoming Cache/map: `initialize()` returns while a Gpu exists, so LoadedMvp
  publishes a new Streaming/Cache under the SAME renderer and kit.
  `CacheHandoff::prepare` (before `self.streaming = Some(stream)`) reserves
  against the incoming Cache the kit's actual retained uniform plus 3 Queue
  images (GPU) and the retained headers/State (CPU); no cold band, no GPU
  allocation, no rebuild. Refusal fails that load exactly like the
  neighbouring body-picture credit. `publish` (right after the Streaming
  publication) swaps credits infallibly: the old loan is released only after
  the new one is installed. A Gpu whose cold kit was refused keeps that whole
  credit on its own ledger until it retires (failed resources/loans kept).
- Cold task across a map switch: `Event::Ready` calls `adopt` on the candidate
  Gpu before `self.gpu = Some(gpu)`: the same handoff prepays its installed kit
  against the current Cache and swaps infallibly. If the Cache refuses, the
  old loan keeps funding the live resources and the ordinary end-of-refresh
  path retries `adopt` every frame (atomic reservation attempts only) until it
  succeeds. Nothing is drawn while the credit is not owned by the current
  Cache (`credit_current`, `adoption` in status).
- Browser: the browser host now prepares the same kit explicitly (with the
  ribbon, through `prepare_navigation_route()`), funded from its Source
  Cache with a one-image browser Queue window instead of these three images.
  Native behaviour is unchanged. See `rust-browser-navigation-indicators.md`.

## Shader conventions (checked against `rust/shaders`)

Group 0 is the renderer camera layout (uniform, VERTEX_FRAGMENT, no minimum
size) over the 80B `CameraUniform`; the indicator shader declares
`{view_projection, eye}` (the route ribbon declares only the first 64B).
Depth32Float `LessEqual`, no depth write, `SCENE_FORMAT`, scene MSAA samples,
same sRGB decode as `navigation_route.wgsl`; no ribbon -4 bias. The new WGSL
joins the existing `tests/navigation.rs` Naga validator list.

## Changed files

- `rust/crates/sop-core/src/indicators.rs` (new), `lib.rs`, `satnav.rs`
  (`State::signal` + real-graph test).
- `rust/crates/sop-render/src/navigation_indicators.rs` + `.wgsl` (new):
  explicit Native kit, staging, render-boundary flush, status, invoices.
- `rust/crates/sop-render/src/navigation_route.rs`: back to its original
  shape plus `visible()`; route update hides the staged glow.
- `rust/crates/sop-render/src/lib.rs` (module, Renderer field, aggregate
  bytes), `diagnostics.rs` (draw counter), `source_scene.rs` (flush beside
  LightFx, draw after the ribbon), `tests/navigation.rs`.
- `rust/crates/sop-native/src/native_navigation_indicators.rs` (new): state,
  eligibility, seams, Credit, tests.
- `rust/crates/sop-native/src/presentation/bodies.rs`: `BodyFrame.controlled`.
- Readonly body receipts: `sop-render` `bus_service.rs` (`bus_body_model`),
  `heavy_road.rs` (`heavy_road_body_model`), `city_cars/near/police.rs`
  (`police_body_drawn`), `ambulance_service.rs` (`ambulance_body_drawn`),
  `fire_service.rs` (`fire_engine_body_drawn`), `city_cars/near.rs`
  (`near_city_body_drawn`); `sop-native/src/presentation.rs`
  (`hatch_pose_model`); `sop-native/src/native_cycle_view.rs` (single SELF
  `player_picture` receipt, also compiled by the browser host).
- `rust/crates/sop-native/src/native_satnav.rs`: `State::signal`.
- `rust/crates/sop-native/src/main.rs` (integration-owned, minimal): module,
  App field, Gpu credit field, pre-task reservation, cold prewarm after the
  Source scene/streaks, LoadedMvp Cache handoff, Ready adoption, fixed-step
  call, end-of-refresh adoption retry and
  publication through the published-body gate, resets at both reset sites,
  status records.
- `scripts/rust-satnav-check.mjs`, `scripts/rust-satnav-smoke.mjs`.

## Validation (Root)

    cargo test -p sop-core indicators
    cargo test -p sop-core satnav::tests::source_signal_reads_the_retained_driving_line_only
    cargo test -p sop-render navigation_indicators
    cargo test -p sop-render --test navigation
    cargo test -p sop-native native_navigation_indicators
    cargo check -p sop-native (default and rapier-physics); sop-web wasm32 check

Ordinary demo, unchanged arguments:

    node scripts/rust-satnav-smoke.mjs --binary=rust/target/release/sop-native.exe --near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin

Every drive step checks the funded/current kit (cold band returned), the
Source rule recomputed from actual turns/station/speed, the 1.5Hz half-beat,
lamps only over an eligible published pose, no stale staged glow; both beats
when a signal was expected; none after arrival or on foot; pause/recovery
may hold or reset but never advance the phase, and recovery re-prepares the
funded kit. Human review: `satnav-driving-top`, `satnav-driving-third` and a
pedestrian-Eye view of a signalling car.

## Not done

No compile/test/game/GPU/performance run. Browser publisher/kit and browser
acceptance. Pedestrian-Eye realism review. Cache-crediting the pre-existing
route ribbon family. The existing Satnav observer drives the original Hatch
only; the bus/Police/heavy/medical/fire/two-wheel receipts, the LoadedMvp
handoff and the Ready adoption have no device run yet.
