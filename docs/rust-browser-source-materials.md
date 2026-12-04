# Browser Source material consumer

`rust-host/index.html?world=source&materials=source&backend=webgpu` selects the
actual shared Source HDR/material consumer. `backend=webgl2` requests the same
profile with explicit device-format/limit checks. B1 and plain `world=source`
keep their existing paths. This opt-in profile is not full browser completion.

The connected preparation requests the real Shell/roof producer for each page,
then installs the canonical sky, GPU plaster mips, stone, displays, full144-layer
facade atlas/windows/roof, asphalt, mosaic pavement, setts and tunnel finishes.
No authored atlas is substituted or downscaled. Page publication remains atomic:
normal and typed facade streams must both finish under the existing4MiB upload
budget. Missing requested Shell inputs refuse the candidate rather than hiding
coarse geometry. Source save/import still uses the shared Game/Session and real
indexed destination support.

`source_host::Input` is a thin shared adapter around the existing Source solar,
atmosphere and material math. Native passes the same clock, season, weather and
visual phase as before. Browser uses its actual Session and accepted fixed-step
Game elapsed time. The material pass owns one HDR/depth target and uses the
existing Source output conversion. It adds no Post/AO/reflection implementation.

`SourceActors::PortableCanonical` explicitly uses the actual `figures.glb` and
`cars.glb` foreground assets already admitted by the browser host. The strict
`NativeDetailed` default retains formed Hatch/Rocketbox requirements. Portable
actors use the shared HDR and caster paths with the same Game identity and pose;
this is not qualification of the still-required detailed/meshopt browser path.
Off-axis Source material XR is explicitly unavailable; B1/plain Source XR is
unchanged and the material mode cannot silently fall back to its legacy pass.

## Ownership, acknowledgement and resource admission

Decoded pixels remain charged to the Source cache for device recovery. GPU kit,
current/candidate targets, actual foreground resources and pending tile pages
share the existing512MiB World-tile admission; this is not a global renderer or
RSS claim. The32MiB GPU-preparation CPU allowance covers handles, shader/pipeline
construction and small completion/timer state. The separate4MiB retained handle
allowance is charged with canonical pixels. No device-ready declaration is based
only on submission.

The identical GPU mip passes run on both targets. Native retains its bounded
submission wait. Wasm awaits the actual Queue completion callback, polls GLES
nonblockingly, yields to the browser and verifies the same device/loss owner and
30s deadline. Error scopes are popped LIFO before awaiting. The final complete-kit
acknowledgement includes tunnel/canopy/target writes before cold upload credit is
released. Device loss or failure never publishes the candidate.

Resize prepares and funds a complete replacement target before changing canvas
extent/current target. JS gates synchronous input/status consumers during that
mutable GPU await. Recovery preserves Game, settings, clock, saves and decoded
pixels; it drops the old device and rebuilds the exact retained pages/materials.
Source tile IO remains in the existing owned job, outside a WebGame mutable
borrow. Stale/cancelled source results keep exact ticket/scene validation.

Actual canonical preflight,960x640 target (bytes, not browser heap measurements):

| Owner/overlap | Bytes |
| --- | ---: |
| Decoded material pixels |124,008,496|
| Foreground canonical Model/HUD CPU |18,810,326|
| Atlas cold child plus preceding retained inputs |295,712,576|
| Fixed material/atmosphere/tunnel/canopy GPU allowance |322,009,430|
| Foreground GPU construction overlap |33,823,248|
| All three normal+facade pages |17,774,100|
| HDR/depth target |7,372,800|
| Full atlas Queue staging |75,497,472|
| Whole cold GPU bound |456,477,050|

The real2_1/2_2/1_1 Shell/roof preflight retained11,131,482 /14,407,875 /
13,622,345 CPU bytes and complete aerial/pot/chimney/dormer streams. Material,
foreground, all three Worlds,384MiB cold worker and the additional36MiB handle/
GPU-preparation allowances total622,382,444 CPU bytes before the existing small
map/page metadata charges. All runtime reservations still check actual capacity
against768MiB. Exact dimensions and current page counts can explicitly refuse.

## Focused evidence and combined device scenario

Actual shared canonical decode and three real Shell/roof producers passed.
Affected Render/Web strict Wasm metadata and modified JS syntax checks passed.
NativeDetailed/default, locked Cargo/link/bindgen and actual device validation
belong to the next combined integration build. This lane made no GPU or
performance run and makes no WebGPU/WebGL2 appearance claim.

```text
node scripts/rust-browser-smoke.mjs --source-world --materials --settings --source-saves --recovery
node scripts/rust-browser-smoke.mjs --source-world --materials --settings --source-saves --recovery --webgl2
```

This extends the existing ordinary walk/E/Source-boundary-drive/save/recovery
scenario with current HDR-world draw and paid material-owner checks. Existing
B1 receipts and failed Source-publication receipts remain separate. Full native
Rapier, crowd/gameplay/transit/responders, detailed actors, additional world
families, landmarks, weather/shadows/audio, final Post/AO/reflections, mobile/XR,
full material appearance and performance/resource qualification remain required.
Native flat-roof/HVAC/rawIPR material work also remains open.


The additive [`actors=detailed` consumer](rust-browser-detailed-actors.md)
connects the genuine formed/Rocketbox assets and pinned Wasm meshopt bridge.
Canonical actors remain the explicit default; detailed device acceptance is a
separate combined-artifact gate.
