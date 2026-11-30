# Atmosphere device qualification harness

`sop-native/examples/atmosphere_gpu.rs` and `scripts/rust-atmosphere-gpu.mjs`
are a focused correctness check for `BaseLightingAtmosphereNoPost`. The example
prepares actual authored foreground models, textures, phone, canopy, tunnel
finishes and canonical sky bank directly. It does not depend on native application
startup or manufacture another gameplay camera producer. Its explicit test camera
has identity view; inverse projection comes from the exact Camera80 projection.
The test identity is catalogue index0 with explicit original look/outfit0.

Build first, then the integration owner may run the guarded wrapper when the GPU
is available. The wrapper takes the machine's exclusive `bench` lease to serialize
device use; this is still correctness work, with `performance_qualified=false`.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS = '2'
./scripts/rust.ps1 build -p sop-native --example atmosphere_gpu --release --locked --offline
node scripts/rust-atmosphere-gpu.mjs --gpu-authorized
```

The example guards direct GPU execution too. It recreates all Native device and
render resources twice, checks missing lighting/atmosphere/foreground readiness,
foreign renderer owners, packet/profile mismatch, stale scene/target tokens,
camera, physical extent and output format mismatch, retained byte accounting,
lighting replacement invalidation and pending-atmosphere light tokens. Streaming
initialization and actual page upload/commit/retirement must preserve the installed
family generation. Independent portrait/landscape targets require their own
coherent camera packets. Rejected camera/extent/profile calls exercise the checked
entry points whose validation precedes queue writes; the harness cannot inspect
private uniform buffers or intercept wgpu queue writes independently.

Two UNORM formats, four coherent daytime sky frames and five pixels per output
produce40 observations per device. Three additional complete-fog plane observations
cover world Lambert and both tunnel unlit families. Each dome observation exports
explicit raw linear texture samples and ray input, then independently executes the
actual whole source `skyAt` callback and actual source Three RenderOutput/grade
callbacks. The CPU-only Rust composition must match that source callback tightly.
The GPU comparison admits at most2 encoded bytes for continuous daytime color,
operation precision/filtering and RGBA16F quantization; all errors are retained in
the report. This is a bounded point check, not whole-image, sphere interpolation,
full-scene material or transparent glazing fog acceptance. Formed hatch and avatar
pipelines are compiled/prepared but kept outside these background/fog probes.

The separate256-case compute readback uses the real WGSL sky hash and actual
source operation-rounded f32 oracle. It reports exact seed differences and `.972`
threshold classification changes separately. It never hides stars under the color
tolerance or qualifies all directions, background-sphere interpolation or an
engine-independent star catalogue. Star qualification remains false even if these
256 seeds match. A fresh Portable diagnostic device must explicitly reject the
2760-wide canonical bank at its2048 cap; this does not classify every browser's
actual device limits.

Evidence goes under ignored `docs/evidence/rust-stage8/atmosphere-gpu/`, including
failed device output and source hashes/versions. No raw captures are committed.
The source exporter modules now expose reusable callbacks while their fixture
generation runs only when invoked directly. CPU-only validation:

```powershell
node scripts/rust-atmosphere-gpu.mjs --self-test
./scripts/rust.ps1 check -p sop-native --example atmosphere_gpu --locked --offline
./scripts/rust.ps1 test -p sop-render --test sky_hash_probe --locked --offline
```

## Performance route, separate approval

The integration owner approved a subsequent, separate diagnostic slice: optional
`NativeTimed` whole-HDR and output-plus-HUD pass timestamp writes using the existing
asynchronous query ring. Source samples need an explicit profile and frame identity
with `hdr_scene_ms`, `output_hud_ms` and readback latency. Existing `hud_ms` must keep
its legacy meaning. A separately profiled entry must validate the same packet,
camera, target and owner contracts before query reservation/frame mutation; absent
timestamps, ring saturation and mapping failure stay explicit. This checkpoint
does not implement that API or change benchmark admission.

After actual device timing validation, the shortest useful cost comparison is a
serialized matched physical-resolution native TPV route with the same source
weather, time, lighting and materials, plus a dome-on/off diagnostic pair retaining
the same fog. Stop parallel builds and other game instances for those measurements.
This tiny readback test and CPU encoding time do not measure the new per-pixel GPU
cost. Source profile benchmark rejection and High/Ultra qualification gates remain.
