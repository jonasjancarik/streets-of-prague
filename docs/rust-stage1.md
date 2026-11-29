# Rust Stage 1: native engine and data foundation

Implementation milestone for [plan 042](../plans/042-rust-engine-port.md), checked
29 November 2026 on Windows with an NVIDIA GeForce RTX 5060 Ti (driver 621.40),
wgpu Vulkan. The [native-first architecture](rust-engine-architecture.md) remains
the direction. This milestone is a diagnostic real-tile viewer, before the Stage 2
third-person walking/driving MVP and Stage 3 native performance qualification.

## Run

Use Rust **1.100.1**, pinned in `rust/rust-toolchain.toml`, with a native linker and
`wasm32-unknown-unknown`. Dependency versions and transitive dependencies are pinned
in `rust/Cargo.toml` and `rust/Cargo.lock`. The workspace is independent of `trailer/`.

On Windows, the ordinary setup is Rust plus Visual Studio C++ Build Tools and its
Windows SDK. This machine instead uses an ignored, checkout-local installation:
Rust `1.100.1-x86_64-pc-windows-gnullvm` and
`llvm-mingw-20261117-ucrt-x86_64`, downloaded from their official distributions.
`scripts/rust.ps1` finds that optional installation in `.local-rust/`; otherwise
it uses `cargo` from PATH. It neither installs prerequisites nor changes system PATH.
The original GNU-host attempt did not link against LLVM-MinGW's runtime; the LLVM
host is the verified combination. Do not combine the GNU host and LLVM linker.

From the repository root in PowerShell:

```powershell
./scripts/rust.ps1 run -p sop-native '--' --foundation
# PowerShell consumes a bare --: quote it when forwarding Cargo's separator.
./scripts/rust.ps1 run -p sop-native '--' --foundation --data 'C:/maps/ujezd_now' --tile 2_1
./scripts/rust.ps1 run -p sop-native '--' --foundation --data 'http://127.0.0.1:5191/data/ujezd_now'
./scripts/rust.ps1 run -p sop-native '--' --foundation --camera eye '--at=1,-181.12' --heading 0
./scripts/rust.ps1 run -p sop-native '--' --foundation --frames 3 --capture ../screenshots/rust-phase1/tile.png
```

With a regular Rust installation on other platforms, enter `rust/` and use
`cargo run -p sop-native -- --foundation <options>`. Local paths and captures are relative to
the process's working directory. Default data is `../public/data/ujezd_now`,
default tile `2_1`. `--inspect` validates/decodes without creating a window.
With `--foundation`, no map download or whole-city preload happens implicitly.
The default executable now launches the [Stage 2 walking/driving MVP](rust-stage2.md).

Controls: **1** whole-tile view; **2** eye-height diagnostic; **3** normal 100 m
overhead; **WASD** pan; **+/-** change camera distance; **F12** save PNG plus JSON
to `../screenshots/rust-phase1.png`; **Esc** close. `--camera eye` should be given
an explicit street position with `--at=east,north`; the tile centre may be inside a
building. This diagnostic camera has no player or collision. `--heading` is a
compass bearing. TPV chase/orbit and wall retraction belong to Stage 2.

The title bar shows frame rate and triangle count. `RUST_LOG` controls structured
JSON logging; an existing `RUST_LOG=warn` suppresses loading/counter information.
Use `RUST_LOG=sop_native=info,sop_app=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn`
to include it. Captures record data build, tile box, camera, triangle counts,
window size, GPU adapter and selected profile. Frame counters are diagnostics,
not the moving-TPV performance evidence required by Stage 3.

## Implementation boundaries

- `sop-core`: double-precision map/camera arithmetic, converted to GPU floats at extraction.
- `sop-world`: format-2 metadata, bounded gzip, explicit little-endian terrain/IPR readers,
  retained terrain labels, source-colour building triangles and CPU mesh generation.
- `sop-app`: async scene loading and diagnostic camera descriptions.
- `sop-render`: retained vertex/uniform buffers, bindings and WGSL forward pipeline;
  depth testing and back-face culling; no static geometry upload per frame.
- `sop-native`: async file/HTTP sources, main-thread window/surface access, asynchronous
  adapter/device creation, lifecycle, logging and PNG readback.
