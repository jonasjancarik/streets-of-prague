# Source atmosphere CPU state and fog checkpoint

This checkpoint adds `sop_render::atmosphere` CPU state and pure depth-fog WGSL.
It changes no SourceScene, source family shader, renderer generation, GPU resource,
native view or default activation. The BaseLightingNoPost solid background remains
diagnostic; this is not sky-dome or rendered-atmosphere parity.
The later [opt-in atmosphere profile](rust-atmosphere-profile.md) consumes this
state with retained resources and explicit host inputs; real-device/native
acceptance remains separate from this pure math checkpoint.

## Owned inputs and source state

`source_sky(SourceAtmosphereInput, LightTune, GradeTune)` returns one owned
`SourceSkyFrame { lighting, atmosphere }`. It reuses the verified light kernel's
raw sun color and snapshot, avoiding an independent second sun/exposure model.
The old public source_lighting API stays compatible. Everything is stack-owned;
there is no clock/RNG read, native camera policy or resource allocation.

Inputs retain raw SourceLightingInput seconds/date/weather/street/real-time/curve
plus rain, storm, snow, actual Sky.update height, actual graphics/VR eyeReach,
actual MIST.haze setting and independent show_dome flag. Source main passes 300m
for street height and its actual height variable overhead; this is not the
player's 1.75m eye height. Native must supply real producers, not a guessed view
radius. Source street and showDome policies differ: main uses eyes/free.street
for street and eyes/free.tilt>25 for dome visibility. The helper does not invent
or port that camera selection policy; it accepts the actual caller-owned flag.

The snapshot includes final material fog color/range, enabled state, haze/tint and
murk, all seven DOME RGB colors and sun/shade/air vec4 values, and exact plain
background Color channels. All colors entering material/background composition
are kept in the source's pre-output domain; no additional grade/OETF is applied.
Current grade and negative-exposure bypass match source. Optional old grade is
still outside the admitted profile. Zero exposure cannot invert the source curve
and fails explicitly, rather than introducing a replacement exposure.

## Fog behavior and exact source details

The actual Three187 Fog.js uses `smoothstep(near,far,-positionView.z)`. This is
positive view depth, not radial distance and not exponential height fog. The
source height parameter controls near/far normalization only. Weather amount is
max(.08cloud,.11rain,.3snow,MIST.haze*mist), with WebGPU share 0.88. Murk is separate
from the fog range, for weather effects that are not implemented by this slice.

After Sky.update, source main clamps street fog near to
min(rawNear,120-105*haze,eyeReach*.3), and far to
min(rawFar,eyeReach-min(305,eyeReach-35)*haze), where the actual weather haze is
max(.60rain,.76storm,.85snow,.92mist). Consequently **clear street weather still
fogs from min(120,eyeReach*.3) to eyeReach**. Omitting this clamp loses source
streaming-horizon behavior even with fixed Clear.

The executed source has an aliasing detail:
`fog.color.copy(DOME.horizon.value).lerp(fog.color,t)` lerps the receiver to itself
after copy. Street WebGPU fog therefore remains DOME.horizon, independently of t.
This port preserves that executed behavior. It does not replace it with the
comment's apparent intended interpolation or change source TypeScript.

Fog and DOME colors are worked backward through the current curve, deliberately
without undoing LOOK/highlight fade. The source haze Color is separately converted
to display-channel values. When dome is hidden and street is true, main copies
those haze channels directly into scene.background; overhead uses Three
Color('#2a2622'). The snapshot preserves the actual channels, rather than imposing
a different color-space interpretation on this source behavior.

Apply range fog to the **complete shaded/emissive material RGB** in linear/HDR
composition before material premultiplication, transparent blending and the one
scene output grade. Alpha stays unchanged. Fog-enabled Basic tunnel finishes and
LineBasic canopy cords are still fogged despite being unlit; phone, figures,
Standard avatar and Phong hatch follow the same material stage. The dome/HUD and
depth/shadow-only passes do not receive this material fog. This helper does not
activate any family, mist-volume, particle or precipitation effect.

