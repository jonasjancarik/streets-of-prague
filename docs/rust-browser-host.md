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
V camera, drag to orbit, P/Escape pause. Blur and hidden visibility pause and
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

Still required for B1: native input/state
comparison, source-format storage round-trip, audio activation, device recovery,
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
