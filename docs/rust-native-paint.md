# Native Source facade paint, canvas and winter window boxes

Source facade kinds 11 (shopPaint) and 12 (canvas) now retain their genuine
facade/detail/sky stream and use their actual material. The existing directed
route contains 28,075 selected triangles on 2_1 and 24,568 on 2_2: 52,643 total.
30,304 are real Source FLOWERS-tag7 window-box plant triangles. The nearest
front-facing box is [8.281350,17.780946,184.554820], 5.608859 m from the default
walker, with original green RGB (.049707,.144128,.025187). None is newly placed or
reshaped. Extra 36-byte sidecars total 5,685,444 bytes for these two tiles;
indices/chunks/owners stay within existing conservative facade/ticket budgets.

## Shared source input, no guessed season

src/weather.ts share sets BARE=max(1-season.leaf,now.cover). Existing native
Progress owns the actual season_day and Weather conditions. Native
lighting::paint_input reads those same current immutable fields, uses the real
Season::at result and constructs checked NativePaintInput. It has no new timer,
weather owner, random draw, storage write or fallback date/season. Invalid or
missing source values refuse the paint opt-in and expose input_error; the existing
fine geometry remains its explicit FlatLit fallback. Existing mandatory sky/ground
readiness rules are separate and unchanged.

NativeWindowFrame's previously unused parameters.w carries the actual BARE
value only after SourceFramePacket.with_native_paint opt-in. The old constructor
and lighting::sky_frame remain unchanged; sky_frame_with_paint adds the optional
checked input to installed native callers. Wet, CloseRelief, room-detail and cut
fields keep their exact previous bytes. Other shaders do not read parameters.w.
The cold, capture and ordinary draw paths sample the same actual current Progress
state as wetness, after the existing weather update. No event-thread parsing/IO
or per-frame allocations are added.

The new shader uses Source vertex paint/canvas, contact/wet, CloseRelief*.16
plaster normal, sky AO and current native Lambert/cloud/fog. Only actual kind 11
with abs(detail.w-7)<.5 mixes to Source earth colour(.20,.15,.11) using BARE.
Thus real winter or snow-covered plants match Source instead of remaining green.
There is no invented foliage palette, disappearance or shape/scale edit.
Source local lamps/shadows/full visual parity remain current-profile limits.

The retained pipeline shares the exact Window material group/frame/layout,
plaster/atlas/tables and Stone/atmosphere. There is no new GPU texture, buffer,
bind group, asset, runtime file or packaging flag. Cold pipeline/inline handle
and driver/compiler costs remain separate from zero additional payload. World
partition retains original winding, ordinary overhead coarse geometry, and a
real indexed fallback; no R1 physics/builder is changed.

## Readiness and focused observation

Status/capture paint_material distinguishes kit ready/error from input_ready/
input_error and exposes actual season_day, leaf, cover, BARE, inline CPU bytes,
shared resources, zero GPU payload and chunks. DrawStats separately records
world_paint_draws/fallback. A valid input alone is not proof of a draw.

Focused checks exercise actual native Progress winter, summer and snow, invalid
season fallback, preservation of old Window fields/constructor, actual Source
shader/Naga, 17-kind membership and both existing route caches. Strict affected
Clippy and shared Render Wasm are required. No numerical/render corpus or lane
GPU/game/performance run is used.

```powershell
node scripts/rust-route-smoke.mjs --binary=ABSOLUTE_NEW_QUALIFIED_EXE --fast --paint-check --device-loss --seed-profile=docs/evidence/rust-traffic-smoke/1796057010397-45272/profile --facade-cache=.codex-attachments/cache/facade-directed-route
```

This copies genuine Source-validated foot/noon data; it does not change season,
weather, position or geometry. It requires the actual shared input to describe
winter BARE, looks at the real tag7 box in TPV/foot-eye and normal 100 m overview,
restores actual heading via Eye/orbit, then continues the established Physical
route. Result and failure context retain actual source audit/colour/tag, observer
SHA and returned season/cover/BARE plus heading/position receipt. GPU recovery
must retain actual inputs and material draws. Root still reviews visible winter
box paint, normals, seams, missing/fallback draws and ordinary pictures; no
pixel-identity, new performance or release qualification is implied.

## Connected native qualification, 1 December

Root receipt `rust-playable-route/1796149659503-27864` passes on immutable
`61fe6d4d` (source `f1a83fdf`), R1 compiled but unrequested. Actual Progress
season_day334, leaf0 and cover0 produce BARE1. The real tag7 flower-box target
at5.61m has17,520 tagged triangles in tile2_1. Five selected TPV/pedestrian Eye/
normal overhead/GPU recreation/resume views were reviewed: winter boxes retain
their geometry and use Source earth colour rather than summer green/flowers.

The frame reports76 material chunks,40 inline CPU bytes and no additional GPU
buffer/texture payload. Eye draws5 paint groups with0 fallback; normal100m
overhead excludes fine material draws. Actual season/weather input and retained
resources agree across GPU recreation/resume. Heading and player position are
restored before the ordinary walking/Physical2_1→2_2/return/settings/save/fresh
route, which passes with zero collisions and two clean exits.

The silent fixed-step check advances212.383 simulated seconds in10.788 command
seconds, about19.7×. This measures correctness-command throughput, not FPS,
audible quality or complete visual/stage acceptance. The independent failed R1
contact/rest receipt on this same binary remains failed and preserved.
