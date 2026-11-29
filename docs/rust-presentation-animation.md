# Retained foreground animation evaluation

This component slice begins at integration commit `6ad4c105`. It does not complete
avatar presentation or qualify native/browser performance.

Create one `Model::evaluator()` for each foreground actor after its model is decoded.
Retain that `PoseEvaluator`, then call:

```rust
let palette = model.evaluate(&mut evaluator, idle_time, walk_phase, blend)?;
// Copy the borrowed fixed BonePalette into the actor's existing pose upload.
```

The evaluator owns idle/walk local transforms, global matrices and a fixed 64-joint
palette. A private shared identity token rejects evaluation against a different
model, including a separately decoded copy with identical node counts. Parent-first
hierarchy order is computed at decode time. Sampling resets retained local transforms
from rest and recomputes globals in that order, so reordering times and changing blend
weights cannot retain previous-frame state. Static unskinned models keep an identity
palette and need no transform arrays. `retained_bytes()` reports evaluator storage;
the model owns the shared token and prepared hierarchy.

The valid evaluation path performs no allocation. The compatibility `Model::bones`
helper still creates a temporary evaluator for one-off callers; live hosts must retain
an evaluator to use the new path. Native wiring belongs to the integration owner.

Key sampling now holds a STEP channel's final key after that channel ends, even if
another channel makes the overall clip longer. It also wraps at the actual positive
clip duration (including clips shorter than 1 ms), holds zero-duration poses, and
keeps clock/phase arithmetic double precision until interpolation. Nonfinite inputs,
invalid blend weights, overflow and mismatched evaluators return explicit errors.

## Component evidence

`node scripts/rust-reference-poses.mjs` uses the actual installed Three `GLTFLoader`
and `AnimationMixer` on CPU. No browser or GPU is opened. The fixture records hashes
for source modules/assets and covers 224 palettes across the shipped figures/car
models plus synthetic key/hierarchy cases: partial-channel endpoints, STEP/LINEAR,
antipodal rotations, rest contributions, reversed parent/node order, delayed first
keys, negative/large times, blend weights and sub-millisecond clips.

Rust compares all 64 palette matrices at 2e-5 absolute component tolerance in forward,
reverse and repeated orders. An allocation-count regression includes the first sample
and 2,048 reordered samples for each shipped model: zero allocations and unchanged
reserved storage. These are deterministic correctness/work counts, not frame timing
or an FPS gain. CPU fixture checks can overlap feature builds; GPU checks and any
performance capture must be coordinated and serialized on the device.

The source `figures.ts` crowds use baked posed-vertex textures and per-vertex blend
semantics. This fixture checks the Three skeletal/mixer path and does not claim that
palette blending reproduces every baked crowd vertex. The next slice below supplies
the actual baked path. Player state-machine integration, IK, Rocketbox avatars/clothing, batched city actors,
animated visibility/shadows and matched TPV/overhead visual acceptance remain open.

## Source named actions and resident frame textures

`Model::prepare_actions()` explicitly prepares **all 30** clips in `figures.glb`.
It ports source `loadKit`: 24 FPS frame quantization, inclusive endpoint frames,
per-mesh inverse bind transform, weighted skinning, inverse-transpose normals and
Float32 position/normal tables. The data is 753 rows by 506 vertices: **12,192,576
bytes** for the two RGBA32Float tables. The retained atlas including its metadata
is capped at 64 MiB; excessive dimensions/rows/counts, invalid samples, incompatible
skins and changed model vertex/index identity fail explicitly. No clips are silently
removed to fit a device. `retained_atlas_bytes()` reports CPU atlas storage.

`Model::action_sample(ActionSample { clip, time, from, from_time, weight })` ports
the actual `Anim.rows/write` selection and returns a 32-byte `BakedSample`: four row
indices, two row lerps, the outgoing clip weight and an enable flag. Loop clips use
the source's exact double modulo order; one-shots clamp at both endpoints. This is
a read-only projection of the player's source animation state, not a second state
machine. Valid selection and CPU vertex sampling allocate nothing, including first
use (2,048 samples checked).

The renderer creates position/normal textures, their views/bindings and the actor
pipeline before readiness. It checks actual device texture dimensions and RGBA32Float
binding/upload support. The WGSL path loads and linearly blends the four deformed
position/normal rows, then normalizes the blended normal as in `figures.ts`. A zero
sample flag retains ordinary palette skinning for static/non-baked actors. Source
geometry indices are preserved so `vertex_index` addresses the correct texels.
`Renderer::retained_actor_texture_bytes()` counts actual textures separately from
buffers, including 32 bytes of fallback textures for the current static car.

