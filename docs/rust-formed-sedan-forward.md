# Uninstalled formed Sedan forward kit

The cold preparer returns the complete genuine `sedan-street.glb` source assembly
as an uninstalled kit. The optional renderer routing below connects it without
changing Main/gameplay or removing the complete preformed fallback. Device
execution and visible acceptance belong to the parent integration.

The explicit material profile is `formed_sedan::Profile::NativeSunHemi`: the
actual installed shared native sun, hemisphere and cloud state, plus matching
SourceScene fog if enabled. There is no fabricated environment texture, probe,
local-lamp receipt, reflection or shadow. Missing source coat/environment/probe,
deformation/cracks and full night lighting remain independent fidelity gates;
they do not prevent this named native profile preparing its genuine resources.
The CPU bundle's `render_ready=false` is deliberately not a permanent ban on this
separate profile: it has no Renderer/device knowledge. Use the actual Ready kit
and its checks after hardware validation, not a CPU boolean as GPU admission.

## Parent API and activation seam

```rust
// Cold provider, before retaining the source in its Arc:
source.attach_instruments(Arc::new(InstrumentTexture::from_embedded()?))?;
// Requires installed SourceScene, shared lighting and genuine Hatch plate atlas.
let ready = renderer.prepare_formed_sedan(&source).await?;
```

`Renderer::prepare_formed_sedan(&self, &PreparedFormedSedan)` returns
`Result<formed_sedan::ReadyFormedSedan>`. It derives the actual existing scene
profile and 1x/4x sample count. Missing genuine instrument/upholstery data,
unsupported formats/caps and absent/stale owner resources fail explicitly. No
renderer IO, fonts/Canvas, per-object resources or CPU mip approximations occur.
Browser GPU admission remains explicitly unsupported here; shared Wasm compiles.

For each real visible controlled Sedan with `driven.pose() == Some(pose)`:

```rust
let frame = formed_sedan::Frame::new(camera, aspect, actual_wet, actual_snow)?;
let instance = formed_sedan::Instance {
    id: actual_city_id,
    pose, // actual DrivenInstance::pose(), not a reconstructed registration
    physical: actual_physical_wheel_state,
    occupied: actual_occupied_role,
    forward_speed: actual_forward_speed,
};
ready.update(&renderer, &source, frame, &[instance])?;
```

The only existing adapter addition is read-only
`DrivenInstance::pose() -> Option<HatchPose>`. It neither advances a clock nor
creates motion/registration history. Existing near-bank `HatchPose` is **144 B**
(model 64 + five vec4s). It stays unchanged. This private family's `FormedPose`
is **160 B**, appending controls for actual occupancy, source dial factor,
Physical state and the native per-instance cockpit glass mask (zero otherwise).
The dial factor uses source double arithmetic
`occupied ? 2 + min(1, abs(speed)*3.6/240) : 1`; the vertex derives its length
using the genuine retained wheel phase. Rotation is normalized independently,
so changing speed/ignition does not change wheel rotation or registration.
No NPC occupancy, actor seed, position or clock is guessed.

The caller supplies the same actual camera and weather snapshot as its scene.
The parent must call `ready.check(renderer, source)` and
`ready.check_camera(&CameraUniform)` before draw/writes in its coherent pass
validation. Ready checks real device loss, Renderer identity, generation,
scene/profile/sample identity, lighting token, source ModelIdentity, instrument
owner and existing registration owner. Whole-scene/device replacement requires
cold recreation from the retained CPU source, with no cache IO in a frame.

Crate-private `ready.draw(pass, glass)` uses the parent's already installed
group0 Camera80 and group3 shared light/atmosphere. It sets only its own group1
pose/weather and group2 material bindings. Draw opaque with the scene and glass
in the transparent phase before the existing grade/HUD. The parent must suppress
the corresponding old near Sedan instance **only after** the kit and actual
packet are ready; never duplicate/z-fight or remove other classes/geometry.
Original Hatch, source SELF, far LOD and complete preformed fallback stay intact.
The packet inherits actual camera-driven near hysteresis; it invents no new LOD.

Getters: `owns`, `profile`, `sample_count`, `instance_count`, `buffer_bytes`,
`texture_bytes`, `retained_gpu_bytes`, `retained_cpu_bytes`, and
`shared_registration_bytes` (already owned elsewhere, exclude from new totals).
Update preflights all at most 1,024 IDs/poses/weather before publishing or writing.
Duplicate IDs/nonfinite data/invalid source rotations/Physical-sign mismatch
reject atomically. It uses preallocated staging and one contiguous pose write
plus one 16 B weather write; empty cohorts issue only the weather write. No
per-frame pipeline, geometry, binding, texture, history or heap allocation occurs.

