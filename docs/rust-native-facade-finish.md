# Native opaque facade finishes

The bounded Finish family retains Source grilleGlass (7), infill (10), precast
(14) and balconyGlass (16). It consumes the original facade-route positions,
normals, paint and 36-byte detail stream. The ordinary fallback remains available
under the same tile owner; no geometry is moved, duplicated or made transparent.

The real directed route has 146 grille-glass and 46 infill triangles on 2_1,
and 154 grille-glass and 22 infill triangles on 2_2: 368 total. Their additional
sidecars occupy 39,744 bytes within existing facade/ticket limits. There are no
precast or balcony-glass triangles in these two caches. Their Source branches
are implemented but this route cannot visually qualify them. The 2_2 infill
faces point east while the established route lies west; no separate close-view
infill acceptance is claimed.

## Actual material and retained ownership

`src/webgpu/buildings.ts` supplies the material rules: grille glass is
(.022,.032,.040); infill is vertex paint times .79 with the existing Source grime
gate; precast mixes paint luminance with (.66,.65,.60) by .55; balcony glass uses
(.16,.21,.24) for actual layer 125 and (.046,.070,.083) otherwise. All use the
same contact/wet attenuation and CloseRelief plaster normal as the existing
native Window material. Grille and balcony glass share the existing Source-derived
native window glow and street-strip reflection. Infill and precast do not emit.
This is opaque Lambert rendering, without a new PBR or transparency model.

The cold `prepare_native_finish` pipeline checks the actual Window/Display/Stone,
atmosphere and Renderer owners. `SourceFramePacket.with_native_finish` opts into
that coherent existing frame. The material uses the existing Window layout,
bind group, tables, plaster, noise, atlas, strips and atmosphere. It adds no
textures, buffers, bind groups, per-frame uploads, asset files or shipping flags.
Its pipeline/inline handles and driver compilation cost are separate from that
zero additional buffer/texture payload. No budget is raised. Cold failure or
missing kit retains the real FlatLit geometry and an explicit error.

The Main cold/capture/window paths use the existing `lighting::sky_frame` chain.
Status and capture expose `finish_material` readiness, errors, chunk count,
inline CPU bytes and shared-resource/zero-payload diagnostics. DrawStats reports
`world_finish_draws` and `world_finish_fallback_draws`. GPU recreation prepares
a new owner-bound pipeline while retaining original CPU facade data. This does
not change the R1 source capture or physics pipeline. Local lamps/shadows and
the existing native window-glow/lighting scope remain open visual limits.

## Ordinary observation

```powershell
node scripts/rust-route-smoke.mjs --binary=ABSOLUTE_NEW_QUALIFIED_EXE --fast --finish-check --device-loss --seed-profile=docs/evidence/rust-traffic-smoke/1796057010397-45272/profile --facade-cache=.codex-attachments/cache/facade-directed-route
```

The observer audits the original route cache and targets a genuine layer-55
grille pane at render position [8.444870,15.312078,179.209971], 7.479833 m from
the default walker. It captures TPV, actual pedestrian Eye and normal 100 m
overhead, checks actual submitted draws/fallback, then restores the real walker
heading through ordinary Eye/orbit controls before continuing the established
Physical route. It does not warp the actor, insert geometry or change the weather.
The result and failure context include the source hash/audit, observer hash and
actual heading/position receipt. Recovery must retain readiness and actual draws.

Focused checks cover Naga validation, unchanged shader resource bindings, all
17 primary-kind membership, the two real route caches and affected strict Clippy
and shared Render Wasm. Root owns game/GPU execution and inspection for readable
glass, normals, seams, missing/fallback draws and recovery. No cross-backend pixel
identity, performance or full facade/visual release qualification is implied.

## Connected native qualification, 1 December

Root receipt `rust-playable-route/1796151236950-15580` passes on immutable
`a5a20c71` (source `fec4db82`), R1 compiled but unrequested. Five selected TPV,
actual pedestrian Eye, normal overhead, recreated and resumed views were reviewed.
The genuine layer55 grille pane at7.479833m is visible with its retained bars and
dark glass. The32 material chunks use40 inline CPU bytes and no new GPU buffer/
texture payload; actual readiness survives GPU recreation and fresh resume.
Normal overhead retains the coarse geometry. Source heading/position restoration
and the full walking/Physical2_1→2_2/return/settings/save/fresh route pass with
zero collisions and clean child cleanup.

The silent fixed-step observer advances212.383 simulated seconds in11.382 command
seconds, about18.7×. This is correctness throughput, not FPS/audio acceptance.
The actual route contains grille glass and infill only; infill is not separately
close-viewed. No precast or balcony-glass visual acceptance, complete lighting,
full facade parity or stage closure is claimed.
