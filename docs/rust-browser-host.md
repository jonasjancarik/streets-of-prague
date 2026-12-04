# Secondary Rust browser host

This initial B1 implementation uses the same Core walking/Physical driving,
bounded actual Újezd reader, collision raster, chase/eye/overhead camera,
canonical avatar/car assets and retained wgpu renderer as the Stage2 native
MVP. JavaScript owns browser inputs, canvas sizing and presentation scheduling.
It does not implement a second game simulation. Native feature completion
continues independently.

Build with the locked Rust dependencies, installed wasm32 target and
`wasm-bindgen-cli0.2.130`:

```powershell
./scripts/rust-browser-build.ps1 -WasmBindgen C:/path/to/wasm-bindgen.exe
node scripts/rust-browser-host.mjs --assets=C:/path/to/project/public
```

An isolated feature worktree can supply `-ToolchainRoot` to use the main
checkout's portable Rust installation. Cargo output stays in its own
`rust/target-browser`; generated web glue stays in `rust/browser/pkg`.
The local server binds127.0.0.1, serves `/rust-host/index.html` and mounts the
canonical public assets without copying them. `?backend=webgl2` explicitly
selects the same renderer's GL backend; default is WebGPU. A successful Wasm
build alone establishes neither backend's actual browser acceptance.

Controls: WASD/arrows, Shift to run, Space handbrake, E enter/exit,
V camera, drag to orbit, P/Escape pause. F5 or the Save button writes a new
canonical Source manual slot; Load resumes the most recent slot. Blur and hidden visibility pause and
discard scheduling debt. RAF feeds bounded fixed1/60s Core steps; a read-only
status and bounded ordinary-input control seam permit actual browser scenarios.
There is no position mutation or JavaScript physics mirror.

The bounded ordinary lifecycle runs in actual Chrome158.0.8127.89 on
NVIDIA RTX5060Ti: walk, timed E entry, Physical acceleration/braking, E exit,
pause and resize pass on WebGPU and WebGL2. Three initial WebGPU camera views
are reviewed. The GL backend reports ANGLE/D3D11 on that hardware. This covers
the simple Stage2 scenery and actor kit, not current native visual parity.
The prepared Wasm linear-memory extent is402,980,864B; this is not process RSS
or a mobile acceptance result. The glue Wasm is approximately7.4MB before
HTTP compression. Startup observations made alongside builds are diagnostic,
not clean performance measurements. Failed initial spatial-page/canvas-format
receipts stay preserved alongside the corrected runs.

Reproduce the existing ordinary lifecycle with
`node scripts/rust-browser-smoke.mjs`, optionally `--webgl2` and
`--assets=C:/path/to/project/public`. It uses the shared exclusive game lock,
pins the bundle inputs and records the actual adapter, without claiming FPS.

The next browser slice connects actual Prague civil time and the existing shared
lossless Source save adapters. `--source-saves` extends the same ordinary smoke
with foot and occupied-Hatch geographical/progression round-trips, Source-v1
upgrade, actual Source TypeScript validation, opaque-field preservation, refused
newer/other-area imports and protected corrupt slots. WebGPU receipt
`1796238859351-3152` and WebGL2 receipt `1796238714827-20608` pass; both include
the real Save/Load buttons. The final WebGPU case also checks dynamic-weather
refusal; prior fixed-clear WebGL2 inputs are unchanged. Same-origin keys are `save:hand:<millis>`.
Quota/permission failures propagate without deleting prior data; no incompatible
private Game JSON is written. Slot mutations commit the raw baseline only after
the storage write succeeds. Explicit import/export methods use Source documents.

This bounded host admits fixed clear weather, no police heat, on-foot and the
canonical matching empty-variant Hatch without wider vehicle/dent/box state.
Unsupported saved content is refused before live or stored state changes.
Wider source-save consumers, menus, autosave/settings and quota/device matrices
remain required browser parity; the original documents stay intact.

`--recovery` also destroys the actual graphics device while paused and prepares
a replacement from retained CPU world/model data. The old GPU resources drop
before replacement allocation. Gameplay, progression and Source export bytes
remain unchanged; the renderer generation advances once. WebGPU receipt
`1796239568673-11984` observes its real lost-device callback. WebGL2 receipt
`1796239557157-20984` records the real explicit host destroy separately because
that backend does not report the same callback. The initial GL callback-wait
failure is preserved. These checks do not qualify unexpected hardware/context
loss beyond the explicit host action in those earlier receipts. The host offers automatic callback
recovery and a retry control while retaining recoverable CPU/save state.

