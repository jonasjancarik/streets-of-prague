# Native Source asphalt (partial ground appearance)

The native Source frame applies Source `pAsphalt` (pattern 1) to actual
`roads.road` polygons. It preserves current ground vertices, ordering, normals,
render roles, support, colliders and pristine physics capture. The existing
material ranges carry the producer's actual polygon kind through stair cuts,
tunnel clipping, RenderParts and chunk partitioning. No color/nearest-road
inference selects the material. Setts, paths, asphalt pavement, bridges and
tunnels retain their existing materials.

The shader uses Source's linear `#626264` base, four-octave noise, cracks and
derivative fades, broad variation, close four-metre aggregate/normal scan,
far-view GRIT, wet darkening/puddles and snow/clearing. Weather inputs are the
same current Progress snapshot: wet, cover, `1-cleared`, rain and weekly clock.
There is no new timer. The real street-camera flag selects close scan; normal
100 m overhead uses the Source far branch. Photo must pass its actual
`render_life_size()` / street flag (false), independently of detail selection.

This is **partial appearance**, not the complete Source ground pass. Per-tile
relief/sky-view masks and scene/lamp planar mirrors are not installed. The
shader uses Source's existing no-relief broad formula and current native shared
Lambert/cloud/sky/fog lighting; `relief_skyview_ready` and
`scene_lamp_mirrors_ready` remain false. Native forward depth is unchanged.
No terrain height, layer mask, collider or collision readiness is fabricated.

## Genuine resources and ownership

`public/street-asphalt.webp` is the actual 1024² RGB Source scan, 479,190 bytes,
SHA256 `caf2dbabd105ca20946ea8eb4d0a420c81da8bed70b69d3d100ce1e93ac1ef30`.
The canonical decoder authenticates bytes before WebP allocation, rejects
animation/other layouts, and implements TextureLoader's flipY=true without
color conversion. It reuses Render's existing image dependency.

`node scripts/rust-generate-ground-grit.mjs` executes only the actual Source
`GRIT_M`, `GRIT_SIZE` and `GRIT` initializer from `src/shading.ts` using the
installed Three 187. No game, browser, GPU or network is involved. Its embedded
`SOPGRIT1` output has complete source/producer/raw/cache hashes and bounded
metadata/deflate framing. Source's RG8 channels, flipY=false, linear mips,
512 m repeat and distinct broad grime/stain channels remain intact. Cache SHA:
`93695114fab9d5aa2ffd5d877901ff68183bcdcbbf54d0ab1939d6105fb3730e`.
Source/Three credits and licences still apply; this creates no release claim.

Since 24 December 2026 both pictures are Rgba8Unorm: the lawn's sheet (`assets/ground/lawn.py`) lies in
the scan's alpha and in two new channels of GRIT. Before that, scan and GRIT used raw Rgba8Unorm and Rg8Unorm **through capability checks,
allocation and every mip destination**. The scan repeats with linear filtering,
trilinear mips and anisotropy 4; GRIT retains anisotropy 1. Existing Source noise,
light, clouds and atmosphere are shared rather than cloned.

Cold requested heap allocation measured 9,437,184 bytes (256 allocations),
including both decoded arrays; the 479,190-byte encoded scan brings it to
9,916,374 bytes, inside the explicit 10 MiB CPU preparation envelope. Warm
preparation is checked under the same envelope. Unique retained pixels are
6,291,456 bytes (plus fixed owners/Arc headers). GPU textures total 8,388,606
bytes including all 11 mips, plus one 48-byte uniform. Logical GPU/upload
preparation overlap is 14,680,118 bytes, bounded to 16 MiB, separately from the
CPU decode envelope. These are payload/requested-allocation bounds, not driver
or compiler heap guarantees; existing global/tile caps are not increased.

The actual CPU Arc survives GPU reset. Each new Renderer cold-prepares its own
textures/pipelines and checks the actual shared atmosphere/Renderer owner and
scene sample count before drawing. There is one 48-byte uniform write per
asphalt-enabled Source frame, no per-frame material allocation, asset IO,
texture creation or tile geometry clone. The optional kit failure retains
ordinary vertex-color ground with explicit status and fallback draw counts.

