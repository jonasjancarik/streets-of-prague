# Native source display panes

The first live family is source `F_SURFACE.display` (9). Ordinary glass is1;
kind5 is joinery. Those still need the actual facade atlas. No colours or UVs are
invented for those missing families.

The original cache v1 retains complete primary geometry and all36-byte facade
attributes. `apply_families` partitions display9 as well as stone2–4, with every
other kind still on the fine FlatLit path. `FacadeChunk { family, geometry }`
wraps the existing StoneChunk; each typed chunk keeps44-byte Vertex/index streams
for FlatLit fallback. Normal and typed uploads share one ticket and commit. No
parent becomes street-only until every primary buffer is present; no duplicate
pane or missing triangle is introduced. Legacy apply/StoneChunk remain available.

Display9 is opaque Lambert (alpha1, depthWrite, LessEqual, back-face culling), with
the actual source shutter base and contact/wet darkening, plaster normal relief,
skyAO, cloud attenuation and depth fog. Emissive terms trace the shallow shop
interior, sample actual shop stock, add the actual street strip/sky reflection and
apply source Fresnel/night/shutter decisions. This is not transparent blending.

`CanonicalDisplayTextures::decode(shops, strips, max_dimension)` checks exact
original length/SHA256 before decoding the two public WebP assets. It retains
7,864,320B of base pixels (+48B owner), reversed once for TextureLoader flipY=true;
RGB remains encoded sRGB, alpha remains independent/unpremultiplied. GPU resources
use Rgba8UnormSrgb, trilinear sampling and literal Three187 previous-level mip
passes. Shops clamp/aniso4; street strips repeatS/clampT/aniso1. Eleven levels per
texture total10,485,744B. The original CPU decode measured13,828,924B requested heap
peak +531,490B borrowed encoded overlap, below the canonical64MiB regression bound.
This authenticates known payloads; it does not assert an arbitrary WebP decoder
scratch bound or browser/native pixel identity.

Call `prepare_native_displays(&assets, &frame).await` after installed lighting,
atmosphere and stone, before preparing SourceScene. It derives1/4x samples from
stone, validates any already installed scene, actual format/filter/downlevel caps,
and uses the renderer's real loss signal/scopes/30s bounded preparation wait.
There are20 cold mip passes, two transient4B noFlip uniforms and no render bundles.
Plaster, transforms320 and shared atmosphere/noise/cloud resources are reused;
they are counted once by their existing owners. New retained GPU payload is
10,485,776B including the32B display uniform, excluding driver/API metadata.

Build each frame with `.with_native_stone(...).with_native_display(close_relief)?`
on the SAME source atmosphere packet. The optional NativeDisplayFrame derives
wet/cut from stone, uses shared lighting window occupancy and atmosphere
horizon/zenith, and validates camera/light/snapshot identity before frame writes.
One retained32B write is added when the kit/frame is ready. No frame-time geometry,
pipeline, resource, binding or heap creation is added. Replacing lighting or
atmosphere retires both kits; device recreation reuses the host-retained CPU bases.
Separate display draw/fallback/chunk counters and retained-byte accessors describe
the actual path; installation also invalidates an older prepared SourceScene.

Focused CPU checks execute actual source callbacks for24 explicit sampled-input
cases, prove overwritten atlas/old-glow independence, compare shutter/base/room-ray
helpers through parsed production WGSL, validate Naga/layout/caps and zero-heap
frame construction, and measure canonical decode overlap. Root owns real Vulkan
day/dusk/night TPV/eye/overhead route and loss/recreation acceptance. Complete facade
atlas materials, local lamps, geometric shadows, full reflections/coat, AO/openness
and full postFX remain separate work. No FPS or whole-scene parity claim follows.
