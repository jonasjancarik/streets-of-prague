# Formed hatch preparation boundary

The source `public/hatch-street.glb` is 307,576 encoded bytes. Its 187 compressed
views decode to 677,040 bytes: 134 attribute streams use EXPONENTIAL filtering
with stride 12; 53 triangle-index streams use unsigned 16-bit indices and no
filter. Accessors are float32 VEC3 and uint16 SCALAR. No image decode is needed.

The shipping private model loader preserves the plain GLB path and uses a validated
glTF document plus word-aligned storage for the compressed path. It does not reuse
the Stage 1 compatibility probe, which discarded its output. Before allocating
decoded storage it bounds JSON at 4 MiB, views/accessors at 4,096 and aggregate
aligned decoded output at 64 MiB. Source ranges, virtual destination overlap,
count/stride/filter combinations and accessor bounds are checked. External URIs,
unknown required extensions/layouts/modes/filters and malformed streams fail.
The actual shipped combinations are supported explicitly; this is not a general
glTF extension implementation. The patched document is validated after expansion.
Expanded actor vertex/index storage is separately capped at 64 MiB before vertex
arrays are allocated, including repeated instancing of shared source accessors.

`Model::decode` keeps its public API and fresh per-model evaluator/action ownership.
No active Model is changed in place. The native decoder uses cached meshopt 0.7.
The installed C++ toolchain could not build meshopt for wasm32, so compressed
browser models return an explicit unsupported-decoder error after common preflight;
plain browser models and shared-core compilation remain supported. Browser decode
is an independent open gate, rather than an empty/fake decode result.

`node scripts/rust-reference-meshopt.mjs` runs actual Three GLTFLoader and its
MeshoptDecoder. Rust tests compare every expanded view byte-for-byte and all 187
accessors exactly. Regressions exercise encoded corruption, bad counts/strides/
filters/modes/offsets, overlapping virtual destinations, URI/extension rejection,
view/JSON/aggregate limits, invalid accessor/document references and expanded
instancing limits. Existing plain avatar/car, source palette/door and allocation
checks remain required. These are CPU checks without a GPU/performance run.

Native streamed play now uses the complete formed hatch. The bounded historical
Stage 3 baseline and current browser path retain the fallback. Replacement prepares
the full actual `bodyGeometry('hatch', undefined, true, {shell, trim})`
result, not simply swap GLB files. The source uses canonical door pivots, 16 wheel
mount values and cabin layout from `cars.glb`; it adds steel street wheels/wells,
passenger cabin, registration faces and an underside, and separates glazing.
Source street shaders exclude markers above 4.5 from door swing, so plate/cabin
markers must stay distinct from door numbers. Actual full-source CPU inspection
produced 29,999 vertices and 126,840 indices: 121,872 solid and 4,968 glazing indices.
Complete CPU fitting/procedural preparation and retained GPU activation are
described below. Other-car renderer support, full lighting and remaining scene/
camera/damage presentation still have separate gates.

## Procedural geometry foundation

`scripts/rust-reference-formed-hatch.mjs` executes actual source `bodyGeometry`,
`buildStreetWheels`, `passengerCabin` and Three geometry constructors on CPU. The
fixture contains 84 primitive, wheel, cabin and complete-car cases, together with
canonical base pivots, wheel mounts and cabin layout. No shader or GPU is run.

The Rust primitive foundation preserves source Box, RoundedBox, Circle,
Lathe, Cylinder and Torus vertex/index order, plus the source float-buffer
transform, normal accumulation and vertex merging behavior. Positions/normals
match at 2e-6 and indices match exactly in the primitive cases. The complete CPU
preparation consumes these primitives.

The steel wheel template and all eight hatch wheel/well pieces now match source
indices exactly and positions/normals/colors within 2e-5. Source hinge/paint markers
match exactly. The vent's closed-path endpoint order is preserved before winding
reversal and triangulation, rather than choosing a different mesh for the same
outline. Wheel mounts are validated before construction. Native replacement remains
gated. The fixture includes the actual steel template and vent.

All 65 source hatch cabin pieces (3,170 vertices) now match source topology exactly
and positions/normals/colors/lining markers within 2e-5. This includes rounded seat
layers, reclines, dashboard, steering shaft/ring/spokes, interior mirrors, sun
visors and center controls. Layout dimensions/seat widths are validated before
construction. The complete model preparation consumes these cabin pieces.

## Complete CPU preparation

`Model::prepare_formed_hatch(base_cars_glb, formed_glb)` now returns a fresh owned
`PreparedHatch`. It includes `model`, per-vertex `markers` (`hinge`, `painted`),
`draws` with source opaque/glazing ranges, canonical base `fittings` and separate
`preparation_decoded_bytes`. Both encoded assets remain host-owned. No active
model or evaluator is modified. The native host must prepare a fresh evaluator
and matching GPU resources before an atomic replacement.

