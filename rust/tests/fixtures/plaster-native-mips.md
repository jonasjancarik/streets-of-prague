# Native source plaster mip checkpoint

New modules and test/example includes only. The production lib, Renderer, native
host and CPU mip candidate are unchanged. **No Native GPU run was performed in
the presentation lane.** `ReadyPlaster` means completed resources, not material,
profile, whole-wall or performance acceptance. There is no install/coarse-hide API.

The preserved root reference is the real nonfallback NVIDIA Blackwell capture in
`docs/evidence/rust-stage8/plaster-upload-1796031605671`. Chrome 158.0.8127.89,
V8 15.8.62.31 and Three187 used actual TextureLoader, external image copy,
repeat/all-linear/anisotropy4 sampling state and RGBA8Unorm mip passes. Its report
SHA256 is `70ae83f0b5ab0981b22c0cdc37c9160835bc7e42e79d5e72ca9ab03d9855c6d7`.
The compact committed `plaster-gpu-reference.json` preserves source/adapter/flags
and all ten exact raw mip fingerprints; raw image evidence remains ignored.

## Preparation contract

`CanonicalPlasterBase::decode` authenticates exact encoded length/SHA/RIFF/VP8
dimensions before invoking image0.25.8. It converts RGB directly into reversed-row
RGBA (source flipY=true), without a second RGBA buffer or transfer/premultiplication.
Private output must match actual GPU base SHA256
`659a2788b820282afcd0a8cac6791cb25a1314ed364cd1d5b01772f8574a21c4`.
It has no generic image/CPU mip conversion, caller-created version or Default.

Measured canonical requested-heap peak: 2,867,200 bytes plus 120,538 input overlap,
159 allocations; retained 1,638,400 pixels +24 native metadata bytes. This is the
bounded canonical regression, not an arbitrary image-decoder scratch guarantee.
The 64 MiB regression budget is separate from actual measured peak. Immutable
base pixels stay caller-owned for device recreation. The old ten-level CPU
candidate/rounding implementation remains untouched; pixel retention drops by
546,120 bytes, with metadata accounted separately.

`building_plaster_mips::prepare` is crate-private, taking device/queue, the
existing renderer Arc, canonical base, actual adapter format features and
downlevel flags. Before resources/writes it checks the 640 texture dimension,
one array layer, one group/three bindings, texture/sampler/uniform/inter-stage
bounds, RGBA8Unorm render/filter/copy support, NPOT mips and anisotropy.
RGBA8's wgpu attachment byte-cost limit is **8**, while stored pixels are 4 B.

The native path allocates a ten-level RGBA8Unorm texture and uploads only level0.
The source shader is extracted literally from pinned TexturePassUtils, removing
only unused 2D/cube entrypoints. It preserves fullscreen vertex positions,
interpolated UV arithmetic, flat instance/layer0 and `textureSample` on a
single-mip **D2Array** source view. There is no textureLoad, explicit LOD0,
fragment-position UV rewrite, compute/CPU averaging or rounding correction.

Nine ordered render passes use nine preparation bindings, each
reading the previous mip and writing the next D2 view. The source noFlip uniform
is zero; its min-linear/mag-nearest/mipmap-nearest/clamp sampler is distinct from
the retained material repeat/all-linear/anisotropy4 sampler. Clear/store,
sample-count1, no blend/depth/cull, one array layer and full output viewport match
source. All lower levels therefore recurse from actual GPU results.

Logical retained GPU pixels: 2,184,520 bytes. Preparation-only buffer: 4 bytes;
18 temporary views, nine binds, **zero bundles**, one shader/pipeline/layout/mip sampler.
These are fixed work/resource counts, not driver heap estimates. Queue upload
staging, driver allocations and handle metadata are separate. All temporary
resources drop after the submitted work completes. Ready retains only texture,
full material view/sampler and shared device-loss/owner state. Nothing is
created/updated per frame.

Both error-scope pop futures are obtained in LIFO order before awaiting either
(Send compile-checked). Native submission polling has a 30-second timeout. Scope
and wait failures return no Ready. Current pinned wgpu-core scope futures resolve
immediately; no browser polling semantics are inferred. Wasm preparation returns
an explicit unqualified error, without CPU mip fallback. Native Portable-shaped
limits are checked independently and do not qualify a browser release.

The owner Arc and observed loss state are checked before exposing a resource to future renderer code.
New device/Renderer instances use new Arcs; old Ready cannot transfer. Preparing
resources changes no SourceScene generation. Material installation, totals and
complete-wall activation remain a later reviewed contract. Private retained view
and sampler have no public escape API in this checkpoint.

## Verification and guarded device run

CPU: canonical hash/orientation/allocations and rejection before decoder,
Native/Portable limit and format/NPOT/aniso rejection, exact sampler/view/layout
plan, Naga shader validation and Native Future Send checks. Focused tests and
strict Clippy pass; the focused test target compiles on Wasm. Source shader
reproduction is `node scripts/rust-reference-plaster-mip-shader.mjs --check`
(only LF/CRLF equivalence is normalized, shader text is otherwise exact).

CPU-only example command:

```powershell
$plasterAsset = Join-Path $PWD 'public/street-plaster.webp'
./scripts/rust.ps1 run -p sop-render --example plaster_mips_gpu --locked --offline '--' '--plan' '--asset' $plasterAsset
```

Root only, after an exclusive device correctness lease, fresh output directory:

