# Rust Stage 2: native TPV walking and Physical driving MVP

The default native executable now preloads the existing 25-tile Újezd area and starts
on foot beside one hatchback in Zborovská. It implements the bounded playable slice
in [plan 042](../plans/042-rust-engine-port.md#stage-2--first-playable-native-mvp).
Physical is the only handling mode. Native wgpu leads; successful shared Wasm
compilation does not qualify browser execution.

## Run and package

Use the pinned Rust 1.100.1 toolchain and native prerequisites from
[Stage 1](rust-stage1.md#run). From the repository root in PowerShell:

```powershell
./scripts/rust.ps1 run -p sop-native --release
./scripts/rust.ps1 run -p sop-native --release '--' --width 1920 --height 1080
./scripts/rust.ps1 run -p sop-native --release '--' --data 'C:/maps/ujezd_now' --assets 'C:/game/public'
```

On other platforms, enter `rust/` and use `cargo run -p sop-native --release -- <options>`.
The default process paths are `../public/data/ujezd_now` and `../public`. Both accept
local folders or HTTP bases. The MVP requires an existing format-2 Újezd index with
at most 25 tiles; it does not download a map automatically. Models are the existing
`cars.glb` and `figures.glb`; audio files are listed in `sop-native/src/audio.rs`.
Use `--mute` to omit sound. Missing audio assets report an error; unavailable output
hardware logs a warning and leaves the game playable.

Build and assemble an offline development package:

```powershell
./scripts/rust.ps1 build -p sop-native --release --locked
$rustMetadataPath=Join-Path $PWD 'docs/evidence/rust-stage2-metadata.json'
./scripts/rust.ps1 metadata --format-version 1 --locked --offline | Set-Content -Encoding utf8 $rustMetadataPath
node scripts/rust-package.mjs
Compress-Archive -Path docs/evidence/rust-stage2/package/* -DestinationPath docs/evidence/rust-stage2/streets-of-prague-native-stage2.zip -Force
```

The package contains the executable, only the required map/model/audio files,
launchers, attribution, dependency notices/source links, corresponding Rust source,
build scripts and a SHA-256 file manifest. Extract the whole folder and double-click
`Run.cmd` on Windows x64; no Rust, Node, server or network is needed to play. A Vulkan
or D3D12-capable GPU is needed. The LLVM-MinGW build imports Windows system/UCRT DLLs;
it does not depend on the checkout-local linker at runtime. Move `data/` and `assets/`
independently by supplying `--data` and `--assets` to the executable. Other operating
systems need their own native build. This package is a development artifact, not a
production release. `docs/evidence/` and `screenshots/` remain local, uncommitted records.

## Controls

| Control | Action |
| --- | --- |
| W/S, Up/Down | Walk forward/back; accelerate, brake, then reverse while driving |
| A/D, Left/Right | Turn left/right |
| Shift | Run on foot |
| Space | Handbrake |
| E | Enter a nearby stopped car, or exit onto free ground |
| Right mouse drag | Orbit and raise/lower the camera |
| C | Centre the camera |
| Q | Increment camera orbit in this bounded baseline; streamed Stage 5 play uses Q horn and M sound toggle |
| 1 / 2 / 3 | Third person / normal 100 m overhead / eye-height diagnostic |
| P / R | Pause/resume / reset player, car and camera |
| F12 / Esc | Save PNG plus state JSON / close |

Walk forward briefly before E: the initial avatar is slightly outside the 4.5 m
entry range. Entry/exit is gated below 1 m/s. Exit checks both sides and several
positions along the car. The half-second camera transition is checked against
walls too. Driving orbit recentres after movement resumes. Focus loss clears held
keys. The HUD shows mode, speed and key reminders; pause silences the mixer.

## Slice and implementation

Terrain, hole-aware road/pavement polygons and source-colour IPR buildings share the
existing map coordinates. Partial edge tiles are clipped to their true bounds.
Road triangles are intersected with displayed height-field triangles; this prevents
terrain breakthrough without excessive recursive subdivision. The current area has
166,704 terrain, 129,382 IPR and 550,155 road/pavement triangles, plus simple barrier
panels and the marked perimeter. Retained uploads are bounded to 64 MiB apiece.
Static geometry and actor bindings stay resident; the avatar uses a 64-joint uniform
palette and GPU skinning. Only poses, camera and changed HUD text update during play.

The dry hatchback ports `src/physicalHandling.ts`: six-degree-of-freedom rigid body,
four sprung wheels, tyre slip/load transfer, steering response, reverse delay,
braking, handbrake, hull/ground contact and 240 Hz substeps. Tuning comes from the
reference hatch and `driveTune.ts`, including wheel mounts in the existing car GLB.
The outer update retains the reference 50 ms dt clamp and 25 cm collision substeps,
dense outline, normal/push-out, restitution, damping and impact yaw/damage response.
Walking retains the reference tank controls, 3.6 m/s walk, 7.5 m/s run, 2 m/s reverse
and speed easing. Animation phase follows distance travelled.

Camera framing follows `followCamera.ts`/`streetView.ts`: heading/height/reach springs,
slip follow, speed-dependent distance/FOV, foot shoulder framing and immediate wall
retraction with eased recovery. The eye drives retraction independently of the
player position. Conservative collision uses the source building footprints with
holes, water, structures, immutable wall/fence segments and the play perimeter.

The marked play rectangle is east −355…135 m, north −525…440 m. The accepted circuit
uses Zborovská, Říční, Šeříková and Plaská, approximately
`[-1,47] → [-62,40] → [-62,-96] → [-1,-96]`, with an initial approach from `[1,-179]`.
It crosses the north −56.12 m tile boundary and changes elevation. Do not continue
straight south from Šeříková through the building at Plaská. River crossings,
tunnels and Petřín terraces are outside the accepted route.

## Scripted API and checks

`--test-port 5787` opts into a loopback-only newline-delimited JSON command server.
Commands are typed in `sop-app::mvp::Command` and operate the same `sop-core::Game`
used by keyboard input. No JavaScript simulation runs in the native host.
`--scripted` freezes automatic simulation advancement and permits bounded `step`.
Keep it off for real-time acceptance. The ordinary game exposes no listening port.

```powershell
./scripts/rust.ps1 run -p sop-native --release '--' --test-port 5787 --scripted
'{"op":"status"}' | node scripts/rust-control.mjs
'{"op":"step","dt":0.016666666666666666,"input":{"throttle":1}}' | node scripts/rust-control.mjs
'{"op":"orbit","yaw":1.57,"pitch":0.1}' | node scripts/rust-control.mjs
```

Other operations: `input`, `interact`, `pause` (optional `value`), `reset`,
`view` (`third`, `overhead`, `eye`), safe test-only `place`, `capture` (`path`),
`metrics` and `shutdown`. Status returns handling, player/car state, ground,
blocked flag, camera (including `camera_blocked`) and frame count. Metrics returns raw wall-clock frame
intervals, p95/p99/max, intervals over 50 ms, startup-ready time and render size.
Raw recording is bounded to the first 216,000 active redraw intervals.
Explicit captures synchronously read back the GPU and can introduce a measured stall.

```powershell
./scripts/rust.ps1 test --workspace --locked
./scripts/rust.ps1 clippy --workspace --all-targets --all-features --locked '--' -D warnings
./scripts/rust.ps1 check --target wasm32-unknown-unknown -p sop-core -p sop-world -p sop-render -p sop-app -p sop-web --features sop-app/ui-probe --locked
node scripts/rust-play.mjs --binary=rust/target/release/sop-native.exe
node scripts/rust-play.mjs --live --seconds=600 --binary=rust/target/release/sop-native.exe
node scripts/rust-smoke.mjs
```

The native acceptance driver checks walking, entry, acceleration, braking/reverse,
handbrake, pause, camera orbit/retraction, views, wall impact, safe exit, reset and
the circuit. The live form walks/enters before running the circuit through ordinary
redraw updates; it does not fast-forward the simulation. Both use 1920×1080 and
write captures/logs/state to `screenshots/rust-stage2/`. The Stage 1 smoke explicitly
uses `--foundation` and retains file/HTTP and lifecycle coverage.

## Reference tolerances and evidence

The source baseline is `aeab7ce9d6e1c944ebba6c4ee4b166ca2809d2cf`; map build is
`2026-11-25T01:06:14Z`, pipeline `927c0ec754-dirty`. Source exports are test oracles,
not native runtime dependencies. Regenerate deliberately with
`scripts/rust-reference-physical.mjs` and `scripts/rust-reference-ground.mjs`.

The Physical oracle runs each input sequence twice and requires identical results
before writing its fixture. Three traces (flat, 4% grade, variable dt), 3,301 total
steps, cover acceleration, steering, brake/reverse and handbrake. The Rust test
compares sampled position, heading, velocity/yaw rate, body origin, steer and four
wheel travels to **1e−7** in their units. Comparing position through the braking and
turning phases also checks stopping distance and trajectory rather than only speed.

Fourteen source `heightSampler` points include both sides of the tile boundary.
The **0.5 mm** tolerance covers the source Float32 height decode and its
`n−1.001` outer-grid clamp versus double-precision native sampling at the exact edge.
This comparison explicitly uses plain ground, flat kerbs and no TIN. It does not
assert equivalence to the reference's bridge, terrace, fitted-road or raised-kerb
samplers. Existing reader fixtures retain source hashes and IPR alignment checks.
Regression tests additionally cover collision/exit, camera transition safety,
surface polygon holes, model decoding, animation and real HTTP/audio decode paths.

On 29 November 2026, the release build completed 600.166 seconds of real-time driving
after a 2.40 m on-foot approach and camera orbit: 1,897.04 m driven, zero static wall
contacts, no application crash and no invalid or blocked ground. On the initial
Windows development machine (RTX 5060 Ti, NVIDIA 621.40, Vulkan), 36,103 frame
intervals at 1920×1080 gave p95 **17.19 ms**, p99 **18.00 ms**, maximum **41.43 ms**,
with **zero intervals over 50 ms**. App initialization to GPU-ready was **772 ms**.
The run was muted; audio is checked separately. Process startup/first walking, car
entry and route use were included, but OS/driver caches were not cleared. Background
build/test work and the loopback input driver were present, so this is a provisional
usability check, not a controlled performance comparison.

The local evidence is screenshots/rust-stage2/live.json (raw intervals and final
state), live.log and captures. Native visual records include TPV avatar/car, wall
orbit and impact, normal overhead, eye height and the moving circuit. Full Stage 3
profiling, CPU/GPU breakdown and uncontended cold/warm comparisons remain separate work.

The final scripted action/route check also passed: 579.30 m over 180 simulated
seconds with zero route wall contacts, after the explicit impact/exit/reset tests.
The packaged launcher was run from the repository root with its own data/assets
and sound enabled. Native UI keyboard checks verified pause, reset, overhead,
orbit, entry/exit and close. Sustained walking/driving inputs are covered by the
real-time API run; the UI automation key API sends taps rather than held keys.

The audio decoder/mixer test renders the actual native sample stream without opening
an audio device and verifies complete pause silence. To reproduce its offline meter:

```powershell
$env:SOP_AUDIO_PROBE_DIR="$PWD/docs/evidence/rust-stage2/audio"
./scripts/rust.ps1 test -p sop-native audio::tests::recordings_and_pause
node scripts/rust-audio.mjs
```

The mono K-weighted gate estimate gives idle −39.5, driving −41.7, skidding −39.9
and walking −46.6 LUFS. The impact's loudest 400 ms is −21.6 LUFS, peak −4.3 dBFS;
other layers duck during impact. These are offline mixer levels before device gain,
not listening judgments. The engine recordings, temporary rolling/squeal layers,
footsteps and impact retain their existing attribution in `public/audio/SOURCES.md`.

## Remaining differences

- Simple daylight and source colours, bare IPR envelopes, one low-detail existing
  figure and hatchback. Detailed facades, avatar assets, doors, wheel visual rotation,
  damage deformation and full entry choreography belong to later milestones.
- Flat terrain lattice/road layers rather than raised kerbs, fitted road profiles,
  labelled terrace transitions, bridges/tunnels or adaptive TIN. Source terrain
  labels are retained. The accepted route deliberately avoids those special surfaces.
- Walls and fences are conservative immutable barriers. Destructible furniture,
  level-aware collision, wheel damage and rollover gameplay handoff are later work.
  The ten-minute circuit accumulated 54.3 ground-contact damage units despite zero
  wall contacts; rough lattice/body contact and damage feedback need checking with
  the later road-surface and damage ports. This build does not disable the car on damage.
- Camera uses conservative 2D solid sampling, including low barriers; it can retract
  more than the reference's detailed geometry test. When very close to a wall its
  car-distance minimum yields to eye safety. Eye view is a geometry diagnostic.
- Preloaded static batches have no spatial culling or streaming yet. Render chunks,
  visibility, pipeline readiness and native optimizations follow the architecture
  and measured Stage 3 bottlenecks. No deferred or GPU-driven dependency was added.
- Basic mono feedback, without the reference's full engine synthesis, spatial mix,
  ambience or footstep material selection. Browser host/audio/render execution and
  save migration are not qualified here; shared data and core Wasm compilation remain.
- A sparse bounded scene is not evidence of a speedup for the complete city. The
  provisional 60 Hz/1080p usability check does not replace Stage 3 qualification.