`node scripts/rust-reference-actions.mjs` executes the actual TypeScript `loadKit`
and `Anim.write` on CPU. The fixture includes every source frame and original mesh
index, plus 83 full-vertex deformed samples for idle/walk/jog/run/jump/fall/getup,
crossfades, entry/restraint clips, negative/large/subnormal times and one-shot ends.
Rust matches the complete position/normal atlas at 2e-5 and final blended vertices/
normals at 3e-5. Naga parses/validates WGSL without a GPU and checks its 4,192-byte
uniform layout against Rust. This does **not** establish adapter pipeline success.

Native wiring remains with the integration owner: prepare the avatar bank after
decode, copy the owned source `AnimationState` into `ActionSample`, populate
`Pose.sample`, and record CPU/GPU storage. The branch checks the world/render crates;
the changed Pose contract requires its matching native call-site update. Actual
native/Portable pipeline creation, TPV/overhead jumping/falls/entry captures, cold
startup/memory and serialized performance qualification remain integrated gates.

## Compact atlas pose uploads

The shared Rust/WGSL uniform order is model, sample, then bones. Its retained binding
still occupies 4,192 bytes. An enabled atlas actor uploads only the contiguous
96-byte transform/sample prefix in one write; legacy actors upload all 4,192 bytes.
Upload diagnostics use the exact byte slice passed to the queue. A CPU layout and
transition regression verifies that atlas updates leave the unused palette alone,
and returning to palette skinning restores every matrix in a full write.

This removes **4,096 uploaded bytes per atlas pose update**. The current atlas avatar
plus legacy car sends 4,288 pose bytes instead of 8,384, with the same two writes.
These are exact byte counts, not an FPS or frame-pacing result. Device validation
and serialized performance checks remain with the integration owner.

## Rigid hatch doors

`Model::evaluate_doors(&mut PoseEvaluator, [f32; 4])` reads the four current door
angles in radians, in source door-number order. Simulation owns target commands,
source `Car.swing` easing and automatic closing; evaluation never advances time.
Native extraction must copy current angles, then use this palette in the existing
car `Pose` with its baked sample disabled. `evaluate(..., 0, 0, 0)` remains a closed
neutral pose and clears earlier door state.

The four authored `hatch_door1`–`hatch_door4` world XZ origins supply the pivots.
Static geometry uses palette slot zero; door descendants use slots one to four.
Odd door numbers apply the source negative Y rotation, even numbers positive.
The same rotation moves normals and front-door `DoorMirror` primitives. The old
body-mounted `SimpleMirror*` primitives are omitted as in source street detail,
so a second stationary mirror cannot remain behind when its door opens.

`node scripts/rust-reference-doors.mjs` evaluates the actual `car.ts`
`bodyGeometry` hinge-tag block and GLSL `swing` function on Three GLTFLoader
geometry. Eight full-vertex samples cover closed, each door separately, all open,
asymmetric intermediate angles and closing. Rust matches all 5,916 positions and
normals within 2e-6, including 32 moving mirror vertices and the static body.
Reordered/repeated evaluations, partial restoration, evaluator identity and invalid
input checks pass. First use and 2,048 repeated sequences allocate zero times;
retained evaluator storage stays constant. The existing palette binding, shader,
resources and full 4,192-byte car pose upload are reused without additions.

This is the existing hatch door slice. Full source close-car geometry/material
parity, other car types, source eye-view body visibility and final live boarding
captures remain integrated work. No GPU run or performance measurement is claimed.

### Authored fallback hardware gap

The integration owner's 161-step boarding smoke captured an open door/mirror,
seating and rising in nine views. Inspection of `sit-third.png` identified a
floating exterior handle and a dark strip passing the avatar's legs. CPU projection
of the actual `cars.glb` through that capture's recorded camera/actor transform
identifies the handle at pixel (1172,900) as `DoorSeam` triangle 5 and `DoorTrim`
under `hatch_door2`; pixel (1184,905) also intersects `DoorPaint`. The strip at
(916,918) and (942,900) is static hatch-body `Trim` triangle 70.

These are not duplicate-mirror omission cases. Source `bodyGeometry(closeCar)`
retains all four material names; `assets/cars/build.py` explicitly leaves the black
lower sill on the body. The existing door fixture matches those source-deformed
vertices too. Deleting their materials or attaching the entire sill to a door
would change source semantics and remove legitimate hardware.

The closed fallback handle triangle's center is approximately
(-0.5387800,0.7984600,0.8811195), 0.109245 m beyond its nearest painted door face,
whose rear edge is x=-0.4300000. `door_fittings.py` places the pull relative to the
minimum X of all original door faces, including the slanted upper frame, rather
than the lower painted panel alone. The native palette does not introduce that
separation. The source's compressed `hatch-street.glb` has a different sculpted
door and hardware layout; source loading also supplies canonical base-car pivots,
street wheels and cabin/glazing preparation. That full replacement path remains
unported. This diagnosis leaves assets/hardware intact and does not claim full
car or boarding visual parity. Evidence remains in the integration owner's local
`docs/evidence/rust-stage5/boarding-smoke/` records.