- `sop-web`: async fetch adapter and exported tile-inspection function. Browser rendering
  is not implemented by this milestone.

The normal render loop has no file/network reads or GPU readbacks. The explicit
capture command waits for its GPU copy with a ten-second timeout. Resize replaces
the depth target; zero-sized/minimized/occluded windows do not render. Suspend drops
GPU presentation resources; resume prepares replacements. Generation checks reject
obsolete initialization results. Vsync paces active rendering; idle windows wait
for events. GPU validation errors are logged, and pipeline validation failures
become startup errors. The local Vulkan loader warns about missing layer registry
manifests; the rendered smoke runs contain no GPU validation errors.

`--profile native` is the default direct-draw native baseline, using normal wgpu
limits. `--profile portable` requests WebGL2-shaped limits as a layout diagnostic.
`sop-render::capabilities` owns these decisions and reports backend, available
features and limits. Both currently enable no optional features and use the same
simple mesh layout. Availability does not enable resource arrays, compute culling,
indirect drawing or a pipeline cache: those native candidates require Stage 3
measurements. Portable-profile success is not a browser/WebGL execution claim.

## Reference and acceptance evidence

Source baseline: `aeab7ce9d6e1c944ebba6c4ee4b166ca2809d2cf`.
Map: `public/data/ujezd_now`, built `2026-11-25T01:06:14Z`, pipeline marker
`927c0ec754-dirty`. This identifies the existing build; it is not a claim that the
dirty pipeline state can be reconstructed from that commit alone.

The committed compact fixture in `rust/tests/fixtures/ujezd/` retains unchanged
tile `2_1` gzip payloads and reduced metadata. `golden.json` records their SHA-256
hashes, source revision and TypeScript-derived heights/positions. Re-extract with
`node rust/tests/extract-fixture.mjs` only when deliberately updating the reference.
Credits and source licences remain in the root README; the fixture has attribution.

The tile box is `[-108.45, -306.12, 141.55, -56.12]`, 250 m across. Its 63 × 63
grid spans that width at 250/62 m spacing. Height is `u16 * unit + 100 - iprRef`;
IPR signed-centimetre heights already use the reference and are not offset again.
Render axes are `(east, up, -north)`. The diagnostic draws **7,688 terrain** and
**5,196 building triangles**. Numeric checks verify the reference height samples,
first IPR triangle, source counts and upward terrain winding.

Local working records, intentionally uncommitted:

- `screenshots/rust-phase1/`: whole tile, normal overhead, street eye-height,
  portable profile and lifecycle PNG/JSON/log captures; `smoke.json` records HTTP
  requests and lifecycle state. Street view looks north from `(1, -181.12)` at 1.6 m.
- `docs/evidence/rust-phase1/rust-phase1-reference.png`: source-game layout reference
  at Zborovská `(50.07987, 14.407)`, summer, clear, 14:00. The source camera targets
  approximately `(0, -181.3)`. It is a layout/scale reference, not a pixel-matched
  material comparison; source UI, traffic, vegetation and road layers remain visible.
- `docs/evidence/rust-phase1/browser-capabilities.json`: preliminary browser API probe.

The native smoke drives the real window through 1280 × 800 → 960 × 540, minimize,
restore and a simulated suspend/resume callback sequence, then captures a restored
frame. This tests the callbacks/resource recreation, not physical machine sleep.
The HTTP run fetches the complete index, tile JSON and gzip height/IPR payloads
through the same loader as the local run. Reader tests reject truncated lengths,
bad counts, corrupt gzip, wrong tile coordinates and unsupported map formats.

Reproduce the checks:

```powershell
./scripts/rust.ps1 fmt --all '--' --check
./scripts/rust.ps1 clippy --workspace --all-targets --all-features --locked '--' -D warnings
./scripts/rust.ps1 test --workspace --all-features --locked
./scripts/rust.ps1 build -p sop-native --locked
node scripts/rust-smoke.mjs
./scripts/rust.ps1 check --target wasm32-unknown-unknown -p sop-core -p sop-world -p sop-render -p sop-app -p sop-web --features sop-app/ui-probe --locked
./scripts/rust.ps1 build --target wasm32-unknown-unknown -p sop-web --release --locked
./scripts/rust.ps1 run -p sop-native --features compat --example compatibility --locked
```

