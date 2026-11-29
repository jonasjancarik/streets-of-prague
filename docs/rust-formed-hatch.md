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

Native continues using the existing fallback hatch. A formed replacement must
prepare the full actual `bodyGeometry('hatch', undefined, true, {shell, trim})`
result, not simply swap GLB files. The source uses canonical door pivots, 16 wheel
mount values and cabin layout from `cars.glb`; it adds steel street wheels/wells,
passenger cabin, registration faces and an underside, and separates glazing.
Source street shaders exclude markers above 4.5 from door swing, so plate/cabin
markers must stay distinct from door numbers. Actual full-source CPU inspection
produced 29,999 vertices and 126,840 indices: 121,872 solid and 4,968 glazing indices.
Complete CPU fitting/procedural preparation is described below. Fresh retained GPU
resources, materials, lighting and native visual verification remain open. Native
model replacement and other-car renderer support remain gated.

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
