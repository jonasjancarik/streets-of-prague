# Rust Stage 3: native TPV performance qualification

This milestone qualifies the [Stage 2 MVP](rust-stage2.md) on the initial Windows
desktop. Physical remains the only handling mode. The scope is the preloaded Újezd
slice: one existing avatar, one hatchback, simple daylight and the existing bounded
terrain/road/building geometry. It does not qualify full Prague, traffic, crowds,
detailed avatars, weather, streaming or browser execution.

## Reproduce

Build with the pinned toolchain described in [Stage 1](rust-stage1.md). From the
repository root in PowerShell:

```powershell
./scripts/rust.ps1 build -p sop-native --release --locked
node scripts/rust-bench.mjs --suite=smoke
node scripts/rust-bench.mjs --suite=calibrate --out=docs/evidence/rust-stage3/calibration-final
node scripts/rust-bench.mjs --suite=qualify --seconds=180 --runs=3 --out=docs/evidence/rust-stage3/qualification-final
node scripts/rust-bench.mjs --suite=latency --out=docs/evidence/rust-stage3/latency-final
node scripts/rust-bench.mjs --suite=overhead --out=docs/evidence/rust-stage3/overhead-final
node scripts/rust-bench-report.mjs
```

The runner takes the shared benchmark lock, starts one rendering game at a time,
checks that the executable's SHA-256 stays unchanged, retains each run's raw JSON
and log, and records CPU identification plus NVIDIA load/memory/temperature before
and after each run when `nvidia-smi` is available. It checks actual movement, valid
ground and camera position, expected draw counts, zero route wall contacts and GPU
query coverage. It does not discard a valid slow run to improve a result.

The qualification matrix reverses walking/driving order in its second repetition.
Each process runs for three minutes with sound enabled and crosses the existing
tile boundary. Route phases distinguish first use, first-lap traversal and subsequent
warmed traversal. Transition runs exercise wall orbit/retraction, resize to 720p
and back to 1080p, entry/braking/exit and diagnostic views. Models and pipelines are
preloaded; first use is not a claim of unseen-model streaming.

Run one case directly, or collect diagnostics during ordinary play:

```powershell
./scripts/rust.ps1 run -p sop-native --release '--' --benchmark drive --seconds 180 --width 1920 --height 1080 --metrics-out ../docs/evidence/rust-stage3/drive.json
./scripts/rust.ps1 run -p sop-native --release '--' --width 1920 --height 1080 --metrics-out ../docs/evidence/rust-stage3/manual.json
```

Close the window to write a manual report. Relative output paths follow the process
working directory (`rust/` when using the wrapper). `--present fifo` is the gameplay
default. `--present immediate` is a separate throughput measurement and rejects an
unsupported mode rather than silently falling back. It does not represent display
smoothness. All checks preserve the same Physical simulation and 50 ms dt clamp.

## What the diagnostics measure

The JSON schema separates these quantities:

- **Raw redraw intervals**, independently of clamped simulation dt. The first
  frame has no previous redraw and is marked invalid for interval percentiles.
  Focus, resize, occlusion and phase markers remain in the record. Genuine long
  active intervals are retained.
- **Window-thread wall spans** for benchmark input generation, simulation,
  extraction/pose uploads, audio parameter updates, swapchain acquisition,
  world/actor/HUD command encoding, queue submission, presentation and diagnostic
  polling. CPU work excludes acquisition/pacing wait and includes the other active
  spans. These are timed API stages, not retired CPU cycles; driver calls can wait.
  The audio sample thread and loader/driver workers are included in process CPU
  totals, not the window-thread audio parameter span.
- **GPU scene and HUD pass durations**, using optional wgpu pass timestamps and
  the adapter's timestamp period. They exclude queue waiting, presentation and
  timestamp resolve/readback work. A 16-slot ring maps completed results
  asynchronously; it never waits on a full ring in the render loop. Coverage,
  skipped samples and errors are reported. No zero is fabricated when unsupported.