CI adds native format/lint/test/build jobs for Windows, Linux and macOS, plus the
shared-crate Wasm check and a release Wasm build. Only Windows GPU execution is
verified locally; the other platforms require their own CI/device results.
Local final checks: seven Rust tests pass; formatting and strict Clippy pass;
the native viewer, both capability profiles, lifecycle smoke, shared Wasm check
and release Wasm build pass. The native asset/UI/audio compatibility probe passes.

The existing browser TypeScript typecheck passes. `npm run test:startup` passes the
renderer coordinator checks, then times out in the existing Vite SSR module cycle
between `src/terrain.ts` and `src/map/bridgeWalk.ts`; this also happened with local
network permission. The production build transforms source, then fails copying a
protected `public/data/bridge-joins-preview_now/landmarks` path. No TypeScript gameplay
source changed. Vite's watch exclusion now covers `rust/` and `.local-rust/`.
An additional Vite bundle-only build with `publicDir: false` passes, so the protected
map-copy path does not prevent checking the browser code and updated configuration.

## Compatibility choices and secondary-browser questions

Optional `compat` features contain small library probes, not a finished asset or UI
system. The native probe opens the default audio mixer without playing sound,
tessellates Czech/English text and visits the existing source assets.

| Library | Pinned version | Verified native scope |
| --- | --- | --- |
| winit / wgpu | 0.30.13 / 30.0.2 | Window, Vulkan surface, depth, WGSL colour pipeline, capture and lifecycle |
| egui | 0.33.0 | Czech text/layout/tessellation; not final UI styling or renderer integration |
| rodio | 0.23.0 | Default OS mixer opens; seven WAV clips decode; no in-game sound parity claim |
| gltf | 1.4.1 | Parses all 42 existing GLB containers, including extension-bearing JSON |
| meshopt | 0.7.0 | Decodes every meshopt stream/filter in those GLBs |
| image | 0.25.8 | Embedded JPEG, PNG and WebP decoding |
| basisu | 0.1.0 | Embedded KTX2 base-level transcode to RGBA32 |

The asset inventory found 25 GLBs requiring `EXT_meshopt_compression`, 22 requiring
`KHR_mesh_quantization`, one requiring `EXT_texture_webp`, and 14 requiring
`KHR_texture_basisu`. Embedded image counts are 10 JPEG, one PNG, one WebP and
69 KTX2. Parsing quantized accessors is not proof that a final model loader applies
all transforms, skinning and animations correctly. Higher mip levels, GPU texture
upload and browser codec execution still need their own evidence.

Shared Rust/render crates and the egui probe compile for Wasm. The optional complete
codec spike does not yet have a verified local Wasm C compiler: LLVM-MinGW lacks
the Wasm backend, and the attempted Zig build failed. That secondary-track task
does not constrain the verified native path or Stage 2. The browser fetch adapter
currently checks response size after `arrayBuffer`; bounded streaming reads belong
to B1 before accepting untrusted/large web map downloads.

The preliminary Chrome 158 probe on this RTX 5060 Ti created a WebGPU device and
drew/read back a WebGL2 triangle. WebXR inline was reported supported; immersive VR
and AR were unavailable, `XRGPUBinding` absent, and `makeXRCompatible` failed in
this headless session. No headset was tested. B1 must execute the Rust scene on
WebGPU, exercise a real wgpu WebGL2 path and establish stereo presentation on the
required devices. Standard canvas/WebGL2 support does not give wgpu an XR layer:
the legacy WebGL headset route needs an explicit WebGL/XR adapter or maintained
interop, while WebGPU XR needs its separate browser binding. Preserve shared
gameplay/data/save semantics across those adapters.

## Deliberately unfinished after Stage 1

No walking, car, TPV chase/camera collision, input replay, road/pavement meshes,
adaptive ground, terrain step/TIN/bridge topology, facade materials, streaming,
shadows, audio playback, final UI or save system is implemented. Terrain is the
diagnostic height lattice; labels and source material bytes are not yet interpreted
as full surfaces/materials. Those omissions must not become claims of native
speedup. Stage 2 starts the bounded TPV walk/drive slice, retaining the current
ground builders as the oracle for adaptive geometry; Stage 3 qualifies moving
native scenes. Full Stage 0 feature inventory and reference-route coverage remain
open alongside that work.