## Connection and qualification

`Renderer::prepare_native_asphalt(&Prepared, actual_scene_samples)` runs before
SourceScene preparation. `SourceFramePacket::with_native_asphalt(Input)` opts
in a validated actual weather/street snapshot. The native child prepares once
with bounded asset reads and a blocking decode worker; Main retains the Arc for
GPU recreation. Source-atmosphere streamed scenes admit it independently of
fine facade readiness. Status/capture expose `asphalt_material`, ready/input
errors, bytes, actual asphalt chunk count and the two open-pass flags.
`capture_draw.world_asphalt_draws` and `world_asphalt_fallback_draws` count real
submitted draws. Existing material-chunk statistics add Asphalt at index 3.

CPU checks cover the real decode/allocation envelope, integrity refusals, full
Naga shader validation and source-frame input rejection. Actual Ujezd 2_1
preparation gives 20 asphalt chunks in both ordinary and captured profiles;
real road point (-1,-160) is marked, genuine sett point (-62,-62) stays unmarked.
This does not qualify GPU output or frame rate: Source asphalt uses multiple
noise/scan reads across a large visible surface.

The owned route observer is:

```powershell
node scripts/rust-route-smoke.mjs --binary=ABS_FROZEN_EXE `
  --seed-profile=ABS_GENUINE_NOON_PROFILE --facade-cache=ABS_ROUTE_CACHE `
  --fast --fast-control-batch=6 --asphalt-check --device-loss
```

It audits the real polygon/asset hashes, looks at actual road (2.7,-180) from
unchanged default on-foot start, captures ordinary TPV/Eye/100 m top, restores
actual heading, then runs the existing Physical route/save/settings/fresh load
and GPU recovery checks. Result/failure receipts retain source and observer
hashes. Root must review readable aggregate/wear, seams, normals, far patterns
and recreated views. No cross-backend pixel identity or performance claim.

The Windows runtime whitelist includes the real scan; GRIT is embedded in the
future executable. Existing frozen packages are unchanged and gain no retroactive
closure/qualification claim. No new launcher flag is needed.

The first asphalt observer receipt `1796159204024-7632` remains failed: its Eye
height assertion read a nonexistent top-level capture `ground` field. Actual
capture support was present (`game.walker_support.gz` 12.4596310011948,
walker.z 0, camera Y 14.2096310011948: ordinary Eye height 1.75 m). The observer
now requires finite captured support, walker offset and eye height, as well as
actual on-foot Eye view; missing fields refuse rather than defaulting to zero.
No native or shader change is needed for this correction. The actual run had
48 asphalt Eye draws and zero fallback; full visual/lifecycle review remains
Root-owned and the earlier failed receipt is preserved.
## Connected native qualification, 1 December

Combined receipt `rust-playable-route/1796159295728-27320` passes on immutable
`2bb49d77`/source `a34f7b09`. Five selected actual-road TPV/Eye/normal overhead,
GPU-recreated TPV and fresh-resumed TPV images were reviewed. Aggregate/wear is
visible at pedestrian height and normal TPV, with the far branch at100m. No
missing road, visible seam or broken normal appears in these selected views.
Plain paving, coarse distant geometry, local lighting and the documented
relief/sky-view/scene-lamp mirror gaps remain unqualified.

Actual submitted asphalt draws are44 TPV,48 Eye,8 overhead and51 each after GPU
recreation/fresh resume, all zero fallback. The ready bank reports208 resident
asphalt chunks,6,291,504B retained CPU and8,388,654B GPU. Counts are actual work,
not performance gains. The Photo image/export uses its separate Source street
policy while retaining real fine facade detail; the Home contact shade regression
also passes in five reviewed views, with the neighboring optional refusal intact.

The full ordinary walking/timed boarding/Physical streamed return/settings/
GPU/save/fresh route has zero collisions. Commands advance219.367 simulated
seconds in11.751 command seconds, about18.7×; this muted fixed-step run qualifies
neither audio nor frame time. Source wet/snow/rain appearances need their own
visible checks; the accepted images are the genuine clear-noon profile. Earlier
observer failures remain unchanged rather than being relabeled passes.
