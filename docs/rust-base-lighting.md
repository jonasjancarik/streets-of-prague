# Base lighting profile qualification

The separate [atmosphere profile](rust-atmosphere-profile.md) adds coherent
fog/dome resources; BaseLightingNoPost remains available unchanged.

The first checkpoint is pure family math, before coherent scene activation.
`light_models::WGSL` translates actual Three187 PhongLightingModel direct/indirect
with its specular flag off (Lambert) or on (Phong), source HemisphereLightNode,
and source CloudSunNode attenuation. Source helpers remain inactive at this
checkpoint. The authored/default Standard closure is qualified separately in
rust-material-closure.md; no Standard Fresnel energy removal is applied to Lambert.

Lit world base colors, simple figures, canopy wing and phone use Lambert.
The formed hatch's current cars-close path uses Phong with shininess 45 and
specular F0=0.22*the source trim/wheel finish BEFORE Schlick. Scaling the complete
BRDF afterward also scales grazing F90 and is a different result. Detailed
Rocketbox uses Standard. Tunnel finishes and canopy LineBasic cords stay unlit;
emissive outputs remain linear contributions. Source cloud shadows multiply
directional light color only, leaving hemisphere/unlit/emissive contributions
unchanged. Current source sky openness/AO, material patterns, carCoat/reflections,
local/geometric shadows, fog/dome, MSAA and postFX remain separate gates.

`scripts/rust-reference-light-models.mjs` executes the actual source methods and
callbacks with explicit CPU numeric nodes, including actual source cloudLit with
an explicit scalar texture sample. It records source hashes and Three/Node/V8
versions. It does not execute hardware cloud sampling or a rendered material.
It also evaluates actual Three normal matrices with nonuniform/mirrored scales.

768 Lambert/Phong/cloud cases and six normal-transform cases match actual WGSL
Naga helper evaluation at 3e-5 relative-plus-absolute tolerance. Strict render
Clippy and shared Wasm compilation pass. No device, GPU, scene or performance
execution is claimed by these fixtures.

## Opt-in coherent renderer API

`sop_render::source_scene` exports `SourceProfile::BaseLightingNoPost`,
`SourceFramePacket`, `SourceExtent`, `ReadySourceScene`, `ReadySourceTarget`,
`OutputAttachment` and `OutputFormat::{Bgra8Unorm,Rgba8Unorm}`. No native host or
surface behavior changes in this renderer slice. The original `draw_frame` and
legacy family pipelines remain available for the bounded Stage 2 viewer.

The host supplies one actual solar/weather snapshot to
`SourceFramePacket::from_snapshot(&snapshot, look_enabled, background_rgb)`.
Lighting128 and Grade48 are copied from that **same** snapshot; the solid linear
RGB background is explicit, finite and within HalfFloat range, with opaque alpha.
It is diagnostic background, not source fog/dome. The source draw uploads the
coherent packet itself (176 bytes in two writes), plus Camera80. Do not also send
the legacy/inactive lighting update in this mode. Pose/HUD/page uploads retain
their existing independent accounting.

Preparation and activation are explicit:

```rust
let ready = renderer.prepare_source_scene(
    SourceProfile::BaseLightingNoPost, &initial_packet
).await?;
let extent = SourceExtent::new(width, height)?;
let target = renderer.prepare_source_target(&ready, extent).await?;
renderer.install_source_scene(ready)?;
let stats = renderer.draw_source_frame(
    &target, OutputAttachment { view, extent, format }, camera, &packet
)?;
```

Scene preparation requires installed shared Lighting, formed Phong hatch,
detailed Rocketbox/phone, simple overhead action atlas, canopy, tunnel finishes
and HUD. Generic fallback car/extra actor slots are not admitted. Every family
pipeline is prepared together: world front/double-sided Lambert, simple Lambert,
canopy Lambert/unlit cords, unlit tunnel front/double-sided, hatch opaque/glazing
Phong, Standard avatar/Lambert phone, plus both UNORM output/HUD variants.
Exact retained bind-layout handles are used, with explicit empty groups 1/2 where
needed and Lighting group 3 shared across the lit families. No stream/pose stride
changes are needed. World draw-state batching, visibility and frustum checks
retain the existing page behavior.

The scene pass draws opaque/MASK/cords, then hatch glazing with alpha blending,
depth testing and no transparent depth writes. Cloud attenuation applies only
to directional light. Lambert and Phong retain their distinct source diffuse
model; Standard uses the authored DFG closure with no invented IBL. Unlit and
emissive behavior is preserved. Output textureLoad is exactly one pixel per
scene pixel; grade/OETF runs once into a non-sRGB output view. HUD follows that
fullscreen draw in display space, with its existing linear palette encoded once
and with no scene tone/LOOK. This is still the native MVP HUD, not source DOM UI.

Resource installation carries a renderer owner and material/layout generation;
targets additionally carry the exact scene owner. Wrong/stale installation/draw
fails before frame uploads. Hatch/avatar/lighting/foreground/tunnel/canopy resource
replacement is rejected while a source scene is installed; explicitly deactivate
and prepare a coherent replacement first. There is no silent mixed-family mode.
`deactivate_source_scene()` returns to explicit legacy availability, and
`source_scene()` borrows the installed scene for later target preparation.
begin_streaming, page arrival/commit/retirement and view visibility changes do
not change the family generation. Actual device recreation needs a new Renderer
and complete scene/target preparation; old owner objects are rejected.