Source's overhead no-fog sentinel has near=far=100000. Equal-edge WGSL smoothstep
is undefined, so the helper explicitly produces 0 only in the qualified visible
domain depth<100000. CPU use at/beyond the sentinel fails; future rendering must
verify its far clip stays inside that domain. No arbitrary epsilon fog range is
invented. Active ranges require finite ordered distinct edges. The perspective
clip.w value equals source positive view depth; actual Three camera cases verify
the identity. Adding an interpolated scalar can preserve CameraUniform 80B during
a later coherent family change. Orthographic/reflection/VR variants require
their own qualified producer policy.

## Dome resources and next boundaries

Complete current webgpu/dome.ts skyAt remains a later texture/ray checkpoint.
It needs existing shared cloud R8 plus the separate source NOISE R8 and authored
cloud-bank.webp. The bank has dimensions 2760x1610, twelve azimuths/seven elevations
of 224px tiles plus 3px borders. Encoded bytes are 1368848, SHA256
`8965791cf3e1b243e026abcfccf59cc3f7b95d2d0f3178865a7254ae70a196d7`.
That is the browser game's bank. The native game has carried its own cloud volume of the
same size since December 2026 ([sky composition](rust-sky-composition.md)).
Decoded RGBA8 data is 17774400 bytes; alpha is directional lighting data, not
material opacity. Preserve no color transfer/premultiplication, flipY=false,
clamp-linear/no mips. Actual browser/Rust decode comparison is still needed.

NOISE is another 65536-byte R8 repeat-linear table; it is not the ranked cloud
map. Its source generation is deterministic integer arithmetic. The authored bank
generator uses seeded NumPy noise and ray integration, but runtime must decode
the existing asset, not regenerate a different cloud volume. The source bank-ready
fallback may be qualified as a loading state; it is not complete asset readiness.
The 2760 width exceeds Portable's default 2048 bound: fail explicitly or qualify an
independent profile, with no silent reduction.

A future separate 272B atmosphere packet can hold fog 32, ten DOME vec4s 160,
inverse-VP 64 and plain background 16, leaving Camera80 and Lighting128 stable.
Noise/bank can share existing repeat/clamp samplers; appending these fields to
group3 requires a new coherent scene layout/pipeline bundle, not an in-place
half-family activation. The decoded bank, noise and 272B packet add 17840208 logical
GPU bytes (existing shared cloud map excluded). No such resource/binding/frame
packet is created by this checkpoint. Future background rays, cloud-bank views,
deck noise, stars/disc and all-family fog need CPU/source and native device
qualification before replacing the diagnostic background.

## Evidence

`scripts/rust-reference-atmosphere.mjs` executes actual Sky.update and the actual
source main street-fog/background statement on actual Three objects, both in Node
24.22.3/V8 13.6.233.17-node.63 and a blank GPU-disabled Chrome 158.0.8127.89/V8
15.8.62.31 page. Shading storage/renderer exposure are inert collaborators; time
is explicitly injected. No game, canvas render, GPU or native scene is launched.
Actual Fog.js callbacks supply depth factors and RGBA fog outputs. Actual Three
perspective cameras supply clip/view-depth identity checks.

1718 full source states cover seasonal/time/elevation thresholds, weather/flash,
street/overhead/free-view flags, raw height/reach, both curve modes and fog-amount
thresholds. Node/Chrome differ by at most 9.094947017729282e-13 absolute,
1.6455296740744056e-15 relative-plus-one, with **zero f32 output differences**.
This continuous-math corpus is not a general JavaScript-engine identity claim or
resolution of wardrobe's separate Math.sin gate. Rust matches reference Chrome
state at 3e-12 relative-plus-absolute tolerance. 774 source fog samples match CPU
factors/RGBA and actual WGSL Naga helper IR (3e-5 float tolerance). First/reordered
4096 complete sky/packet evaluations allocate zero heap blocks. The prior light
oracle still passes; strict render Clippy and shared Wasm compilation pass.

SourceScene/source_shaders remain unchanged. No atmosphere resource, rasterized
fog/dome, native/browser device or performance acceptance is claimed.