```powershell
$plasterSource = Join-Path $PWD 'docs/evidence/rust-stage8/plaster-upload-1796031605671'
$plasterOutput = Join-Path $PWD 'docs/evidence/rust-stage8/plaster-mips-native-NEW'
./scripts/rust.ps1 run -p sop-render --example plaster_mips_gpu --locked --offline '--' '--gpu-authorized' '--asset' $plasterAsset '--source-dir' $plasterSource '--out' $plasterOutput
```

The example authenticates the original report and **all ten full raw source
files before requesting a GPU**. It then runs Native, Portable-shaped Native
Vulkan and full device recreation, rejects foreign/stale owner Arcs, preserves
each raw native result and records exact byte/hash differences. The final probe
uses the actually destroyed device: real error required, panic/Ready do not pass.
No further GPU workload follows that intentional failure. No tolerance or
synthetic failure outcome is accepted. Mismatched hashes produce nonzero exit
after complete comparison evidence is saved. `gpu_qualified` remains false for
root review even when all device gates pass. This does not launch a game or
measure FPS. Any backend/compiler rounding difference remains a real gate.

## Minimal integration patch for root review

Root can add these exports to sop-render/src/lib.rs:

```rust
pub mod building_plaster_base;
pub mod building_plaster_mips;
pub mod device_loss;
```

Add one Renderer field and register once during device construction, immediately
after the existing uncaptured-error handler. Replace the inline lighting_owner
initializer in Self with this hoisted value. The uncaptured handler is unchanged:

```rust
// Renderer field:
device_loss: device_loss::DeviceLossState,
// Renderer::new, after request_device/on_uncaptured_error:
let lighting_owner = std::sync::Arc::new(());
let device_loss = device_loss::DeviceLossState::install_at_creation(&device, &lighting_owner);
// Self initializer:
lighting_owner,
device_loss,
```

And these forwarders in its existing `impl Renderer` (no material install):

```rust
pub async fn prepare_stone_plaster(
    &self,
    base: &building_plaster_base::CanonicalPlasterBase,
) -> Result<building_plaster_mips::ReadyPlaster> {
    building_plaster_mips::prepare(
        &self.device,
        &self.queue,
        &self.lighting_owner,
        &self.device_loss,
        base,
        self.adapter.get_texture_format_features(building_plaster_mips::FORMAT),
        self.adapter.get_downlevel_capabilities().flags,
    ).await
}
pub fn check_stone_plaster(
    &self,
    ready: &building_plaster_mips::ReadyPlaster,
) -> Result<()> {
    ready.check_owner(&self.lighting_owner)
}
pub fn device_loss(&self) -> &device_loss::DeviceLossState {
    &self.device_loss
}
pub fn poll_device_loss(&self) -> Result<()> {
    self.device_loss.poll_and_check(&self.device, &self.lighting_owner)
}
```

The guarded example uses the exact same implementation through includes, so
its correctness run does not depend on applying this patch first.

## Actual loss follow-up

The root's first Native/Portable/recreation run matched all ten raw source mips
exactly and rejected foreign/stale owners. Its terminal failure did **not** pass:
wgpu30 `RenderBundleEncoder::finish` panicked on a destroyed parent device. That
record remains intact at
`docs/evidence/rust-stage8/plaster-mips-native-1796034615384/native-plaster-mips.json`.

Pinned wgpu30 source explains the distinction: `ErrorType::DeviceLost` bypasses
error scopes and is surfaced only by the loss callback, while bundle finish uses
`handle_error_fatal`. Idle lost-device `poll` can return `QueueEmpty`. A poll or
empty scopes alone are therefore not evidence that the device is alive.

The native-specific follow-up issues the unchanged set_pipeline/set_bind_group/
draw(0..3,0..1) directly in the nine one-use passes. The literal WGSL, sampling,
views, pipeline and hash gate stay unchanged. Direct pass/command finish use
recoverable error handling, removing the fatal bundle race without a panic
catch-as-success or alternate texture result.

`DeviceLossState` is registered exactly once per device at creation. Its callback
captures only the private signal Arc (not device/state/owner), so no Arc cycle is
created. It retains the first actual typed reason and at most 4096 UTF8 message
bytes. Current native handle size is 24 bytes; the shared signal is 48 bytes +16
Arc-header bytes, plus callback/library metadata; the message allocates only on
loss. Clones share the signal. No GPU buffer or per-frame allocation is added.

`is_lost()` is an Acquire atomic read without lock/allocation; `snapshot()` stays
cold and bounded. It is observed callback state, **not** a synchronous native
is_valid query: native destroy first invalidates the core and dispatches its
Destroyed callback through polling once queues drain. A host early-recovery
decision must poll first. This does not qualify every other mid-frame lifecycle
path or substitute for root-owned streaming/recreation wiring.

Preparation checks exact Device+owner identity and polls/checks the actual loss
state before any resources, before encoding and after bounded submission/error
completion. It never replaces the callback. Ready owner checks also reject
observed loss. New host-level observers should read this shared state rather than
silently replace device-global loss registration.

Six CPU tests now cover sticky/bounded callback storage, unchanged source shader,
caps/allocations and updated Send signatures; callback storage tests explicitly
do not qualify hardware observation. The guarded rerun requires a **real
Destroyed callback + Err + rejection of the old Ready**. Panic remains failure,
as do any changed mip bytes. A foreign-device token with the same owner is also
rejected before writes. The follow-up GPU path is unexecuted in this lane.
