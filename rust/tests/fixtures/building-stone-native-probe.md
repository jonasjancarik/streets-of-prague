# Private native stone comparison

The root's full DX12 run at
`docs/evidence/rust-stage8/stone-native-dx12-1796047500/native-stone-gpu.json`
passes every unchanged frozen gate on the RTX5060Ti/621.40. Native and recreated
devices each complete all130 jobs with exact repeats;102 raw jobs per device are
byte-identical to source. The largest raw difference is0.000244140625, at most one
half step; all43 independent CPU-grade comparisons differ by at most one RGB byte
and exact alpha. Both all10-mip checks, foreign/stale owner rejection, explicit
Portable2048 refusal and actual Destroyed/Result/old-Ready rejection pass.

This qualifies only the private stone scope on actual DX12. The report retains
`native_qualified:false` because installation, complete facades, production input
producers, host Depth32Float and release/performance qualification remain open.
Vulkan's25 frozen comparison failures remain failures. No source pixels, shaders,
comparison gates or production backend were changed to obtain this result.

The separate63-job sampler diagnosis records source/native exact repeats and
all10 mip hashes. Chrome's implicit sample equals its default/coarse-gradient
samples. Vulkan differs even on identical captured UV/gradient operands. Native
DX12 implicit and coarse samples reproduce all source pixels in all7 views exactly.
These controls are local under `stone-sampler-source-1796046500`,
`stone-sampler-native-1796046500` and `stone-sampler-dx12-1796047100` in the same
evidence directory. Together these controls locate the observed discrepancy at
the backend sampling boundary; the precise driver implementation remains opaque.
Production selection still requires its own performance and platform evidence.

This is an isolated, uninstalled candidate for source stone kinds 2–4. It is
not complete-wall readiness: all 17 source kinds and sidecars remain retained,
and the two zero-stone packets have no draw capability. No coarse wall can be
hidden through this API. Source Lambert, plaster relief, grime/contact/wet,
sky AO, cutaway, cloud attenuation and depth fog are evaluated together. Local
lamps, geometric shadows, other 14 kinds, auxiliary facade details, production
camera/sun producers and host Depth32Float admission remain separate gates.

The source reference and policy were frozen before this candidate. The reader
checks the complete gzip's 45,014,762 decoded bytes and SHA
`db616652a00dbcf6690de577dc8465d4d4506bccd2484d0f8ef42ce081622b6b`,
all 130 images, 43 independent source CPU grades, 18 WGSL programs, active
uniforms and provenance. It retains raw packed projection/view/sun bytes,
including signed zeros; stale Mesh normal/modelView fields are not inputs.
Both actual captured normal matrices are identity in this bounded profile.
The family-only 320-byte transform binding preserves separate projection/view
products and view/world normal roundtrips. Its 160-byte identity suffix is
immutable; the 160-byte hot prefix plus separate StoneFrame32 are updated.
Existing Camera80 and shared group3 layouts stay unchanged.

All nine pipelines, 114 geometry buffers, material samplers/binds, canonical
textures, targets/views, output pipeline and maximum readback buffer exist
before the first draw. Direct draw commands create no hot geometry resources,
bindings, pipelines or texture views. The candidate's source NOISE sampler is
repeat/linear/mip-nearest, LOD 0–32, anisotropy 1; it shares the canonical R8
texture but cannot reuse the cloud sampler's different LOD state. Plaster uses
the previously qualified literal nine-pass GPU mip path; every level's full
SHA must match the source before material preparation completes. The CPU mip
candidate is untouched.

Logical retained payload is 4,755,432 bytes (2,570,560 geometry, 2,184,520
plaster and 352 uniforms), plus shared resources counted once: 17,907,008
bytes. Complete immutable CPU packets reserve 16,543,552 bytes. New-family
limits are cumulative 16 MiB GPU geometry, 64 MiB complete CPU reservation and
64 packets; each existing complete CPU preparation also retains its checked
work/overlap bounds. Canonical decode retains 17,774,400 bank bytes and
1,638,424 plaster bytes, with 1,489,386 encoded input bytes overlapping. Existing
canonical decode regression envelopes remain explicit; no arbitrary WebP
scratch guarantee or general JSON heap ceiling is asserted. The committed
reference has a 64 MiB decoded-input cap; parsed JSON is a separate tool cost.

