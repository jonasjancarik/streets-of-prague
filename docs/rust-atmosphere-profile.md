# Opt-in coherent atmosphere profile

`SourceProfile::BaseLightingAtmosphereNoPost` adds source depth fog and an optional
procedural dome to the current supported material families. BaseLightingNoPost,
its five-entry lighting layout, diagnostic background, legacy Stage2 draw path,
one output grade and display HUD remain available. This renderer checkpoint
changes no native flag, graphics/default setting, camera policy, host asset read
or source_sky producer. Device/native/lifecycle and performance acceptance remain
integration gates; CPU checks do not qualify High/Ultra or browser release.

## Host API and preparation order

Types live in `sop_render::shared_atmosphere`:

- `AtmosphereView::new(camera80, inverse_projection_f64, camera_world_f64, extent)`
  consumes actual column-major matrices and physical viewport extent.
- `SourceFramePacket::from_sky_frame(&SourceSkyFrame, look_enabled, view)` in
  source_scene derives Lighting128, Grade48, fog and dome from ONE frame.
- `Renderer::prepare_atmosphere(&CanonicalSkyTextures, &packet).await` returns
  private-owner ReadyAtmosphere; `install_atmosphere` installs it.
- Prepare the new profile's complete Scene, prepare its target, then install
  the Scene. Existing target/draw_source_frame signatures remain unchanged.

Prepare/install shared lighting and the existing complete foreground/material
kit first. Canonical pixels must pass [source admission](rust-sky-admission.md).
Install atmosphere before preparing its Scene. An installed Scene must be
deactivated before lighting/atmosphere/material/model replacement. Bank, NOISE
and all pipelines exist before readiness even if the first view has no dome.
First turns/view changes update data only.

The host supplies actual Core-camera projection/view matrices, with the SAME
aspect rounding, FOV, near and far as CameraUniform::new. View validation checks
finite centered perspective, proper rotation, eye, projection consistency and
finite far below 100000. The packet stores Camera80/extent; draw compares all
80 bytes and the target extent before any queue write. Window and independent
capture need their own view/packet. Off-axis/reflected/scaled or inconsistent
data fails. Pure off-axis rays do not qualify the avatar centered-VP normal path.
No DPI, viewport origin, half-pixel, FOV, near, eyeReach, street or showDome policy
is inferred. The host maps actual graphics/camera inputs into source_sky;
showDome remains independent of street/fog state.

## ABI and resources

AtmosphereUniform is 304 bytes:

|Offset|Data|Bytes|
|---|---|---:|
|0|Seven padded RGB colors: zenith/horizon/lit/base/disc/glow/dusk|112|
|112|Sun, shade, air|48|
|160|Fog RGB + zero padding|16|
|176|Fog near, far, enabled, showDome|16|
|192|Actual inverse projection|64|
|256|Camera world rotation, three padded columns|48|

Camera80, world44B/Actor68B streams and retained pose/skin/hatch formats stay
unchanged. The new profile's extended group 3 is:

|Binding|Resource|
|---|---|
|0|Existing Lighting128 uniform|
|1|Existing authored DFG RG16F|
|2|Existing clamp-linear LOD0 sampler|
|3|Existing cloud R8|
|4|Existing repeat-linear LOD0 sampler|
|5|Atmosphere304 uniform|
|6|Canonical 2760×1610 RGBA8Unorm bank|
|7|Source 256×256 R8Unorm NOISE|

DFG/cloud textures and both samplers are shared. Bank RGBA is straight data,
including directional alpha: no mip/flip/transfer. Bank uses sampler 2;
NOISE/cloud use sampler 4. BankReady is not writable: complete canonical
resources are required and the dome uses 1. Generic PreparedSkyTextures is not
accepted by GPU preparation.

Preflight requires actual/profile dimension at least 2760, filterable copyable
RGBA8/R8, group entries 8, worst family 5 fragment uniforms/6 textures/3 samplers/
4 groups. Default Portable2048 rejects; actual browser execution/limits remain
independent. Existing family pose/vertex and HDR format/extent budgets apply.

## Rendering and fog membership

HDR clears to SourceSkyFrame.plain_background. If explicit showDome is true,
one retained fullscreen triangle draws before geometry, with depth Always/no
writes, no fog and no blending. A clip-coordinate varying supplies actual
rasterizer NDC/pixel centers/top-left framebuffer conventions; the actual inverse
projection/rotation reconstructs the ray. Camera80.eye.xz supplies source over.
Source NOISE/bank/cloud reads use LOD0 and full skyAt composition returns raw HDR.
No dome means actual source plain background, not a diagnostic approximation.

All current supported 3D families receive one perspective-interpolated scalar
view_depth=vertex clip.w, actual source -viewZ for the admitted projection. Fog
mixes FINAL shaded+emissive RGB before transparent blending/grade; alpha stays.
Membership includes world/simple avatar/canopy Lambert, unlit tunnel/line cords,
opaque/glazing/emissive hatch, Standard avatar and Lambert phone. Actual source
constructors/material defaults are audited; unlit does not mean fog=false.
MASK/discard/derivatives stay intact. Disabled 100000-sentinel fog branches before
smoothstep: no equal-edge operation or substituted epsilon is evaluated; actual
camera far bounds its defined visible domain. Dome/output/HUD are excluded.
Missing glows/shadows/depth passes have separate fog policies and are unadmitted.

Opaque/MASK/unlit geometry follows, then glazing, then the same whole-scene grade
with one OETF into the compatible UNORM view and display HUD. Target resize and
capture behavior stays unchanged. DrawStats.background_draws is 0 for base/no
dome and 1 for a shown dome, separate from world/actor counts.

## Ownership, bytes and checks

ReadyAtmosphere carries RendererArc, installed-light token and its own token.
Install increments existing source generation and is blocked with a Scene
installed. Lighting replacement drops atmosphere; stale/foreign tokens fail.
Atmospheric Scene captures its atmosphere token; renderer/Scene/target and
generation checks apply at prepare/install/draw. Streaming/page arrivals preserve
generation. Recreation needs new Renderer-owned resources. Preparation is
transactional with both LIFO error-scope futures obtained before either await.

Additional GPU bytes are bank 17,774,400 + NOISE 65,536 + uniform 304 = 17,840,240.
Existing lighting 66,688 and Scene Grade48 are counted once. Named Renderer
retained_atmosphere_buffer_bytes/texture_bytes/bytes are included in aggregate
buffer/texture totals. Host-retained canonical pixel heap 17,774,400 and its
64MiB canonical decode regression remain separate CPU items. GPU preparation
retains no second CPU atlas. Frame packet upload 480B + Camera80 = 560B/4 writes,
before pose/HUD/page work. No per-frame binding/texture/pipeline/vertex resource.

Both profiles' family modules and complete dome entry validate with Naga.
Output/HUD shader strings are identical between profiles; baseline 3D strings
have no atmosphere declarations. Actual Three 187 matrices cover roll and three
physical viewport shapes. ABI fields, source fog defaults, format/cap rejection,
camera/extent/profile mismatches and disabled-fog edges are checked. 4096 first/
repeated/reordered frame/view/packet evaluations allocate no heap. Resource
preparation is native Send without running a device.

Actual device pipelines, fog/dome/transparency readbacks, wrong-owner/stale-light/
Scene/target checks, streaming, resize/minimize/capture/recreation and overhead/
TPV/eye views with real host inputs remain integration work. Star hash contraction,
source sphere/procedural-ray precision and exact zenith remain real GPU gates;
no epsilon/heading correction is invented. AO/openness, reflections/carCoat,
shadows/lamps, MSAA and full postFX/performance remain distinct gates.