## Genuine material and texture behavior

The canonical complete 52 B stream/index arrays are authenticated again before
GPU allocation. All 84,006 vertices/368,424 indices, source groups, source-baked
cavity colors, fractional finish codes, touring wheels, cabin/plates/underside
and hinges 14–16 survive. Source door signs, steering/travel/level quaternions,
source tyre contact shaping and source instrument/cloth UVs are used directly.

Opaque coachwork uses source finish selection: enamel wet roughness .34→.23,
metal .28, fabric .91, optic .20, other .68; metalness .28/.72/.015; clearcoat
.86/.38/0 and wet clearcoat roughness .18→.12. Geometry roughness uses actual
view-space derivatives with the existing centered Core Camera80. Three187 GGX,
DFG direct compensation, dielectric diffuse-energy/multiscatter and clearcoat
direct/final energy removal use the existing shared LUT. Indirect specular
environment radiance is omitted, not synthesized. Snow/wet surface darkening
and actual lamp-bit emissive behavior retain the source constants.

Coachglass retains source Lambert/Phong rather than replacing it with Standard.
Alpha follows source authored height, rear/cover finish and grazing angle.
It is a single double-sided alpha-blended draw with depth test LessEqual and
depth writes disabled. Opaque depth writes are enabled. Both pipelines match
the installed 1x/4x RGBA16Float/Depth32 scene. Fog preserves alpha; no material
tone/OETF is applied before the existing whole-scene grade.

Genuine instrument base: 512×256 sRGB, native rows flipped once, clamp S/T,
linear min/mag/mips, anisotropy4. Actual upholstery is authenticated before
decode: 146,220 B authored WebP, 512×512 **NoColorSpace**, native rows flipped
once, repeat S/T, linear min/mag/mips, anisotropy4. No gamma conversion is applied
to the upholstery. Source instrument graduations and speed needle/map display
use actual UVs and explicit occupied/speed; no blank texture is substituted.

The two ten-level GPU mip chains are generated cold with the existing literal
Three187 array-layer mip shader and direct nine-pass encoding per texture, in
their real Rgba8UnormSrgb / Rgba8Unorm formats. All resources are prepared and
bounded-submission-complete before Ready; no first-use work or bundle finishing.
Error scopes are popped in LIFO order before await and actual loss is checked
before/after preparation. Hardware sampling/rendering is not claimed by CPU tests.

## Payload and cold-overlap accounting

Geometry remains under the existing 16 MiB/class and vertex/index count caps.
No allowance was increased. Owned GPU payload is **8,103,016 B**: geometry
5,842,008 + storage 163,840 + weather16 + textures/mips2,097,152. The existing
registration atlas/sampler and shared lighting/atmosphere resources are reused
and must be counted only once at their current owners. Driver/pipeline metadata
and opaque driver allocations are not represented as a memory/RSS measurement.

Keeping the old entire eight-class near bank live during preparation means
8,851,508 B existing geometry+144 B pose storage and 8,103,016 B new kit coexist:
**16,954,524 B** logical owned buffers/textures, plus the single existing shared
atlas and other already-resident owners. The parent retains CPU source assets
for loss recovery; this kit holds owner tokens, not a hidden second geometry copy.

Canonical upholstery decode measured **1,835,008 B** requested-heap peak,
including RGB decode and RGBA upload overlap, plus encoded input146,220 B.
The focused canonical regression budget remains8MiB, not an arbitrary decoder
scratch/RSS guarantee. Ready preparation holds 1,572,864 B total base upload
pixels; instrument pixels543,488 B already belong to the immutable CPU bundle.
Mip preparation uses18 passes/36 temporary views/18 temporary binds and8 B
temporary uniforms; they are retired after the bounded submission. Queue base
uploads total1,572,864 B; implementation-specific driver staging remains separate.
Hot CPU staging capacity is172,032 B plus the fixed Ready wrapper, charged once.

CPU checks cover Naga for both existing scene layouts, Rust/WGSL160 B pose span
and controls offset144, original144 B ABI, canonical image caps/measured decode,
source speed/occupancy and unchanged registration/phase, zero-allocation pose
packing and bounded preallocated duplicate-rejecting cohorts. Strict Clippy and
shared Wasm are required before handoff. No GPU scene, device test, benchmark,
half-float oracle or precision corpus is run in this lane.

## Optional renderer routing

Cold install, after the actual near bank and SourceScene exist:

```rust
renderer.install_formed_sedan(source_arc.clone(), ready)?;
```