Per device the probe retains color targets 131,072 + 262,144 + 65,536 bytes,
262,144 readback bytes and Grade48. Depth is the actual source descriptor
Depth24Plus/usage23, 16,384 texels, LessEqual/depth-write, CCW/back culling.
Its physical storage/mapping is opaque and guarantees at least 24 depth bits;
matching descriptor does not assert matching browser/native physical precision.
Cold all-mip readback is temporary and separately reported. A replaced shared
generation, foreign owner/device or actual device loss rejects old Ready kits.
No one-use bundles or per-frame replacement resources are created.

CPU preparation only, from the integration checkout (all paths below are
examples; choose fresh directories and the actual built binary):

```powershell
$env:CARGO_TARGET_DIR=Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS='2'
./scripts/rust.ps1 run -p sop-world --example stone_reference_geometry --locked --offline '--' "$PWD/.codex-attachments/cache/stone-native-geometry-v1"
./scripts/rust.ps1 build -p sop-render --example stone_gpu --locked --offline
node scripts/rust-native-stone-gpu.mjs --plan --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry .codex-attachments/cache/stone-native-geometry-v1
```

Only the integration owner with the exclusive device correctness lease runs:

```text
node scripts/rust-native-stone-gpu.mjs --gpu-authorized --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry .codex-attachments/cache/stone-native-geometry-v1 --out docs/evidence/rust-stage8/stone-native-FRESH
```

The wrapper builds nothing, takes the shared exclusive game lock and releases
it on child completion/failure. CPU/GPU work has a 300-second in-probe session
bound plus 30-second GPU waits; the wrapper terminates its direct child at
360 seconds. Native and recreated devices each execute all 130 draws twice,
compare exact repeated raw pixels, and apply the unchanged every-pixel frozen
gates. Each completed job writes raw pixels and a receipt immediately. There
are no edge exclusions, percentage passes or tolerance changes. Output uses
the existing current grade helper into UNORM with one explicit OETF, against
the independent actual source CPU grade; this is not universal GPU postFX
qualification. A failed/incomplete run preserves partial artifacts and never
qualifies. The complete source bank exceeds the diagnostic Portable profile's
2048 texture limit, so Portable preparation must explicitly fail before GPU
allocation; this says nothing about actual browser limits. A terminal genuine
device.destroy test requires the actual Destroyed callback, a Result error and
old Ready rejection; panic is a failure. No benchmark or performance claim.

The isolated lifecycle probe conservatively charges both complete devices,
one target/readback kit, a checked 3 MiB cold mip readback cap and the 4-byte
mip uniform concurrently: 49,191,556 logical GPU bytes. The replacement shared
generation is dropped before recreation. This overcounts disjoint resource
lifetimes; it excludes opaque physical depth storage and driver allocation
overhead, and is not a general renderer/device memory measurement.

## Explicit reference derivative choice

The first actual Native/recreated run (`stone-native-1796045000`) passed all
coverage, repeated bytes, ten mip hashes and lifecycle gates, but each device
failed 56 of 130 frozen pixel comparisons. The footprint's first mismatch was
channel2 at (90,19), source0.3424568176/native0.3377523422. This is a failed
candidate, not a reason to alter the frozen policy or exclude pixels.

The frozen source calculates derivatives **after** facade unpacking; Native
already preserved that operation. Its plain WGSL `dpdx`/`dpdy` requests do not
pin coarse versus fine across backends. The exact reference compiler chain is:

