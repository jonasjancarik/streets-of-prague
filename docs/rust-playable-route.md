# Native Prague route integration

The next checkpoint in the [updated port plan](../plans/042-rust-engine-port.md#next-integration-checkpoint)
connects the existing Rocketbox avatar, formed hatchback, Physical driving,
retained chase camera, streamed geometry, HUD, real audio and opt-in save profile
on Zborovská. This is a playable integration checkpoint, not Stage 4 completion,
full content parity or a performance qualification.

Build and run from the repository root:

```powershell
./scripts/rust.ps1 build -p sop-native --release -j 2 --locked --offline
node scripts/rust-route-smoke.mjs
```

The harness owns one native child at a time and verifies its dynamically allocated
localhost port. It takes the exclusive game/device lock, uses a fresh isolated
profile, records the executable hash, captures views and retains failure logs
under ignored `docs/evidence/rust-playable-route/`. It walks from the ordinary
spawn, uses timed interaction to board, makes a slow three-point parking turn,
then follows connected directed roads: Zborovská south, Petřínská east, Janáčkovo
nábřeží north, Vítězná west and Zborovská south. It crosses the 2_1/2_2 boundary
and returns, stops and exits. F10's installed settings action pauses
the game, edits Engine volume and restores the previous pause state. A manual save
and a fresh process verify on-foot resume and persisted audio preferences. The
script uses the same command handlers as the keyboard controls; it does not inject
OS key events or establish audible quality.

Generate representative facade data with the
[offline source pipeline](../rust/tests/fixtures/facade-route.md), then add:

```powershell
node scripts/rust-route-smoke.mjs --facade-cache=.codex-attachments/cache/facade-route
```

`--facade-cache` is an optional native directory/URL separate from the shared map.
Present tiles must match their actual encoded index, tile JSON, height and IPR
inputs before preparation. Missing or rejected caches keep the original coarse
buildings. Complete selected parent groups replace street-level walls only after
both ordinary and stone buffers are uploaded. Overhead keeps the original walls.
Stone kinds 2–4 use the retained material when available; their indexed geometry
also has a flat-lit fallback. Other primary kinds currently use flat lighting.
Auxiliary facade fixtures and full material/lighting effects remain open work.

The chase camera uses the running native collision/support provider. Cold GPU
creation bootstraps its first camera from the already prepared collision seed;
simulation still waits for playable streamed ground. This does not certify exact
source base-grid, fence or covered-space camera behavior. Initial implementation
and failed cold-start logs are retained separately from subsequent verification.

Rendering acceptance follows the plan's visible-appearance policy: inspect TPV,
pedestrian eye height and normal overhead for missing geometry, seams, flicker,
normals and wrong visible shading. Existing exact pixel/PCM probes and failed
results remain unchanged; they do not prevent connecting the playable route.

## Observed checkpoint, 30 November

The integrated release passed the complete route on Windows/RTX 5060 Ti using
Vulkan. Local evidence: `docs/evidence/rust-playable-route/1796050782087-47352/`;
executable SHA256 `d0f609e3128fcf4cac04e63e3e85e110edc8f5d58fe6ad525cdf6dc13ae0eae1`.
Both actual cache tiles were accepted: 32 complete source groups/81 original
parents, 38 stone chunks and the retained 2,184,872-byte material kit. Twenty
streamed tiles were ready at cold capture, with no tile errors. The drive crossed
2_1→2_2→2_1 without collisions, blocked support or follow-camera errors. Real
audio output and foreground submissions were active. Engine volume changed from
100/100 to 95/100, remained stored after restart, and the manual save restored the
on-foot location and progress fields. TPV, pedestrian eye, overhead, driving,
settings and resumed captures were inspected. The settings text is readable.

This does **not** pass complete visual acceptance: the north junction has large
jagged ground/sidewalk triangles requiring repair. Shopfront thin-line artifacts
are being diagnosed against their actual source geometry; several non-stone
materials, including panes, still use the documented flat fallback. Roads,
shadows, props, crowds, traffic and other missing scene systems remain open.
These omissions cannot count as a speed improvement. The run used scripted
ordinary actions, not OS key injection or audible quality measurement.

Root checks passed strict native Clippy, all six native follow-camera tests,
all four audio-settings tests and shared app/render Wasm compilation. The lanes
also passed the actual two-cache tile-worker regressions and renderer packet/page
checks. Earlier failed cold-launch evidence is preserved separately. Capture
draw counters were added after this run for the next visual/device checks.

## Corrected road loop and four-sample recovery

The first benchmark rectangle crossed actual pedestrian stairs beyond
Všehrdova's road end and drove north against Zborovská's mapped direction. Its
successful controls test remains recorded above; it did not qualify a continuous
road route. [The source-height diagnosis](rust-native-stairs.md) preserves the
real descent and explains the missing native stair presentation.

The corrected road loop and ordinary three-point turn passed in local evidence
`docs/evidence/rust-playable-route/1796051562724-14544/` with the same first
executable. No teleport/reset/placement shortcut was used. The native renderer
then gained coherent four-sample HDR antialiasing, resolving the scene before the
existing grade/HUD pass. Thin actual recess faces caused the shopfront dotted
lines at one sample; they were retained rather than removed or displaced.

The next complete run, `docs/evidence/rust-playable-route/1796051904766-23308/`,
passed the corrected loop, settings/save/reload and actual device destruction and
recreation on Vulkan. Executable SHA256:
`d0327d06fee1f9c03487d1bc7338651f53b089e71e711a653f47f8e84c4200d1`.
Actual window/capture sample counts were four. Cold eye-height capture recorded
63 stone draws with zero FlatLit fallbacks; overhead recorded zero fine stone
draws. Gameplay/progress and prepared facade ownership survived the actual
`Destroyed` callback and recreation. TPV/eye/overhead images were inspected;
thin recess edges read more continuously. Several material families remain flat
fallbacks and complete visual acceptance remains open.

This run used a separate, larger derived cache for the corrected route:

```powershell
node scripts/rust-prepare-facade-route.mjs --out .codex-attachments/cache/facade-directed-route --budget-mib 32 --groups 48 --tile 2_1 --tile 2_2 --point 1,-179 --point 0,-217 --point 75,-212 --point 72,-115 --point 68,-48 --point 66,-26 --point -3,-29 --point -4,-96
node scripts/rust-route-smoke.mjs --facade-cache=.codex-attachments/cache/facade-directed-route --device-loss
```

Generated caches and earlier evidence are separate working records. Four-sample
targets require actual RGBA16F resolve and Depth32Float four-sample capabilities;
the existing 128MiB target admission counts resolved color, multisampled color and
depth. A 1080p target fits; a 1440p four-sample target is explicitly outside that
budget. These are correctness/appearance checks, not native timing qualification.
