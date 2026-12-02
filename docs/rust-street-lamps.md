# Mapped street lamps and night lighting

This opt-in `--stream --source-atmosphere` slice prepares the actual map's
`lamps.bin.gz` survey and genuine Source lampmodels.ts geometry. It adds mapped
pole, wall, gas, globe, hung and parapet model resources, source low/high light
pools at shadow level0, and the original up-facing head glows. It is not complete
night-light parity. Generated street/path fill, cables/banners, dynamic vehicle
headlights, source posts/loose collisions, light cones, scene/model reflections
and close shadow maps remain required follow-ons.

The first usable profile is Ujezd. Its bbox excludes the first Charles Bridge
pier, so Source placeBridge returns NO_BRIDGE. A map containing that pier is
explicitly unavailable until actual Source parapet relocation/rail-foot alignment
is installed. No unrelocated bridge poles or silently dropped rows are admitted.
That whole-Praha refusal is a material follow-on, queued before headlights.

## Source and placement

The CPU-only canonical exporter executes the existing seven overview and four
close constructors, preserving their36/44B streams, vertex colours, original
origins and material groups. The embedded SOPLAMP1 gzip is104,312B; decoded
1,142,187B, of which1,136,400B is geometry. SHA256:
`704a0516d1f1eeb5711f1f0a572369eb4b530d5cdcea436c1011795647bd672a`.
The descriptor records LF-normalized source hashes, Three187, the original
palette/POOL/wear/close material settings and each part's groups/bounds/hash.
The procedural source/Three use the existing project/Three license notices;
this introduces no newly downloaded asset. Canonical gzip is binary and generated
text uses LF. No runtime Node, constructor evaluation, fetch flag or new external
texture is needed. The existing packaged map is copied whole, including lamps.

Actual Ujezd contains1302 survey rows, with original row identities. Kind9 becomes
Source HUNG7; its separate cables remain open. The Source100m cell order, strict
square gather and first5600-row source cap are retained. The immutable survey
owns an explicit GraphBudget charge and a Weak MapIndex identity. Its retained
MapIndex shell is conservatively counted; it does not pin the map payload.

Placement requires real terrain BEFORE kerb drop (`World::lamp_terrain`), and all
declared bridge grids before proving NoDeck. Source deckAt scans radii0/2m, or
0/2/4/6/8m for floods, in the original angular order; smallest positive bridge
level is sampled. Missing/off-tile/nonfinite data stays pending, never ground0.
Facing uses actual live drive graph insertion order, skips tunnels and applies
Source's strict nearest-segment30m test. The bounded gather scan is equivalent to
the50m expanded-segment grid for the winning segment; no unrelated nearest-road
rule is substituted. Heights, support, ground, Source IR and gameplay are unchanged.

A small private ViewOrigin uses actual actor velocity/look lead, Source dt4
smoothing and height spring, actual zoom/FOV/aspect, genuine Photo target, scene
epoch and accepted camera dt. It never writes Game/camera or creates a clock.
Gather caching uses the existing host performance time, movement25m and3s cadence;
night/flood strength uses the actual Source Clock/sky snapshot. Zero camera dt
holds the view spring during pause/suspend. Model/halo upload follows actual
gather changes; pools use the current actual frame. Weak World-owner changes and
navigation revision invalidate placement. No hidden World payload pin is retained.
Root's newer tram15 frame must supply its real passenger origin/velocity,
heightWanted125+(actual speed-up scale-1)*12 and lead.5 at integration; Source
scale here is ride.speedUp, not figure scale. Metro uses its actual Picture.

## Retained resources and lifecycle

Atmosphere group3 preserves bindings0..7 and adds uniform8, low/high1024 RGBA16F
textures9/10 and clamp-linear sampler11. Both maps are created and cleared black
before any material can bind them. Day/pending/disabled frames use on0. Format
render/filter/additive capabilities and aggregate limits are checked cold.
The two maps cost16,777,216 GPU bytes ONCE; their frame uniform costs32B.
Model geometry plus fixed source-cap instance/pool/glow buffers and the two layer
uniforms cost3,477,552B. Thus this shared kit adds20,254,800 GPU bytes, accounted
through Renderer aggregate buffers/textures. It is not charged once per tile.
It does not change96MiB source packets,768MiB cache, support or IR limits.