Paused capture uses a read-only collision-readiness query; paused restore validates
support before retaining the caller's pause state. No simulation tick is advanced
to save or recreate graphics.

Actual WebGL context restoration is now connected separately. Canvas listeners
are installed before GPU creation; loss opts into browser restoration, holds
input/movement and silences voices. The host waits for `webglcontextrestored`
before dropping/rebuilding the old GPU owner once from retained CPU data.
Repeated/stale events are guarded and listeners are removed on final page exit.
This uses the documented [context-lost event](https://developer.mozilla.org/en-US/docs/Web/API/HTMLCanvasElement/webglcontextlost_event)
and [restoreContext readiness](https://developer.mozilla.org/en-US/docs/Web/API/WEBGL_lose_context/restoreContext).
The pinned wgpu-hal30.0.2 GL canvas adapter installs neither listener; a public-only
Claude Opus high assessment and local source inspection confirmed this boundary.

Actual Chrome/ANGLE receipt `1796245938346-21616` uses `WEBGL_lose_context`
on the real game canvas, observes default prevention and lost/restored events,
refuses movement while lost, and rebuilds exactly one GPU generation. It retains
Game, progression and Source bytes and presents the reviewed recovered view.
The same short flow includes walking/driving, audio, saves and explicit device
recovery. Hardware GPU-process crashes, loss during initial preparation,
mobile/other browsers and XR still need their own qualification.

Browser sound now activates from a trusted key or pointer gesture and plays the
actual `bump-door.m4a` recording for shared `Game.advance_presentation` door-shut
events. This also connects the previously missing Source door presentation clock.
Shared Rust `sound::door_recipe` supplies spatial gain, stereo, filter and rate;
its independent audio random stream does not advance gameplay randomness. The
Web Audio adapter retains the Source0.8 master and -14dB/4:1 compressor, bounds
voices to8, disconnects retired nodes and stops voices on pause/mute/recovery.
Decode is generation guarded and bounded; the actual clip is0.520s/99,832B decoded.
The M key and Sound button work. No recording is queued before readiness.

`--audio --source-saves --recovery` reuses the ordinary walk/entry/drive/exit
scenario. Actual WebGPU receipt `1796245506601-15544` and WebGL2 receipt
`1796245522025-26308` pass trusted activation, actual shut event/recipe playback,
pause/mute cleanup, Source saves and graphics recovery with no console errors.
Eye and TPV pictures were reviewed. This qualifies bounded door playback and
activation; engine, footsteps and remaining world sounds are still required.
It is not full audio, mobile, performance or exact PCM qualification.

Still required for B1: native input/state
comparison, remaining audio,
startup/size/memory and mobile results. This initial host intentionally writes
no private Game JSON as an incompatible Source save. Wider native features,
controllers/touch/accessibility, WebGL2 alternatives and actual headset XR
presentation remain separately tracked browser release work.

The existing public-only Claude Opus assessment is in the ignored
`.codex-attachments/claude-public-wgpu-xr` receipt. It is an API feasibility
report, not device evidence. Normal canvas surfaces do not establish XR
compositor support. The exact pinned public wgpu/HAL APIs and real headset
capabilities must be checked before choosing an XR binding or bounded adapter;
the existing TypeScript game is not counted as Rust XR completion.

## Bounded browser asset transport, 4 December

FetchAssets now reads decoded response chunks and checks the existing64MiB
asset limit before allocating/copying each chunk into Rust. Growth is bounded
and amortized; this limit covers retained asset payload, not the browser's
network buffers or total Wasm memory. Completion, error and dropped requests
cancel/release their response reader; cancellation promise errors are consumed.
No data format, gameplay or native adapter changes.

Wasm strict checking passes24.52s; release/bindings pass95.21s. Actual Chrome158
with GPU disabled reads real Újezd2_1 (7,688 terrain/5,196 IPR triangles), refuses
a chunked oversized index at the payload limit and closes its network response
before the96MiB producer finishes (68,419,584B sent including browser buffering),
refuses an interrupted response and then reads the same real tile again without
page errors. Receipt: browser-asset-stream-20261204. This is asset transport
acceptance; it does not qualify wider browser gameplay, mobile or performance.

## Opt-in prepared Source world

`?world=source` selects the connected Source-ground streaming foundation while
keeping this B1 profile as default. See [ownership, resource admission and the
ordinary boundary scenario](rust-browser-source-world.md). Full native content,
Rapier and browser device qualification remain required.
