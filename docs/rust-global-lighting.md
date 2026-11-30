# Source global lighting boundary

The first slice is CPU state only. `sop_render::lighting::source_lighting(input,
light_tune, grade_tune)` returns an owned `SourceLightingSnapshot`. It creates no
renderer resources, changes no material, and does not qualify native scene output.
The host supplies actual producer values; the helper reads no clock or random state.

`SourceLightingInput.sec_of_day` is the raw source `Sky.update` argument in
`[0,86400)`. `day_of_year` is a raw floating parameter in `[1,365]`, without rounding
or an independent native season/calendar policy. The source main passes
`clock.t % 86400` and `season.day`. `weather` copies only the four Conditions fields
used by these light outputs: cloud, mist, cover, flash. Rain/snow fog is a later
consumer. `real_seconds` corresponds separately to `performance.now()/1000` for
cloud drift, including while the game clock is stopped. `street` is the actual
camera policy and `curve` is the actual graphics policy. No input has an inferred
default. `LightTune::SOURCE` and `GradeTune::SOURCE` name the inspected source's
shipping developer constants explicitly.

The current source grade is qualified; the optional `grade=old` URL mode is not
implemented here. LOOK is returned as data, without admitting an output pass or
choosing whether the optional source `look=off` policy is active. Invalid/nonfinite
inputs or outputs fail explicitly; zero sky tune is rejected because source wall
bounce divides by hemisphere intensity. There is no silent replacement light.

## Actual source light state

`src/sky.ts` creates one HemisphereLight and one DirectionalLight, with no
AmbientLight. Their inputs are linear Three colors multiplied by intensity.
Three187's HemisphereLightNode mixes final ground/sky radiance by
`dot(normalWorld, up)*0.5+0.5`; it adds no PI. A material's lighting model then
consumes that irradiance. Lambert and Standard closures cannot share an invented
constant ambient coefficient.

The solar calculation uses latitude 50.08 degrees and source summer-noon boundaries
day 89/day 299. Light colors/intensities interpolate the six elevation moods. Preserve
the actual source conversions: `Color.set(hex)` already converts to linear, and
`mix` explicitly converts again and back. Clear-mood interpolation also goes through
`getHexString`, quantizing the intermediate color before the next mood interpolation.
Replacing this with a conventional linear color interpolation changes the source.

Cloud whitening, snow-cover ground tint and lightning run before the source
SKY_REF/STREET_REF captures. Those reflection references precede light tunes, warm
wall bounce and the street-only hemisphere fill. Final hemisphere sky and ground
both include the final intensity. Directional sun radiance excludes cloud-map and
geometric shadow attenuation. The directional light clamps elevation to 15 degrees;
below solar elevation -4 degrees it uses the 50-degree southwest moon direction.
The visible sun disc follows a different, unclamped direction.

Clear conditions still produce drifting daytime cloud shadows with strength 0.6.
`src/clouds.ts` creates a fixed 256x256 R8 texture from ranked Float32 noise, repeating
U/V with linear filtering, no mip chain and unpack alignment 1. `CloudSunNode` samples
world x/z at span 2400m plus real-time drift and attenuates **only directional sun**
by `1-strength*smoothstep(0.56,0.66,sample)`. Sky fill and lamps are unaffected.
Calling clear weather cloud-shadow-free would change source behavior.

## Proposed retained resource boundary (not implemented)

Keep CameraUniform 80B and current world/actor/hatch/avatar APIs. A separately owned
shared group 3 can hold a 128B LightingUniform (eight vec4 values: sun direction,
sun radiance, final hemisphere sky, final hemisphere ground, SKY_REF, STREET_REF,
cloud offset/strength/span, exposure/night/dark/window occupancy). The cloud map and
repeat-linear sampler belong to that retained group. Integration must check actual
family layouts and Portable group/texture/sampler/uniform limits before admitting
this layout. The uniform is updated once per frame; resources, binds and pipelines
are prepared before Ready, with explicit retained byte accounting. The cloud map's
logical texture payload is 65536B, excluding backend allocation padding.

Fog, dome and grading need their own explicit state/layout and readiness decisions.
Exposure is already in the light snapshot, but applying the curve to every native
material does not qualify the source post path. On High/Ultra with post enabled,
`src/webgpu/post.ts` draws to the Three PassNode HalfFloat target, adds bloom, then
`renderOutput` applies the grade and output color transfer; vignette follows. The
Three187 WebGPU direct/no-post path also creates an internal HalfFloat linear
framebuffer and applies a separate output transform (Renderer.needsFrameBufferTarget,
_getFrameBufferTarget/_renderOutput). Both WebGPU paths blend HDR before grade;
the legacy WebGL per-material path is a separate policy. See rust-grade-output.md.
HDR scene target, transparent glazing composition, resize/device recreation,
fullscreen output resources, output encoding and HUD placement must agree before
admission. The current default grade has gain 0.52, filmic rolloff, highlight
desaturation, and elevation/weather LOOK. The inverse fog/dome colors deliberately
do not undo LOOK, as documented in source. Old grade, bloom/AO and motion blur remain
separate gates.

Full source lighting also requires qualified material closures and actual geometry
shadows, ambient openness, reflections/environment and local lamps. In particular,
the existing native avatar GGX helper is source-qualified, but its surrounding
closure is approximate: Three187 PhysicalLightingModel also removes Fresnel energy
from diffuse, applies DFG-based direct multiscattering compensation, and reduces
indirect diffuse by single/multiple scattering. A correct sun/sky snapshot alone
cannot establish that closure's parity. No lamp/window consumer or weather producer
is invented by this slice.

## CPU evidence

`scripts/rust-reference-lighting.mjs` executes actual source Sky.update, sunAt,
grade.lookAt and clouds.updateClouds with actual Three187 colors/light objects.
Only renderer exposure and shading uniform storage are inert collaborators;
performance.now is explicitly injected. It records source hashes and Node/V8/Three
versions. There is no browser, game, GPU, shader or scene-output execution.

The 2920 cases cover all hours across eight dates, source noon/DST boundaries,
fractional source dates, six weather/lightning states, both camera policies,
both curve modes, non-default tuning, and samples immediately around all mood,
LOOK, cloud and directional-light elevation thresholds. Tests compare every output
at 2e-12 relative-plus-absolute tolerance and repeat/reorder evaluations. A separate
thread-local allocation counter checks first/repeated/reordered 4096 evaluations
with zero heap allocations. These are CPU correctness/allocation results, not FPS
or complete Stage 8/native/browser acceptance.
