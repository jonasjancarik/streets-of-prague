# Retained native signal heads

## Native application connection

The application now installs the bank after its actual SourceScene, retains the
canonical CPU model across GPU recovery, and rebuilds the GPU bank for the new
owner. Actual graph registration, supported terrain/bridge roots and weekly phases
feed a reusable instance packet from the camera view. Both ordinary refresh and
independent capture update that packet before drawing. The parent checks bank and
camera ownership before uniform writes, then encodes the five families in its
opaque HDR pass with actual draw counters. Global buffer/texture totals include
the bank once. Missing source/ground and preparation/view errors remain explicit.

Strict native all-target Clippy passes with this wiring. Actual GPU/visual
qualification is pending; the component results below do not substitute for it.

## Bank contract

`sop_render::signal_heads` prepares the original nine geometry parts and two
raw optical atlases from `models::signal_heads::PreparedSignalHeads`. It adds no
placements or timing state. Native placement must supply the actual loaded road
or surveyed pedestrian root, genuine terrain/bridge height, source rotation and
the light produced from the same actual weekly `Clock.t` used by traffic.

```rust,ignore
let source = PreparedSignalHeads::prepare()?; // CPU worker, retained across device loss
let mut ready = renderer.prepare_signal_heads(&source).await?; // after SourceScene
assert!(ready.owns(&source));
let frame = signal_heads::Frame::new(camera, aspect, street, 1.0, clock.t)?;
let status = ready.update(&renderer, &frame, instances)?;
```

`Instance { root: [[f64;4];4], phase: core::signals::Light, walk: bool, key: u64 }`
is a standing, unscaled `T(x,height,-y)*Ry` root. Lamp offsets are not baked into
it. A key is the caller's collision-free, source-generation-scoped head identity;
the renderer does not derive it from a coordinate hash or allocate gameplay IDs.
It groups car heads before pedestrians, preserving each cohort's input order.
It rejects duplicate keys, nonfinite/tilted/scaled roots and more than 800 heads.
There is no silent truncation, placement inference or renderer frustum policy.

The immutable `Frame` validates the actual camera/aspect, wear in `[0,1]`, and
weekly time in `[0,604800)`. It uses `Camera::matrices(aspect)` in f64 with view
translation removed; each pose subtracts the actual eye before f32 conversion.
Original world coordinates remain available for cloud shading and world wear.
The renderer never advances a clock or recomputes a supplied phase.

Before a source draw, parent wiring must call `ready.check(renderer)` and
`ready.check_camera(&camera80)` **before pass writes/timestamp acquisition**.
Then `ready.draw(pass, &mut DrawCounts)` uses the parent's matching group0 camera
and group3 lighting/atmosphere. It binds only family groups1/2 and static streams.
Do not invoke it in a legacy/non-source pass. No parent fields, installation or
draw activation are added by this checkpoint. `clear()` removes the published
cohort and keeps immutable resources; a replaced source scene, renderer,
lighting generation, sample count or lost device requires cold preparation.

Both source profiles and the installed scene's 1x/4x sample count are prepared
cold. The five opaque instanced draws are pole, car housing, pedestrian housing,
car lenses and pedestrian lenses. Actual source overview and close geometries
are retained. Street lenses use raw linear `RGBA8Unorm`, clamp/linear/trilinear
mips, no flip, premultiplication or sRGB transfer. The existing literal Three187
array-layer mip shader makes all 15 recursive passes cold. Pedestrian lens parity
selects the standing/walking atlas halves; the red and green lamps are separate
instances. Source local heights are car `2.85,2.55,2.25`, pedestrian `2.44,2.16`.
Source on/off colours and wear parameters are read from the canonical asset.
Housings/poles use Lambert/cloud/hemi; lenses use Basic. Source fog follows both,
then the existing whole-scene grade/HUD. Wear uses world pattern coordinates and
**local geometry y** for grime, matching `webgpu/wear.ts`. Native source wear is
the actual `WEAR.value` default 1 until a live graphics producer supplies it.

Logical owned GPU payload is **403,328 B**: geometry/index streams 64,128 B,
800×96 B poses 76,800 B, relative frame 80 B, material/palette 176 B, complete
optics mip chains 262,144 B. Shared SourceScene/lighting/atmosphere count elsewhere
once. Cold base upload is 196,608 B, with one temporary 4 B no-flip uniform,
15 mip bindings and 30 single-level views. Old+new bank payload during atomic
replacement is 806,656 B plus that temporary uniform. Pipeline/driver allocation
overheads are not a process-memory ceiling.

`retained_cpu_bytes()` reports the bank object and bounded retained staging
capacities (under 200 KiB staging); the caller's canonical source CPU asset is
separate and must be charged once. CPU source, upload input and old/new bank
objects can overlap during cold recreation. Packet staging sorts only the
bounded identity scratch, validates the complete packet before publication and
does not allocate on updates. One contiguous 96×N pose write plus an 80 B dirty
frame write is reported by `Status.upload_bytes`; it is not a GPU-time estimate.
Status also exposes heads/cars/walks/street/time and the first eight keys, not a
complete visible-key catalogue. `DrawCounts` reports actual draws/heads/lamps and
triangles for the parent counters.

Preparation checks resource limits, filtered/renderable raw atlas format,
source HDR/depth/MSAA support, real device-loss state and scoped GPU errors, with
a bounded 30-second submission wait. No one-use render bundles are made. Native
preparation is explicit; shared Wasm compilation is not browser admission.

CPU checks cover canonical resources/material inputs, 96/80/176-byte WGSL/Rust
layouts, both source shader profiles, literal mip shader, packet rejection,
car/pedestrian order, relative-camera coherence and repeated full-capacity
allocation-free staging. Root owns actual device/owner/recreation checks and
normal overhead/TPV/pedestrian-eye inspection at mapped lights. This checkpoint
does not qualify visibility until that connection is drawn. Source overhead
glow/flare, local lamp maps, reflections, geometric shadows, post collision,
knock/down transforms and dark knocked lamps remain separate gates.