CPU source decoder caps are2MiB encoded/262144 rows/16MiB preparation/20M work;
models are2MiB decoded/512KiB encoded/8MiB preparation. Native fixed picture
storage, including up to64 Weak World shells, is capped at8MiB and allocated only
for the requested profile. The canonical mesh role list sizes the actual seven
4000-instance overview batches and four20-instance close batches. Only20 close
lanterns total are selected, within40m and street view. All caps/refusals are explicit.
Readiness/source hash, pending rows, work, bytes, owner/camera origin and actual
render counts are diagnostic. There is no per-frame IO, Vec growth, texture,
resource or binding creation. Driver/compiler allocations remain device-owned.

All atmospheric Lambert/PBR and existing facade families share the same maps;
Basic tunnel finishes remain Source-unlit. Pools use separate map-only bindings,
so a texture is never sampled while attached. Source roofs/wall ceiling, reach,
linear colours and weighted ground height are preserved. Model materials retain
worn Lambert; close gas bodies use the existing Source Standard closure,
roughness.52/metalness.18 and genuine two-texel mantle mask semantics; panes keep
Source Phong/.18/no-depth-write. Head glows remain horizontal FrontSide additive,
fogless, not invented eye-facing flares. Shadow blockers/occlusion are not fabricated.

Renderer/atmosphere identity and sample count are checked before uploads. Recovery
recreates valid maps/banks and reuploads retained CPU pictures. Scene changes and
actual map replacement reject stale inputs. Optional unsupported/missing survey
pictures have explicit status and black lighting fallback; no lamp collision index
is installed, so there is no invisible new barrier. The source lamp registry and
Rapier lamp contacts are separate required work.

## Validation and ordinary scenario

CPU source model inventory/material/bounds/tamper and actual survey order/budget
retirement checks passed. New model/pool Naga and existing stone/display/windows
prefix/finish/fog checks passed during development. Native rapier-feature host
composition passed. The actual Home packet/lifetime carrier now passes both
cases (0.12s); its initial stale-build failure stays preserved. Narrow strict
is pending at integration; Root owns the final merged strict,
release/shared-Wasm and all real GPU qualification. No lane GPU/audio/performance
claim is made. Local logs remain under `.codex-attachments/lamps`.

Run after Root's compatible build:

```powershell
node scripts/rust-street-lamp-smoke.mjs --binary=ABS_FROZEN_EXE
```

This isolated, PID/log/size/time/fixed-step bounded runner uses a real manual
Foot save, changes ONLY its clock to22:00 and validates it through Source. It
resumes without `--at`, observes actual pole1085 near[2.7,-184], ordinary walks
to the real footway by hung1272, captures Eye/TPV/normal100m top, holds pause,
recreates GPU, returns, manually saves and fresh-resumes. The actual bank heights
are camera aim references; no actor, head, light, support or phase is injected.
Six meaningful pictures need Root's visual review. It checks source hashes,
actual models/pools/glows/two map passes and qualified Foot/camera support.
It does not qualify audio, FPS, all seven models visually, headlights, close
shadows or full-city lamps.

Main integration is additive: one LoadedMvp source result after metro_source,
three App fields plus the requested-only State, source model preparation after
install_atmosphere, update after actual camera/lighting, capture with dt0, packet
opt-in and status/capture diagnostics. Keep newer Foot/starter, tram whole-frame
camera, SourceOverlays/Metro/Satnav and credit/Streaming lifecycle code. No Page,
TileJob, Streaming, source geometry or physics edits are part of this slice.

Root's compatible tram integration uses actual seated Walker position/velocity,
the passenger lead0.5 and `125 + (ride.scale - 1) * 12` overhead reach. The
existing outer camera dt advances the private view origin once per real frame;
GPU capture uses dt0. It adds no gameplay movement or simulation clock.