- Chromium revision `1de57fa19722fa6d6841d4f596c394d015580656`
  [DEPS](https://chromium.googlesource.com/chromium/src/+/1de57fa19722fa6d6841d4f596c394d015580656/DEPS)
  pins Dawn `6e24542436a3ef58d4a1110f01712da9afbff3e3`.
- That Dawn revision's [HLSL printer](https://dawn.googlesource.com/dawn/+/6e24542436a3ef58d4a1110f01712da9afbff3e3/src/tint/lang/hlsl/writer/printer/printer.cc)
  maps plain WGSL derivatives to `ddx`/`ddy`. Full file SHA256:
  `177f3fd209b3b44e543fdfa2bdea06efee23556224c35c7ff102f9aabb9cf935`.
- Its [DEPS](https://dawn.googlesource.com/dawn/+/6e24542436a3ef58d4a1110f01712da9afbff3e3/DEPS)
  (SHA256 `e30817f8d9db9c3805e0cb669662921457d96f3d3c04290ad5dcb3f6648bf264`)
  pins DXC `1527671533a955c40a7e43a68f767fde734c4cb5`.
- That DXC revision's [HLOperationLower.cpp](https://github.com/microsoft/DirectXShaderCompiler/blob/1527671533a955c40a7e43a68f767fde734c4cb5/lib/HLSL/HLOperationLower.cpp)
  maps default `ddx`/`ddy` to `DerivCoarseX`/`DerivCoarseY`. Full file SHA256:
  `6fa4d197dcfe073b0ddf69945af32452e615631c2c69b595c33a52845502d960`.

Cached Naga30.0.2 `src/back/spv/block.rs` instead maps unspecified control to
`OpDPdx`/`OpDPdy`, and explicit coarse to `OpDPdxCoarse`/`OpDPdyCoarse`.
The candidate now uses explicit coarse only for the source footprint. This
preserves the pinned reference choice without asking the Vulkan driver to
choose it. Naga IR tests check both axes/control and the frozen source's
unpacked default derivatives. Discard ordering, geometry, source snapshots,
texture samples and frozen gates are unchanged. No CPU source audit proves
device pixels: the root's next serialized run must still satisfy every gate.
Implicit plaster LOD and any remaining relief/HDR difference are independently
open; this checkpoint does not assume an explicit-gradient texture substitute.

## Separate sampler diagnosis

After the coarse fix the root's `stone-native-1796045500` run passed all seven
footprints (maximum error4.396e-6); 25 comparisons per device still failed.
Every relief case failed, five color cases and thirteen HDR cases failed.
UV coordinates differ at most4.77e-7 U /2.98e-8 V in the six front diagnostics;
wall16 has exact U everywhere, and all277 of its sample discrepancies above
.0005 occur at bit-identical UV. Matching coordinates and all mip bytes do not
prove an implicit-gradient sampling choice across backend/compiler paths.

The separate sampler mode adds counterfactual **diagnostic** graphs only.
It does not change the candidate's `scan` or the immutable frozen130 bundle or
policy. Seven existing diagnostic views (six front, first eye-oblique) use nine
kinds: coverage; actual UV; raw default/coarse/fine WGSL gradients; the actual
source `plasterScan` implicit sample; and the same TextureNode's default/coarse/
fine `.grad` samples. Texture gradient Y is positive WGSL dpdy, preserving the
WebGPU sampling coordinate convention rather than TSL's WebGL derivative flip.
No gradients are baked or estimated from CPU pixel neighbors. All40 complete
source packets/181014 vertices are preflighted; selected walls retain all their
original stone indices, authored attributes and source camera matrices.

Source uses the existing real-Three WebGPU loader, exact-device observer,
canonical seven assets/readiness, active uniform snapshots and warning/error
guards. A separate helper hash pins the graph generator and entry wrapper.
Limits tighten to63 raw jobs,16,515,072 saved bytes,33,030,144 repeated readback
bytes; metadata remains32 MiB. No HDR grade is performed in this mode.
The default source runner remains the original130-job experiment.

CPU-only source preparation:

```text
node scripts/rust-reference-stone-sampler.mjs --inspect-only --geometry ABS_GEOMETRY
```

Integration owner only, serial correctness lease (fresh output):

```text
node scripts/rust-reference-stone-sampler.mjs --gpu-authorized --geometry ABS_GEOMETRY --out docs/evidence/rust-stage8/stone-sampler-source-FRESH
```

Then rebuild the native example on the same committed source/helper files.
The capture reader preflights the complete source report and63 records before
requesting a device. It checks exact geometry/material/assets, pinned Chrome,
production hashes, exact observation-helper bytes, packed camera matrices,
actual WebGPU/active uploads, repeated uniform bytes, actual generated WGSL
sample/derivative operations via Naga, canonical sampler descriptors and shared
GPU texture/sampler identities. Existing seven coverage and six implicit sample
images must remain byte-exact to the immutable original source anchor. It
rejects missing/duplicate records, nonfinite values and nonzero clear pixels.

```text
node scripts/rust-native-stone-gpu.mjs --plan --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry ABS_GEOMETRY --sampler-source ABS_SOURCE_CAPTURE
node scripts/rust-native-stone-gpu.mjs --gpu-authorized --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry ABS_GEOMETRY --sampler-source ABS_SOURCE_CAPTURE --out docs/evidence/rust-stage8/stone-sampler-native-FRESH
```

Native retains the existing complete kit plus eight new diagnostic pipelines
borrowing its exact resources/bindings. The extra pipelines add no uniform,
texture, geometry or bind-group payload. Targets/views/readback are prepared
before the first draw; every actual draw and upload repeats exactly. The probe
compares every component with its corresponding source diagnostic and reports
every sample alternative against actual source implicit output, both within
source and across backends. This is explanation, not a newly fitted tolerance
or exclusion. `sampler_protocol_complete` only means a stable, complete
diagnostic capture; `substitution_qualified` and `native_qualified` remain
false. A subsequent substitution requires observed operation evidence and then
the unchanged full frozen130 every-pixel gates; failure to reproduce source
must remain explicit. Root owns all GPU execution. No benchmarks or host edits.

### DX12 diagnostic control

The actual source/native sampler captures `1796046500` completed all63 jobs.
Within each backend, implicit exactly equals its own coarse-gradient sample;
source coarse and Native Vulkan coarse still differ. At wall00-front,693
covered pixels have bit-identical captured UV plus all four coarse-gradient
scalars across backends;599 of those sampled RGBs differ (maximum red
.0027619004). Wall16-front has490 changed samples among560 such pixels
(maximum red .0032044053). These recorded-input observations narrow the issue
beyond coordinate drift, without proving a particular driver's filter scheme.
Actual WebGPU sampler descriptors agree: linear min/mag/mips, repeat U/V,
clamp W, LOD0–32, anisotropy4. Pinned Dawn's D3D12 implementation uses zero bias
and the standard anisotropic filter; cached wgpu-hal's Vulkan mapping uses
zero-default bias and anisotropy enabled/max4. Matching descriptors do not
guarantee cross-backend anisotropic filtering numerics: the
[Vulkan sampling specification](https://github.khronos.org/Vulkan-Site/spec/latest/chapters/textures.html#textures-texel-anisotropic-filtering)
leaves the scheme implementation-dependent. The Vulkan frozen gate remains
failed; no approximate filter or tolerance change is admitted.

`--backend dx12` is an explicit **private correctness probe** control. It
restricts instance creation to DX12, asserts the actual adapter backend and
rejects software adapters. Missing or `--backend vulkan` keeps the original
Vulkan route. Sampler mode still uses the same canonical inputs, eight
diagnostic pipelines, original candidate shader, ten mip hashes and63
observations. No host/native application backend is changed. The cached locked feature tree already enables
wgpu(default)→dx12→wgpu-core/dx12; no dependencies, versions or features changed.

Reuse the completed source capture, build the example, then run CPU preflight:

```text
node scripts/rust-native-stone-gpu.mjs --plan --backend dx12 --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry ABS_GEOMETRY --sampler-source ABS_SOURCE_CAPTURE
```

Only the integration owner's serialized GPU lease runs the same command with
`--gpu-authorized` and a fresh `--out`. The report records requested and actual
backends, including failure. Adapter/device/preparation Result errors preserve
their complete chain; textual initialization/validation panics are recorded as
failed/incomplete with their message. There is no alternate-backend fallback.
DX12 compiler settings remain wgpu30.0.2's cached default **Auto**, which may
select cached DXC or FXC; the report records that request and explicitly does
not claim an unexposed actual compiler identity. No DLL retrieval, compiler
override or install is added. Failure to initialize or reproduce source is
an explicit diagnostic result, never source/material/performance admission.

The root's actual DX12 sampler control (`stone-sampler-dx12-1796047100`) passed
all63 repeats, coverage, protocol and ten mip hashes. Actual backend was DX12;
source implicit versus Native DX12 implicit/coarse was byte-exact across all
four channels in every one of the seven views. This result does not pass the
failed Vulkan pixel gates or select a production backend.

The explicit option is also available for the **full unchanged frozen130**
experiment. Omit `--sampler-source`; it uses the committed source bundle and
the existing Native+recreated130-job comparisons, foreign/stale owners,
Portable2048 refusal and genuine Destroyed-callback/Result-error gates:

```text
node scripts/rust-native-stone-gpu.mjs --plan --backend dx12 --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry ABS_GEOMETRY
node scripts/rust-native-stone-gpu.mjs --gpu-authorized --backend dx12 --exe rust/target/debug/examples/stone_gpu.exe --assets public --geometry ABS_GEOMETRY --out docs/evidence/rust-stage8/stone-native-dx12-FRESH
```

Only root runs the second command under the exclusive correctness lease.
The full report remains `native-stone-gpu.json`. Its
`backend_qualification_scope.workload` distinguishes
`frozen130_native_recreated` from `sampler63`, records requested/actual backend,
and explicitly leaves other backends, production selection and any waiver of
Vulkan failures false. No shader, input, numerical threshold, coverage rule or
default backend changes accompany this control. Correctness remains separate
from native performance and portability qualification.