Install checks source/Renderer/device/scene/profile/sample/near-bank identity and
reserves its bounded cohort staging before mutation. It retains the SAME CPU
source Arc for liveness, not a second geometry/texture copy. Explicit replacement
requires `clear_formed_sedan()`; failure leaves the prior publication intact.
No source-generation bump is made merely for installing this derived family.

The production aggregate entry is additive:

```rust
renderer.update_city_cars_with_player_and_weather(
    camera, aspect, view, npc_instances, controlled_packet,
    formed_sedan::Weather::new(actual_wet, actual_snow)?,
)?;
```

It returns the existing `near_city_cars::Status`. The old near update APIs stay
exact for preformed/legacy callers; an installed formed family requires the new
explicit weather entry and rejects the old entry before writes. There is no
cached last-frame weather setter or second clock. The complete all-far API
remains a fallback and clears near/formed/driver counts together after packing.

`near_city_cars::Instance` now REQUIRES actual `occupied: bool`; its existing
`forward_speed` stays explicit. `DrivenInput` adds those two fields. Native
BodyFrame copies actual Game.driving and `vx*cos(h)+vy*sin(h)` into them, with
Physical state kept separate. The parent maps genuine NPC/loose roles. The
renderer does not assume every nearby body is occupied or substitute speed0.

All near Sedans, including returned loose bodies, copy their SAME tagged 144 B
poses/CityIds into the formed cohort. Thus exiting a controlled Sedan does not
switch it back to the preformed model. Registration, steering/travel, doors and
history are never recomputed by a second clock. Other classes and all driver
extraction keep their existing data. The old full near pose bank is retained.

Near, far and formed cohorts preflight before the first GPU write. Only a
successfully published complete formed cohort suppresses the matching Sedan
source-Phong opaque AND glazing draws; legacy drawing and uninstalled/failed
preparation retain full fallback. HDR passes draw the genuine opaque/glazing
family in the corresponding phases, before grade, and reset the family binds
only when it actually drew. Camera/owner checks precede source draw writes.

Near replacement and SourceScene deactivation retire the kit. Streaming start,
all-far publication and empty/overhead cohorts clear formed counts and suppression
coherently; device recreation starts with no kit. No first-use GPU resources or
per-frame heap allocations are created. Cohort storage is reserved only at cold
install. Its bytes and the extra tagged role/speed fields are included by the
existing near-bank CPU capacity accounting.

Getters are `formed_sedan_ready()`, `formed_sedan_owns(&source)`,
`formed_sedan_instance_count()`, `retained_formed_sedan_bytes()` and
`retained_formed_sedan_cpu_bytes()`. `formed_sedan_source_cpu_bytes()` reports
the retained shared asset separately; do not add it again if Mvp already counted
the same Arc. DrawStats adds actual `formed_sedan_draws` and
`formed_sedan_instances`; generic near instances count each visible body once,
and triangle totals include actual formed triangles. SourceKit extra uploads
are counted as `160*count+16` bytes and one or two calls in the existing collector.

The CPU cohort check covers two actual typed Sedan packets with differing
occupancy/speed, unchanged shared source pose bytes/registration, repeated
zero-allocation packing, far/overhead clearing, duplicate rejection and explicit
legacy/preformed fallback selection.

## Integrated device checkpoint, 1 December

Receipt `1796091939143-46184` passes `rust-sedan-smoke.mjs --formed-check`
on binary `ffc07bc88db4e5c0cdcd18d7e4dfbbb6577a2471d23ee9c1fdecbd283f5fb055`
from `cdfe0b46`. Actual cold preparation retains 6,604,356 CPU source bytes and
8,103,016 GPU bytes. The close source-owned Sedan draws one instance in two
opaque/glazing passes, without a second preformed near body. Ordinary timed
exit, walking, entry cancellation, same-ID remount, short Physical driving,
logical-radio-preserving saves, menu/fresh reload and actual GPU recovery pass.
Both owned processes exit cleanly. The muted run completes 776 fixed steps,
10.93 simulated seconds in 176.5 ms of command processing, with no readiness retry.

TPV, normal overhead and actual pedestrian-eye captures were reviewed. Close
frames show coachwork, cabin/seats and empty cabin after exit; overhead retains
the intended far body. Fine rear-window lines resolve in the close view: the
source model contains nine 1.8 mm heater tubes and small seat seams, which can
appear stippled when minified. Draw accounting and the close view show no
duplicate body or missing draw; these still captures do not establish temporal
flicker acceptance. No source detail was deleted or shifted to change rounding.
NativeSunHemi's environment/reflection, full night/weather, dents and wider camera
gaps remain open. This is correctness/visible integration, not FPS/audio or full
material parity qualification.
