# Current source HDR grade and output boundary

This slice is inactive math/data only: `sop_render::grade::GradeUniform` and
`rust/shaders/grade.wgsl`. It creates no GPU buffer, frame target, output pass,
pipeline or illumination. Existing CameraUniform 80B, LightingUniform 128B and
Ready APIs remain unchanged. It does not admit whole-scene output parity.

## Actual source ordering, including post off

Three187 WebGPURenderer.needsFrameBufferTarget is true when its current tone
mapping differs from NoToneMapping or its output color space differs from the
working space. The game selects CustomToneMapping and sRGB output. The renderer
therefore uses _getFrameBufferTarget/_renderOutput even with game post effects
off. That internal target is RGBA HalfFloat with linear working color space;
tone/color conversion is a separate output pass, unlike legacy WebGLRenderer's
per-material path. The default source renderer does not override HalfFloat
outputBufferType. Source antialias/graphics settings determine samples separately.

Source no-post order:

1. Shade scene in linear light; opaque and transparent objects blend into HDR.
2. Sample the resolved scene in the separate output pass.
3. Clamp alpha, unpremultiply safely, apply the selected tone/LOOK, convert working
   linear-sRGB to output sRGB, then premultiply in output color space.

Source post-on order (`src/webgpu/post.ts`):

1. Draw scene into the PassNode HalfFloat target with its depth/stencil attachment.
2. Apply the source driving-motion blur when active.
3. Multiply source AO/denoise result when requested.
4. Build/add bloom when requested, using the exposure-adjusted threshold.
5. Run renderOutput: tone/LOOK followed by output color conversion.
6. Apply vignette to **encoded display RGB**, only when glow is requested, and
   force final alpha 1. RenderPipeline.outputColorTransform=false avoids a second
   output conversion; RenderPipeline temporarily sets renderer output to working
   color space/NoToneMapping while drawing the output quad.

HDR transparency therefore precedes grading in both default WebGPU paths. A
transparent material must not grade its own RGB before blending over the scene.
The pure blend-order controls demonstrate different outputs for that incorrect
ordering. They do not execute hardware blending or HalfFloat attachment rounding.

## Exact current grade input

`GradeUniform::current_from_snapshot(&SourceLightingSnapshot, look_enabled)`
constructs 48B: controls(exposure,LOOK toggle,0,0), shadow RGB/saturation, and
lightRGB/contrast. It copies the source exposure **once**; Sky.update has already
included GRADE.gain 0.52. LOOK comes from the actual source solar/weather snapshot.
No wall clock, date mapping, view policy or random draw is added here.

The explicit constructor selects the shipping current curve. Source
`grade=old` instead registers the legacy extended-Reinhard/warm-lift callback;
that optional selection is not implemented or silently mapped to current grade.
Source graphics curve-off uses a **negative exposure sentinel**, while retaining
CustomToneMapping and the output transfer pass. It does not mean skip all output
processing. Source `look=off` separately removes LOOK; it leaves the curve and
its highlight desaturation intact. Both accepted branches are qualified here.

The current curve is the source custom filmic fit with constants
a=2.51/b=0.15/c=2.43/d=0.59/e=0.14, not a backend's generic ACES selection. First clamp
exposed linear input below 0, apply the curve and clamp 0..1, then mix toward luma
with saturation 0.9 and highlight fade 0.34 from strongest channel 0.5..1. LOOK then
adjusts saturation, tints shadows/lights across luma 0.02..0.6, and mixes toward
the source cubic contrast shape before final clamp 0..1. A negative exposure
bypasses curve **and LOOK** and scales original input by -exposure.

Three RenderOutput clamps alpha 0..1, returns zero on alpha 0 before unpremultiplying,
then applies tone/LOOK and source sRGB OETF. OETF uses the actual Three shader
constant exponent 0.41666 and threshold 0.0031308, with linear 12.92 below the
threshold. Alpha is then reapplied. `source_grade_rgb` returns graded **linear**
RGB; `source_render_output` and `source_srgb_encode` return **already encoded**
sRGB. The output helper preserves source values outside display range in bypass
mode; eventual UNORM storage clipping is a separate hardware operation.

Packet construction rejects nonfinite, f32-overflow and nonzero-to-zero-underflow
inputs, negative LOOK colors/saturation, and contrast below the source minimum
-0.5. It never clamps unsupported producer inputs into another appearance.
The qualified inputs are actual source LOOK snapshots and explicit finite linear
HDR samples, including HalfFloat maximum 65504, plus curve bypass and both LOOK
policies. Arbitrary synthetic settings that overflow intermediate shader math are
not admitted by this evidence. The source fog/rain inverse grade does not undo
LOOK/highlight fade; matching those inverse inputs is a separate producer gate.

## Future native target/readiness contract (not implemented)

All participating material families must write compatible linear light into a
retained Rgba16Float scene target, with opaque/transparent order, blend factors,
depth and MSAA resolve explicitly matched. RGBA16Float renderability/blendability,
sample counts, dimensions and checked attachment byte budgets must pass actual
device/profile checks. Resize/device recreation prepares matching scene/depth,
resolve/output binds and pipelines before atomic activation; no first-use frame
allocation is allowed. Scene target logical single-sample color bytes are
width*height*8, separate from depth, MSAA copies, postFX targets and output resources.

The future output pass applies sRGB encoding exactly once. The source-compatible
shader-OETF route should write to a non-sRGB UNORM view/attachment; if the surface
is configured with an sRGB format, the compatible non-sRGB view must be explicitly
allowed at configuration. Feeding these encoded shader outputs into hardware
sRGB encoding is incorrect. An alternative linear-output/hardware-transfer path
needs separate qualification and cannot assume hardware's exact transfer matches
Three's 0.41666 approximation. Surface/view support and actual readback are native
integration gates. HUD/display UI placement and alpha policy must be explicit;
the source UI is outside the scene grade.

Blur, AO/depth/denoise, bloom, display vignette, scene shadows/fog/dome and source
quality/MSAA policies remain separate dependencies. Leaving those off may qualify
a specific source no-post profile after actual scene checks; it cannot qualify
the default High/Ultra post output. This slice enables neither profile.

## CPU evidence

`scripts/rust-reference-grade.mjs` extracts and executes actual current gradeCurve,
Three RenderOutputNode, ToneMappingNode, ColorSpaceNode and premultiply/transfer
callbacks with numeric CPU nodes. No hand-written grade generates expected values.
The fixture records source hashes and Three187/Node/V8 versions. Actual source
lookAt supplies clear/dull night, blue hour, dawn, golden/day looks and one tuned
source snapshot. The output library callback selection explicitly uses the current
CustomToneMapping implementation.

Tests execute the actual inactive WGSL helper Naga IR for 1760 grade/output states,
9 OETF threshold/negative/HDR controls and 4 transparent blend-order controls at
3e-5 relative-plus-absolute tolerance. They cover positive/zero/negative exposure,
LOOK on/off, highlights, negative HDR, and zero/partial/clamped alpha. The bounded
test interpreter adds scalar comparisons and smoothstep; unsupported operations
still fail. Existing normal/GGX and scattering helper regressions pass. First/
reordered 4096 state + Lighting128 + Grade48 packet constructions allocate zero heap
blocks. This is not GPU derivative/texture/blend or scene-output execution.
Strict render Clippy/shared Wasm checks are separate compile gates; no native,
browser or GPU scene was run for this slice, and no performance gain is claimed.
