# Native windows and joinery

`FacadeFamily::Atlas` admits source ordinary glass1 and joinery5. The original
cache v1 already contains their complete44+36-byte streams; apply_families now
partitions them alongside stone/display. Other kinds retain normal fine FlatLit
draws. All typed chunks have44/index fallback and share the existing complete
parent/tile commit. No roof, parent, unimplemented kind or auxiliary is hidden.
Legacy apply/StoneChunk and frozen stone probes/shaders remain unchanged.

`CanonicalFacadeAtlas::decode(color_webp, mask_webp)` authenticates the two
original public files before decoding. The native canonical decoder assembles
144 layers256x512, replacing alpha with the mask's RED channel. There is no image
rescale, row flip, RGB premultiplication or colour transfer on the CPU. Source
DataArrayTexture is flipY=false and sRGB; RGB EOTF occurs once through the GPU sRGB
array format, with independent linear alpha. Source's HTML/Canvas2D image path and
this Rust canonical decoder are separate implementations; browser/native byte
identity is not asserted or used to block the connected material checkpoint.

One host-owned immutable Arc retains75,497,472B base pixels (+24B owner) for device
recreation. Colour and mask decoder scopes run sequentially. Explicit caller and
output buffers are preflighted; the measured canonical requested-heap peak is
165,912,508B +1,859,822B borrowed encoded overlap, below256MiB. This is a known,
authenticated payload regression and logical-buffer contract, not an arbitrary
WebP decoder/process-RSS guarantee. Original assets are unchanged.

`prepare_native_windows(&atlas, &frame).await` runs AFTER Stone+Display+Atmosphere
and BEFORE SourceScene. The resource owns a144-layer Rgba8UnormSrgb array, full10
levels100,663,488B, clamp/trilinear/aniso8 sampler,32B frame buffer and2176B of
actual source layer tables. GPU payload is100,665,696B, excluding opaque driver/API
objects. Plaster, reflections, transforms320, cloud/noise/atmosphere are reused and
counted once by their existing owners. Layer mips use the literal source shader,
1296 cold previous-level passes, one temporary4B noFlip uniform and no bundles.
The conservative cold GPU envelope also charges one75,497,472B upload staging
payload, totaling176,163,172B with retained buffers, below256MiB; opaque driver/API
allocation and process RSS remain separate.
Actual array-layer, format/filter/anisotropy/binding/size/sample caps must pass;
the original12288-high source sheet is never a GPU texture. Error scopes, a30s
bounded completion wait and the real device-loss latch precede Ready. SourceScene
generation and renderer/atmosphere/stone/display owner checks prevent stale reuse.

Build `.with_native_stone(...).with_native_display(close_relief)?`
`.with_native_windows(room_detail)?` from one actual source snapshot. Native uses
the supplied camera, wetness, shared window occupancy and sky, with explicit room
detail. One additional32B retained write occurs when the optional kit/frame is
present; no frame-time geometry/resources/bindings/pipelines or heap allocation.
Separate atlas draw/fallback/chunk and byte counters describe the active path.

Both kinds use actual source facadeModules layer selection, source textureGrad
coordinates and packed storey/rows/look, authored colour/mask/two-tone treatment,
wet/contact/skyAO, plaster relief, Lambert lighting/cloud attenuation and fog.
Actual layer tables are generated into a dense read-only uniform, avoiding local
per-pixel table initializers. Joinery remains exactly nonemissive. Glass retains
source cloth/parallax treatment, source room/occupancy/dark-mask/night glow and
the existing real reflection-strip/sky terms. The source shader's sinusoidal
choice stays literal; there is no backend precision tuning. Ordinary rendered
glass panes are vertical source wall geometry; roof-window glints belong to the
separate roof family. Ordinary driving Eye still follows the source chase policy;
no XR/cabin adaptation is part of this change.

Focused CPU checks execute20 actual source material-choice/room cases, compare
the parsed production WGSL room helper, prove joinery nonemissive, regenerate
source tables, validate Naga/layout/caps, zero heap snapshots, Send preparation,
canonical decode bounds, real route caches and existing display/stone/source-scene
regressions. The integration owner qualifies real noon/dusk/night TPV/eye/top
views and loss/recreation. Full facade/masonry/material coverage, lamps, geometric
shadows, full reflections/coat, AO/openness, postFX and performance remain separate.

## Connected native checkpoint, 30 November

The integration owner ran the actual streamed Prague traffic route at noon and
night, including eye, TPV, overhead and real GPU destruction/recreation. Local
records are `docs/evidence/rust-traffic-smoke/1796060123411-35680` (noon) and
`docs/evidence/rust-traffic-smoke/1796060529516-29544` (night), both binary SHA-256
`9927b64f8b64745b56a6c4e9b148e3f2ee05bd365269d703cdb34ce86f1652ed`.
Noon was seeded through an isolated real source save with only `clock` changed
to 43200; no user profile or native time-jump command was involved.

Each capture reports 80 prepared atlas chunks, 75,497,496 retained CPU bytes and
100,665,696 GPU bytes. Eye and TPV submit 59 actual atlas draws with zero atlas
fallback; the overhead view submits zero atlas draws. Recovered captures again
submit 59 with zero fallback and retain the ready atlas owner. These are actual
installed material/draw and lifecycle receipts, not whole-facade pixel parity,
complete scene coverage or performance measurements. Dusk and the remaining
lighting/material/release scenarios still require their own evidence.