## Targets, capture and byte accounting

Each target retains one Rgba16Float scene color texture and Depth32Float texture,
single-sample and one mip, plus its output bind. Logical bytes are 12*width*height,
checked against actual dimensions/attachment limits and a 128MiB per-target budget
before allocation. RGBA16Float render/binding usage and blendability, Depth32Float
render usage and both UNORM output formats must be supported. Output uses
textureLoad, so it does not require HDR texture filtering. Both output variants
are precompiled; first capture creates no pipeline lazily. All preparation uses
validation/OOM scopes with Send-safe LIFO future ordering.

Root owns the actual surface configuration, compatible non-sRGB view and encoded
byte capture. OutputAttachment declares extent/format; the renderer checks these
against the retained target and actual base texture dimensions/format/usage.
The caller must use an actual mip 0 non-sRGB view; wgpu attachment validation is
the final check for the view override itself. Never encode the shader output a
second time through an sRGB attachment. Source capture uses a separately prepared
target and explicit UNORM capture texture, whose bytes are already sRGB encoded.

For resize, prepare a new target against `renderer.source_scene()` before replacing
the old target. Failed preparation leaves the old target usable at its old extent;
dimension mismatches fail rather than stretching. Zero extents are rejected, so
the host skips minimized windows. Independent capture sizes retain independent
targets. Source targets are host-owned: add each live target.texture_bytes() to
the renderer texture total, and account for temporary capture overlap/output/
readback buffers separately. Installed source Grade48 is already included in
renderer.retained_buffer_bytes; shared/model/tunnel textures are already included
in renderer.retained_texture_bytes. Driver/pipeline overhead is not logical texel
payload. No new target, pipeline or bind is created by a valid source draw.

## Checks and remaining admission

All eight composed shader modules pass CPU Naga parsing/validation; legacy shader
strings remain unchanged. Native/Portable shape, low format/size/budget failures
and both preparation-future Send contracts are checked without a device. Existing
avatar/hatch/canopy/tunnel tests and 4096 first/reordered coherent packet builds
pass; packet construction allocates zero heap blocks. Strict render Clippy and
shared Wasm compilation pass. Source CPU timing/upload/draw counters are available;
`hud_encode_ms` covers grade plus HUD in this path. Source GPU timestamps are not
implemented by this slice, and CPU counters are not a performance qualification.

Missing material patterns/AO/sky
openness, carCoat/reflections, local/geometric shadows, fog/dome, source MSAA and
full postFX remain named gates. BaseLightingNoPost cannot qualify default source
High/Ultra output, full Stage 8, browser release or native performance acceptance.

## Native opt-in activation and device evidence

The native host accepts `--stream --source-lighting` to select this incomplete
profile explicitly. The bounded baseline and ordinary streamed invocation retain
their existing renderer path. Benchmark presets are not accepted with this
profile, whose GPU timestamp path remains unimplemented.

All required assets, shared lighting, coherent family pipelines and the initial
HDR target prepare before installing the GPU owner. Early loading redraws wait
for that owner. Each presented source frame uploads one coherent Lighting128 and
Grade48 pair; the previous separate inactive lighting write is skipped. The
surface keeps its selected base format and advertises the compatible UNORM view.
The output pass writes encoded values through that non-sRGB view. The HUD follows
in display space. A solid diagnostic clear color remains explicit; it is not a
source fog/dome implementation.

Resize prepares the complete replacement target before changing the surface and
target ownership. Minimized/zero-size windows skip preparation and drawing.
Captures retain an independent HDR target through readback and use RGBA8UNORM
encoded bytes. Capture metadata separates renderer textures, window HDR textures
and temporary capture HDR textures. Profiler memory events add the host target
once to renderer texture totals; surface/output/readback and driver allocations
remain distinct. Grade48 is already included in renderer buffer totals.

`node scripts/rust-avatar-smoke.mjs --source-lighting` passes 2,581 ordinary
control steps and 12 captures: walking/jump, source timed entry, fitted driving,
exit, pause, real phone idle succession and all three views. Overhead, TPV and
eye captures are inspected. The winter early-morning scene is dark without its
still-missing source lamps and atmosphere; no exposure tuning hides those gates.
The same command with `--lifecycle` passes resize to 960x540, minimize/restore,
suspend/resume and full GPU recreation. Independent capture/window targets each
report exactly 12*960*540 bytes. The legacy/inactive lifecycle also passes.

`node scripts/rust-source-scene-gpu.mjs` prepares the actual source assets and
family pipelines on the RTX 5060 Ti/Vulkan driver 621.40. It rejects incomplete
profiles, foreign scene installation/target preparation, stale scene targets,
wrong extents/formats and live family resource replacement before mutation. It
recreates the complete profile with Portable limits and preserves streaming
setup/view changes. Ten RGBA/BGRA readbacks at five times of day match the actual
source grade and Three output callbacks within one encoded byte, allowing HDR/
f32/UNORM rounding. `rust-output-pixels.mjs` checks an inspected clear-background
region of the actual native walking-eye PNG against the same source oracle.
These background checks establish output encoding; they do not qualify full
lighting, transparency, scene or visual parity.

Affected source/core/render tests, 43 selected integrated audio tests, native
all-target Clippy and shared render Wasm checking pass. Builds may overlap these
correctness checks. No FPS, GPU-time or complete-scene performance result is
derived from them.
