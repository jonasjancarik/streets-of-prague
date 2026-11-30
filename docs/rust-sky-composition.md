# Pure source sky composition and rays

This is the inactive CPU/WGSL continuation of [atmosphere](rust-atmosphere.md)
and [texture preparation](rust-sky-textures.md). It adds no bind group, target,
pipeline, profile, Camera80 field, SourceScene generation or native producer.
BaseLightingNoPost remains unchanged. No game/GPU scene or benchmark was run.

## Explicit inputs and output

`sky_composition::SkySamplePlan::new(&SourceSkyFrame, SkyRay, bank_ready)` takes
actual source Sky state, a finite world direction and actual camera.position.xz.
The plan normalizes the direction and exposes the source texture requests:

- Four repeat-linear NOISE UVs: two source fbm2 evaluations, each with two reads.
- Four clamp-linear bank UVs in left/lo, right/lo, left/hi, right/hi order,
  plus interpolation weights. Composition preserves the nested source mix order.
- Cloud UV slots 0/1 for the ready-bank detail reads, or slot 2 for the actual
  loading-fallback rank. `FairCloudBranch` explicitly reports skipped, ready-bank
  or loading-fallback. Unused UV slots are zero and must not be read.
- The actual star-cell hash input, separate from texture coordinates.

`SkySamples` supplies those sampled values: deck_noise[4], bank[4][4], cloud[3],
bank_ready. Normalized texture channels must be finite in [0,1]. The plan and
composition cannot attest that bank_ready corresponds to an uploaded resource;
the future renderer must enforce complete resource readiness independently.
The fallback branch is source loading math, not permission to admit an incomplete
native atmosphere as ready.

`compose_sky(&SourceSkyFrame, SkyRay, SkySamples)` returns raw linear HDR RGBA
with alpha 1. It follows the full current skyAt order: zenith/horizon, dusk, glow,
weather deck, fair bank or loading fallback, cloud coloring, disc, stars, then
below-horizon haze. Dome colors already contain source Sky.update's inverse
curve preparation. Do not expose, grade, encode or fog them again per material.
Future background output goes into the same HDR scene before transparent blend
and the one whole-scene output grade. Source Background is unlit, fog=false and
depth-test/write=false; it is drawn behind the scene. BackgroundIntensity remains
the source default 1 and is not silently folded into these state inputs.

`show_dome` remains independent host policy: pure skyAt does not switch itself
off for an overhead/street label. A hidden dome may still be evaluated for math
tests without changing the frame's selection policy.

## Hash precision and degeneracies

`source_hash12` is the f64 numeric-source reference, not an engine-independent
GPU catalogue. The inactive WGSL helper keeps the exact source f32 operation
structure. `compose_sky_with_star_seed` isolates all subsequent composition from
the hash precision with an explicit finite seed in [0,1). It neither introduces
a new star RNG nor changes the source star distribution.

In 4096 actual source hash probes, the per-operation f32 source adapter and
parsed WGSL helper IR agree bit for bit on the CPU. The f64 and f32 source paths
cross the 0.972 visibility threshold in 208 probes. These discrete differences
remain visible in the fixture; they are not hidden in a broad RGB tolerance.
Hardware contraction and builtin accuracy still need actual GPU qualification.
The fixture also includes 12 actual rays whose source star envelope is nonzero.

The source's descending star `smoothstep(0.26,0.04,...)` is preserved. Contrary to
GLSL's older rule, current [WGSL smoothstep](https://www.w3.org/TR/2026/CRD-WGSL-20261021/#smoothstep-builtin)
explicitly defines descending edges; equal edges are the indeterminate case.
The prior texture checkpoint listed descending smoothstep as an audit question,
not a confirmed source defect. No source correction or replacement envelope is
needed for this WebGPU path.

Actual zero directions and exact zenith/nadir have degenerate source normalize
operations. The CPU boundary rejects them explicitly; no shader epsilon,
substitute heading, clamped pitch or altered source behavior is invented. The
actual host camera's admitted domain and eventual GPU handling remain gates.
Nonfinite state, overflowing sample plans and invalid explicit samples fail.

## Perspective ray reconstruction

`SkyRay::perspective(inverse_projection, camera_world, sample, extent)` consumes
actual column-major f64 matrices, a top-left physical viewport-local sample and
physical viewport extent. It reconstructs a perspective view ray at clip z 0.5,
applies the camera world rotation, normalizes it and returns camera-world xz.
It avoids subtraction of large translated world positions. The inactive WGSL
helper follows the same arithmetic using supplied f32 matrices. There is no
inferred half-pixel offset, DPI, FOV, aspect, near/far, roll, viewport origin or
showDome policy. The caller must provide the actual surface/capture/subview inputs.
The CPU boundary validates the source perspective shape and proper orthonormal
camera rotation; orthographic, reflected/scaled camera matrices and invalid
extents/samples are explicitly excluded.

Actual Three 187 Background uses a 32×32 unit sphere, normalizes vertex world
directions, perspective-interpolates them and normalizes in the fragment path.
For the actual main PerspectiveCamera, inverse-projection reconstruction has
the same ray direction, subject to the sphere's authored Float32 vertex rounding.
The oracle checks 48 samples across landscape, irregular and portrait extents,
roll and off-axis view offsets against actual Three Raycaster and the normalized
source sphere-vertex barycentric interpolation. CPU direction agreement with
Raycaster is bounded at 2e-10 per component; sphere Float32 interpolation is
bounded at 1e-7. WGSL pure helper comparison uses the f32 math bound, 4e-5
relative-plus-one. No orthographic or XR policy is inferred from these cases.

## Source evidence and remaining gates

`scripts/rust-reference-sky-composition.mjs` executes the actual complete skyAt
AST callback and actual common.ts vnoise/fbm2/hash12 callbacks through a numeric
TSL adapter, with explicit texture values and previously Chrome-qualified actual
Sky.update frames. It records both f64 and per-operation f32 evaluation, source
hashes, Three 187, Node 24.22.3 and V8 13.6.233.17-node.63. Trace instrumentation
observes the source's six sky mutations and final locals without changing their
math. It is a CPU math oracle, not a texture-filtering or GPU simulator.

2400 full cases cover 24 actual time/weather frames, both readiness paths,
clear/overcast deck samples, horizon and branch boundaries, sun/moon-aligned
rays and stars. Full f64 CPU output/sample plans agree within 1e-11
relative-plus-one. Each parsed/validated straight-line WGSL stage agrees with
the actual source's f32 intermediates within 4e-5; the complete struct/branch
wrapper is validated, but not executed by the intentionally limited IR math
test helper. That helper adds only length/step scalar-vector math, not a shader
or resource emulator. 4096 first/repeated/reordered frame+plan+composition
evaluations allocate zero heap blocks. None of these are frame-time gains.

The later [canonical admission proof](rust-sky-admission.md) closes the exact
authored asset's output identity and canonical payload boundary; arbitrary
replacement decoders/assets remain unadmitted. Still required are actual sampler
readbacks, complete coherent fog/dome resources and owner/readiness/generation
checks, real host graphics/camera producers, resize/capture/recreation and
overhead/TPV/eye visual checks. This checkpoint does not qualify atmosphere
admission, full source materials/postFX, High/Ultra performance or browser release.