Preparation traverses the actual replacement shell/trim in source order, applies
source close-car omissions/material colors/lamp flags, preserves canonical base
hinges, adds registration faces, all steel wheels/wells, all cabin pieces and the
source underside, then appends glazing. It reproduces all 29,999 source vertices
and 126,840 indices, with exact index order/ranges/fittings and positions/normals/
colors/hinge/paint data within 2e-5. The marker sidecar preserves wheel, registration
and lining tags without treating them as doors. Actor/world vertex strides remain
68/44 bytes. The current hatch has no lamp-cover finish; a future such input fails
explicitly until its source finish tag is implemented.

The two decoded BIN payloads total 2,466,652 bytes; this transient count is not a
peak-allocation measurement. `retained_bytes()` includes model geometry, sidecar
capacity, draw ranges and fittings; the current preparation remains below 4 MiB.
Combined decoded payload, expanded source/full geometry and retained storage are
capped. `validate()` checks indices, finite data, source draw coverage, marker/
vertex correspondence and canonical pivot consistency before GPU preparation.

An additional actual-source GLSL/street-guard fixture verifies closed, asymmetric
and all-open deformed positions and normals across the complete mesh, including
static plate/cabin/wheel markers. Reordered/repeated samples match within 2e-5.
Across 2,048 reordered formed palette updates, including first use, CPU heap
allocation stays at zero and model/evaluator storage stays unchanged. Different
fresh models reject one another's evaluators. Corrupt source/sidecar/range/pivot
cases fail.

Native still uses its fallback until renderer material/marker resources, glazing, paint,
wheel motion and actual eye-height/overhead/TPV verification are ready. Source
full-light/shadow behavior and browser compressed decoding remain separate gates.
The complete CPU oracle does not establish visual, performance or release parity.

## Current fallback appearance qualification

Actual Three GLTFLoader/Color.getHexString verifies that all nine selected hatch
`Paint`/`DoorPaint` meshes in `public/cars.glb` share `#a03f3f`. Their linear factors
are (0.3499999940395355,0.05000000074505806,0.05000000074505806). The checked asset's
SHA-256 is `516f7d0a8930584adbd87ea915ee5e31da9f4888cda52886a65947778cacb6d7`.
Native save projection can qualify hatch/no-variant with that paint at the host's
car-asset preparation boundary while this exact fallback is drawn. Other models,
variants and paints require their actual rendering support. The formed CPU model's
white paint vertices/painted flags are source inputs for later tinting, rather than
an already-rendered appearance state.

## Retained formed hatch GPU path

`Renderer::prepare_hatch(&PreparedHatch).await` constructs an inactive
`ReadyHatch`: immutable 68-byte actor vertices, a separate 16-byte hinge/paint
stream, indices, a 144-byte pose uniform, the registration atlas/mips/sampler,
bindings and two double-sided pipelines. It validates the complete CPU model,
actual device buffer/vertex/uniform limits, sRGB filtering/upload capability and
source anisotropy 4. Validation/allocation error scopes complete before returning.
The source draw ranges stay intact: 40,624 opaque triangles, then 1,656 glazing
triangles. Glass uses source alpha 0.7, depth testing with no depth writes, and one
double-sided pass after all opaque foreground actors.

The host makes a fresh CPU model/evaluator/appearance ready alongside these GPU
resources. `install_hatch(ready, &model, &initial_pose)` checks both renderer and
opaque model identity, validates/seeds the pose, then removes fallback actor 1 and
activates the replacement. A preparation/validation failure leaves the previous
car untouched. The public geometry/sidecar data must remain immutable after
preparation; model identity proves asset ownership, not a hash of later mutations.
Re-preparing generic foreground while a formed car is active is rejected.

`HatchMotion::new(&fittings, [logical_car_x, logical_car_y])` retains source
registration and wheel phase. Call `update(position, heading, steer, travel4)`
once per render extraction. These are logical car coordinates, not the shifted
render-transform origin. The Physical travel order is front-left/front-right/
rear-left/rear-right. The source phase/distance, quantized diagonal travel, front
steering, wheel-level quaternion and lift equations are preserved. This state
does not advance gameplay. A newly restored car gets a new motion owner.

`HatchAppearance::from_hex(paint, lamp_flags)` provides genuine source sRGB-to-
linear tinting; flags currently admit the source lamp/broken/tail bits below 128.
`HatchPose::new(model_matrix, appearance, doors4, wheels)` packs the final rigid
car model matrix, tint/flags, current door radians, wheel phase/registration,
level quaternion and lift. `renderer.hatch_pose(&model, &pose)` checks ownership
and uploads exactly 144 bytes once. It creates no geometry, resources or bindings.
The source marker shader moves wheel/well groups and door hardware, including
mirrors, while keeping plate/cabin/lining tags independent. The retained car
palette remains a compatible CPU evaluator path; the GPU formed path uses these
source markers directly. Physical is the only supported handling mode.

