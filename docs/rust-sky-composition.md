# Pure source sky composition and rays

This is the inactive CPU/WGSL continuation of [atmosphere](rust-atmosphere.md)
and [texture preparation](rust-sky-textures.md). It adds no bind group, target,
pipeline, profile, Camera80 field, SourceScene generation or native producer.
BaseLightingNoPost remains unchanged. No game/GPU scene or benchmark was run.

## The clouds (December 2026)

The source's sky looked up four of its 84 baked views and blended them. The views next to
each other stand 30 degrees apart, and low in the sky a cloud lies up to 2.3 km further
along in one than in the other, so unlike streaks crossed in a V. The native sky now
follows each ray through the clouds instead:

- `sky_samples.wgsl`: where a point lies in the bank. The bank has eight tiles of 690 by
  805 texels with 3 px borders; each holds four heights in RGBA, 25 heights in all from
  930 to 1290 m, over the 2400 m square of the ground's cloud shadows. A texel is the
  distance to the nearest cloud, up to 260 m, finest near zero.
- `source_sky_sampling.wgsl`: `dome_fair` takes at most ten strides, each as long as the
  way to the nearest cloud, and three looks towards the sun. Beyond 3 to 8 km it bends
  the pattern and thins some groups, so that the square's repeats do not show. `dome_deck`
  is the closed layer of cloudy weather, `dome_veil` the ice cloud. The two high layers
  swing slowly (`dome_drift`) and do not jump when the cloud clock starts again.
- `sky_composition.wgsl`: the colours, from `SkySeen` (cover, light and clear air).

All texture reads name level 0; the loop has a fixed count. No binding was added.

`sky_composition.rs` holds the same steps in Rust for tests: `see_sky(frame, ray, bank)`
gives `SkySeen`, and `compose_sky(frame, ray, seen)` raw linear HDR RGBA with alpha 1.
Dome colors already contain source Sky.update's inverse curve preparation. Do not expose,
grade, encode or fog them again per material.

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

The 2400 cases still check what is unchanged from the source: the empty sky, the deck's
cover, the cloud colours, disc and stars, each within 4e-5 in f32. Clouds have their own
tests: they stand over their shadows, each weather keeps its cover, far ones pale, and
nothing jumps when the cloud clock starts again.

The later [canonical admission proof](rust-sky-admission.md) closes the exact
authored asset's output identity and canonical payload boundary; arbitrary
replacement decoders/assets remain unadmitted. Still required are actual sampler
readbacks, complete coherent fog/dome resources and owner/readiness/generation
checks, real host graphics/camera producers, resize/capture/recreation and
overhead/TPV/eye visual checks. This checkpoint does not qualify atmosphere
admission, full source materials/postFX, High/Ultra performance or browser release.