- **Input event handling to simulation/submission**, plus CPU-observed GPU
  completion for input frames and the first frame. Completion callbacks are polled
  by the event loop, so their latency includes observation delay. This is not an
  input-to-photon measurement and excludes display scanout and OS input delivery.
  The separate client probe also records command round trips, including transport
  and dispatch waiting. Adding that round trip to the corresponding handler-to-submit
  or completion-observation duration gives a conservative client-to-render bound;
  overlapping response work makes it an upper bound, not an exact latency.
- **Startup spans** for each asset read, world/model preparation, audio preparation,
  adapter/device creation, pipeline creation, initial uploads and resize. CPU-ready
  time and first GPU completion are distinct. Nested spans must not be added as
  independent work.
- **Memory**: Windows process working set, peak working set, private committed bytes
  and process CPU time; retained renderer buffer sizes; and wgpu allocator allocated
  versus reserved bytes where supported. The allocator includes host-visible
  allocations and excludes externally owned swapchain memory. It is not a direct
  measurement of physical VRAM residency. Other native platforms currently return
  unavailable process counters rather than zeros.
- **Work counts**: world/actor/HUD draws, submitted triangles and upload bytes/calls.
  Static world data stays resident. The normal route has two world draws, one or
  two indexed actor draws and one HUD draw. Actor draws currently use one instance;
  this slice cannot establish a crowd-instancing benefit.

`--diagnostics basic` records intervals/state without CPU timers or GPU queries;
unmeasured CPU summaries are null. `cpu` adds stage timers. `gpu` adds optional GPU
queries too. Diagnostics are opt-in through `--metrics-out`; ordinary play does not
poll or read back diagnostic results. Record storage is bounded to 216,000 frames
and GPU samples, 4,096 input records/events/completions and 256 memory snapshots.
Dropped frame/GPU/input counts are explicit and invalidate the qualification runner.
The only blocking GPU drain happens after measurement has stopped, before writing
the report. Explicit PNG capture also blocks and belongs outside timed routes.

## Diagnostic verification

Unit tests cover timestamp units/large counters, invalid timestamp order,
percentiles/stalls, optional capability selection and hard storage limits. Integration
checks require real motion and geometry, complete query coverage and successful
interactions/resize. A marked 200 ms window-thread delay is a diagnostic test only:
the raw trace must retain it while simulation dt stays capped at 50 ms.

Reversed-order basic/CPU/GPU controls check instrumentation cost. Separate unpaced
onefold/eightfold world-draw controls check that GPU durations respond to added work;
they repeat identical geometry and are never scored as normal gameplay. All pilot
records remain local. One early long-route pilot was intentionally stopped to fix
the diagnostic storage bound, before the final qualification matrix.

## Native capability policy

| Profile | Required capabilities | Execution / fallback |
| --- | --- | --- |
| Native | Standard wgpu limits, no optional features | Retained ordinary world draws and indexed actor draws; production baseline |
| NativeTimed | Native baseline plus `TIMESTAMP_QUERY` when available | Same geometry, layouts and passes; CPU-only diagnostics when timestamps are unavailable |
| Portable | WebGL2-shaped limits, no optional features | Layout diagnostic; successful native/Wasm checks do not qualify browser rendering |

No resource arrays, indirect submission, render bundles, compute skinning, pipeline
cache or raw Vulkan/DX12/Metal renderer is selected automatically. Available adapter
features are logged separately from enabled features. Native-specific paths can be
added when total-frame measurements justify them; browser equivalents remain a
separate gate. GPU timing reliability must be checked again on another backend.

## Measured baseline

Measured on **29 November 2026**, Windows 11 build 26200, Intel Core Ultra 5 225F
(10 logical CPUs), RTX 5060 Ti 16 GB, NVIDIA 621.40, Vulkan, Rust 1.100.1 and
wgpu 30. Release build, validation enabled, 1920×1080, FIFO presentation, sound on,
one sample per pixel, simple daylight. The 25-tile Újezd data was built
`2026-11-25T01:06:14Z`: 859,201 world triangles, the existing figure and hatchback.
The implementation starts from Stage 2 commit `0c82f756`.