The shared camera uniform grows from 64 to 80 bytes to retain world-space eye
position for specular shading; existing world/avatar shaders consume its unchanged
64-byte prefix. Source 0.22 specular, shininess 45, wheel/interior attenuation,
paint, registration and lamp emission are used under the **existing native
ambient/sun approximation**. Source weather, full coat/environment lighting,
mirror sampling, dents/broken-glass effects, actor shadows and first-person
interior visibility still require real consumers and separate visual acceptance.
This is not a claim of complete source lighting/material parity.

The source `registrationAtlas()` Canvas2D body was exported with CPU-only Chrome
(`--disable-gpu --disable-software-rasterizer`) into a retained 512 x 64 RGBA asset.
It preserves the actual opaque white background, Arial glyph rasterization,
sRGB, flipY, clampU/V, linear mip filtering and anisotropy 4. The GPU shader flips
V when sampling the top-first pixels. All 10 mip levels are prepared before
readiness. `registration-atlas.json` records source/RGBA/PNG hashes, browser 158,
Win32, actual font availability/metrics and per-cell ink counts. Production does
not depend on browser/font availability at deployment.

Current logical retained GPU payload is 3,027,420 buffer bytes plus 174,780 texture
bytes, totaling 3,202,200 bytes. `ReadyHatch` and the renderer expose buffer,
texture and total bytes separately; total renderer buffer accounting already
includes hatch buffers, while hatch texture bytes are separate from generic
actor textures. `preparation_chain_bytes` is the transient CPU mip payload
(174,780), dropped before returning Ready, excluding inflater/driver staging
overhead. These are payload byte counts, not timing/FPS or driver-memory claims.

`rust-reference-hatch-gpu.mjs` executes actual CarPool motion statements and
source GLSL wheel rotation, with actual Three quaternion application. Twelve
motion packets include large/negative coordinates, turns and independent wheel
travel; five full-mesh deformed position/normal fixtures are exported as
`hatch-gpu-vertices.bin.gz` (HGP1, case count, vertex count, then source sample
id and interleaved p3/n3 Float32 rows). Input double bit patterns avoid JSON
parser rounding differences at large coordinates. These are independent targets
for integrated GPU readback. CPU checks validate those equations/fixtures,
source materials/tint, atlas/mips, owner separation, exact stream/uniform layouts,
and Naga WGSL validation. First-use plus 2,048 reordered motion/pose updates allocate
zero CPU heap blocks. They do not execute the shader on a GPU.

The feature worktree performed no GPU or performance run. Integrated native
execution is qualified below. Browser compressed decoding and independent release
qualification remain open.

## Integrated native activation

Native streamed loading prepares the full CPU hatch and its own retained
evaluator/motion owner alongside the generic foreground. GPU preparation builds
all material/plate resources, seeds the pose, checks renderer/model ownership and
atomically drops generic car slot 1 before application readiness. The avatar slot
stays intact. A failed preparation never admits a partially replaced car. Wgpu 30
error-scope guards are thread-local: both LIFO pop futures are obtained before
awaiting either, allowing this preparation in the native Send task.

The native host copies logical car position/heading, steering and four Physical
travel values into extraction. The retained motion owner resets on actual MVP
car replacement/reset/placement/travel/restore, not camera/view changes or surface
recreation. Per refresh, the formed path writes one 144-byte pose and bypasses the
old 4 KiB generic car palette. Source head/tail/brake flags use current night,
driving/loose state and braking. They provide emissive surfaces, not unported
world-space headlight beams or a fully qualified night environment.

`node scripts/rust-hatch-smoke.mjs` executes the real Vulkan pipelines and checks
264 uploaded wheel/door/tint/lamp packets against actual source CarPool statements
during ordinary timed boarding, driving, steering, braking and pause. Registration
and wheel phase retain source identity through repeated queries/captures.
Nine captures cover parked/steering/braking TPV, normal overhead and eye views;
inspected views show formed body, registration, wheels, cabin and glazing.
`rust-boarding-smoke.mjs` also passes all 161 entry/exit/cancel/pause steps and nine
door/action views with the formed model. Native save-resume/final-write protection
checks pass after the new model and restored motion-owner reset.

Captured logical payloads are 3,027,420 GPU buffer bytes, 174,780 GPU texture bytes,
3,028,124 retained CPU prepared-hatch bytes, plus the existing generic foreground
CPU assets/evaluators. Buffer accounting includes the active hatch; its texture
bytes are reported separately in captures and memory diagnostics. The active
car's generic GPU buffers/texture are retired by slot replacement. Generic base
CPU assets remain available for the historical baseline and device preparation.

Shared app/render Wasm checks and native strict Clippy pass. These scenes are
correctness/visual evidence under ignored `docs/evidence/rust-stage8/hatch-smoke/`
and `rust-stage5/boarding-smoke/`, with concurrent CPU work allowed. No FPS or
performance qualification follows. GPU vertex-by-vertex readback, full lighting/
weather/coat/mirrors/shadows/dents/broken effects, all other car models and true
first-person interior behavior remain open. The eye camera still lacks the full
source interior/near-plane policy; a visible hood/cabin is not that acceptance.
