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
Full fitting/procedural preparation, fresh retained GPU resources, materials,
lighting and native visual verification remain separate open work. No model swap,
other-car renderer support or stage completion is claimed by the decoder slice.

## Procedural geometry foundation

`scripts/rust-reference-formed-hatch.mjs` executes actual source `bodyGeometry`,
`buildStreetWheels`, `passengerCabin` and Three geometry constructors on CPU. The
fixture contains 82 primitive, wheel, cabin and complete-car cases, together with
canonical base pivots, wheel mounts and cabin layout. No shader or GPU is run.

The first Rust primitive foundation preserves source Box, RoundedBox, Circle,
Lathe, Cylinder and Torus vertex/index order, plus the source float-buffer
transform, normal accumulation and vertex merging behavior. Positions/normals
match at 2e-6 and indices match exactly in the primitive cases. This module is
currently test-only until the complete procedural preparation consumes it. It
does not enable formed native geometry or claim wheel/cabin/model parity yet.

The steel wheel template and all eight hatch wheel/well pieces now match source
indices exactly and positions/normals/colors within 2e-5. Source hinge/paint markers
match exactly. The vent's closed-path endpoint order is preserved before winding
reversal and triangulation, rather than choosing a different mesh for the same
outline. Wheel mounts are validated before construction. This is CPU piece parity;
the cabin/full assembly and native replacement remain gated. The expanded fixture
contains 84 cases, including the actual steel template and vent.

All 65 source hatch cabin pieces (3,170 vertices) now match source topology exactly
and positions/normals/colors/lining markers within 2e-5. This includes rounded seat
layers, reclines, dashboard, steering shaft/ring/spokes, interior mirrors, sun
visors and center controls. Layout dimensions/seat widths are validated before
construction. These helpers remain test-only until the complete model preparation
assembles the source shell, trim, canonical pivots, plate faces and underside.