The qualification/calibration executable SHA-256 was
`bd085b5f9b29ccfbb70c7cc47ab8d4a0f3e6e21c6d64c03efd1d3d144b222db7`.
Its local copy is `docs/evidence/rust-stage3/qualified-native.exe`. The final source
also fixes premature benchmark PNG capture followed by failure to exit, and
clarifies the capability log; neither changes the measured route path. Final PNG
checks use that rebuilt source.
Raw records, logs, machine/load snapshots and generated per-run/per-phase summaries
are in `docs/evidence/rust-stage3/`, intentionally uncommitted. A clean checkout can
reproduce the protocol and regenerate its own records; this report preserves the
measured conclusions without depending on those local files.

Each long route lasts 180 seconds. Walking covers 647.5–647.6 m at 3.6 m/s;
driving covers 579.3 m with 3.5 m/s straight-line and 2 m/s corner targets. This is
a repeatable traversal test, not a maximum-speed qualification. GPU total is scene
plus HUD for each frame, then percentiled; separate pass percentiles are not added.

| Run | Frame interval p95 / p99 ms | CPU work p95 ms | GPU total p95 ms |
| --- | ---: | ---: | ---: |
| 1 walk | 17.075 / 17.476 | 0.655 | 0.829 |
| 1 drive | 17.092 / 17.515 | 0.673 | 0.554 |
| 2 drive | 17.077 / 17.499 | 0.653 | 0.830 |
| 2 walk | 17.087 / 17.521 | 0.660 | 0.547 |
| 3 walk | 17.117 / 17.592 | 0.687 | 0.956 |
| 3 drive | 17.095 / 17.572 | 0.646 | 0.919 |

All six routes had no interval over 50 ms, no unintended wall contact and valid
ground/camera throughout. Maximum intervals were 33.3–33.7 ms. Cold-route p99 was
17.485–17.620 ms, warmed-route p99 17.414–17.537 ms. First-use p99 ranged from
17.530 to 33.016 ms. GPU coverage was 100%, with no query errors or skipped samples.
All three 18-second transition runs passed orbit/retraction, both resizes and
entry/exit. Their p95 intervals were 17.076–17.083 ms, p99 18.153–33.071 ms and
maximum 36.4 ms, with no interval over 50 ms. The transition phases remain separate
in the generated summary; short resize phases do include roughly 33 ms intervals.

For example, first walking run p95 stages were simulation 0.016 ms, extraction
0.048 ms, encoding 0.178 ms, queue submission 0.184 ms and presentation 0.196 ms.
Swapchain acquisition p95 was 16.436 ms: normally paced wall time mostly waits for
presentation. These stage percentiles cannot be added to reconstruct CPU p95.

Across the nine qualification processes, CPU-ready time was 807–863 ms and first
observed GPU completion 819–874 ms. First walking startup included 273 ms of
world/model preparation, 11 ms audio preparation, 173 ms adapter selection, 32 ms
device creation, 1.9 ms world pipeline CPU preparation and 23 ms initial world
upload CPU time. Spans do not cover every initialization instruction, and upload
CPU time does not mean the GPU upload finished at that instant. All 82 asset reads
(7.85 MB) precede readiness; neither model decode nor pipeline creation occurred
during traversal. No measured content-preparation stall required relocation in
this preloaded MVP. New streamed content still needs independent readiness tests.

For the first walking run, ready/final process working set was 326/343 MiB and
private committed memory 688/642 MiB. Renderer logical buffers stayed at 93.0 MiB.
wgpu allocator allocated/reserved memory fell from 191/384 MiB at readiness to
102/320 MiB after upload staging retired. This is allocator accounting, not physical
VRAM residency. Process CPU consumption during the 180-second walk was 10.44 CPU
seconds, including audio/driver workers. Routine per-frame uploads were 8,384 bytes
for view/pose state; HUD changes produced larger bursts (up to 365,760 bytes in the
matrix). Static world geometry was not reuploaded.

The separate 24-command input probe measured p95 handler-to-simulation 0.159 ms,
handler-to-submit 17.180 ms and handler-to-observed-GPU-completion 33.700 ms.
Client command round trip p95 was 16.171 ms. Conservative client-to-submit and
client-to-observed-completion upper bounds were 33.351/49.385 ms p95 and
66.012/82.774 ms maximum. Those bounds include dispatch waiting and overlapping
reply work; they are not OS-key-to-photon latencies.

### Controls and retained pacing finding

The eight FIFO basic/CPU controls mostly had p99 intervals of 17.560–18.049 ms.
**The second GPU control was a valid slow run:** p95/p99 17.808/34.149 ms, seven
intervals over 50 ms, three over 100 ms, worst **659.434 ms**. It remains in all
records. Previous measured CPU work was approximately 0.37–0.60 ms, nearby GPU
scene work approximately 0.49–0.82 ms, with no asset reads, pipeline preparation,
query errors or skipped samples. The measured spans do not explain the gaps.
Event-loop scheduling, window operations and work after the timed spans are not
fully attributed. Background load snapshots cannot establish a cause. The clean
long-route matrix therefore does not prove universally clean pacing.

Separate reversed-order eight-second immediate controls had p95 intervals
0.523/0.538 ms (basic), 0.526/0.528 ms (CPU), and 0.566/0.549 ms (GPU).
Instrumentation has a small measurable throughput cost which FIFO pacing can hide;
there is no universal overhead estimate from this single device. The onefold,
eightfold, eightfold, onefold world-draw control produced GPU p95
0.309/2.369/2.455/0.310 ms, confirming that timestamps respond to added GPU work.
A deliberately injected 200 ms delay produced a 201.334 ms raw interval while
simulation dt remained 50 ms. These diagnostic tests are excluded from route scores.

The planning envelope from the architecture remains approximately **6 ms of
frame-critical CPU work** and **10 ms of GPU work**, alongside normally paced
**60 Hz at 1080p**. CPU and GPU overlap; their separate percentiles cannot simply
be added to prove a frame budget. A sparse MVP's headroom is not a speedup claim
for the complete port.

## Limits and next performance decisions

Keep the provisional native target during later content ports. Interpret results
against the content actually present:

- All 25 tiles are preloaded and submitted. The bounded renderer has no spatial
  culling/streaming yet; roofs and hidden/backward streets still cause vertex work.
  World geometry is currently nonindexed. Stage 4 should compare indexed spatial
  chunks and visibility against this retained direct baseline, with camera-driven
  conservative bounds and explicit preparation/memory accounting.
- The CPU world mesh remains available for device recovery alongside GPU buffers.
  Reserved allocator space, upload staging peaks and those retained CPU vertices
  are separate costs. Streaming must bound all three rather than judging only
  final resident GPU buffers.
- Only the existing figure and hatchback layouts are installed. Both are prepared
  before display. No result here qualifies a new tram/avatar variant, asynchronous
  asset arrival, crowds, dynamic shadows or wet-night reflection passes.
- The MVP retains the Stage 2 flat-road/terrain and visual differences, including
  rough-ground body-contact damage. No gameplay/detail reduction is used to make
  timing results pass. Browser/mobile budgets and actual browser rendering remain
  independent work.
- Instrumentation does not provide hardware input timestamps, scanout timing,
  physical VRAM residency or an exhaustive CPU call-stack profile. Process-cold
  launches do not clear OS file caches or the driver's shader cache. Report the
  measured startup and first-use behavior with those boundaries.

The measured MVP fits the provisional CPU/GPU planning envelopes on this machine.
Retain ordinary direct/indexed draws and existing retained buffers: at only four
or five draws there is no measured justification for indirect submission, bundles,
bindless resources or compute skinning. No native feature speedup is claimed.

The next pacing investigation should add event-loop dispatch/tail spans around
window-title updates, redraw requests and record insertion, then correlate a
reproduced pause with Windows scheduler/driver traces. Keep basic/CPU/GPU controls
and all slow samples. If a preparation spike appears with Stage 4 content, record
decode, upload and pipeline completion separately before moving that work behind
coarse/fine readiness. Compare spatial indexed chunks against the same moving
routes, measuring memory and frame tails as well as CPU/GPU throughput. Stage 3
delivers a reproducible baseline and bottleneck decisions; the unexplained control
pause remains an open finding, and browser release gates remain independent.
