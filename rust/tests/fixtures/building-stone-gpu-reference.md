# Stone source GPU reference checkpoint

This checkpoint supplies a guarded **source-only** capture, not an installed
native material. No renderer layout, host, facade replacement or Ready API is
changed. The complete corpus still has 181,014 vertices, all 17 surface kinds
and every auxiliary field. Stone kinds 2–4 alone cannot hide a complete coarse
wall. The other 14 kinds, plates, boards, steps and foot shading remain gates.

## CPU preparation

From the checkout root, use its existing cached toolchain and a fresh absolute
output directory (the Rust wrapper runs Cargo from `rust/`):

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS = '2'
$geometry = Join-Path $PWD '.codex-attachments/cache/stone-source-geometry-NEW'
./scripts/rust.ps1 run -p sop-world --example stone_reference_geometry --locked --offline '--' $geometry
node --test scripts/tests/building-stone-reference.test.mjs
node scripts/rust-reference-building-stone-gpu.mjs --inspect-only --geometry $geometry
```

The typed streaming JSON exporter invokes the already tested `PreparedFacade`
CPU handoff. It exports 40 complete source packets and their indexed stone
streams (41,460 indices). It reads at most 64 MiB of inflated fixture JSON and
uses the handoff's existing per-wall 64 MiB / 20 million work caps. Export JSON
and file-writing overlap are reference-tool costs, not charged as production
renderer memory or falsely included in that per-wall handoff accounting.

The reader authenticates the original gzip SHA and original geometry-source
hashes (only raw/LF/CRLF equivalence is allowed). It compares every retained
Float32 bit, every indexed vertex's 44+36-byte identity and triangle order
against the executed-source corpus. No invented UVs or missing sidecars are
filled in. The legacy 8-byte UV padding stays zero and is not bound by the
reference geometry. Binary packet v1 has a 64-byte little-endian header:
`SOPWALL1`, version=1, field count=12, twelve u32 word counts, then the twelve
Float32 bit streams in the existing handoff order.

## Root-owned serialized device run

After taking the exclusive correctness device lease, the integration owner runs:

```powershell
node scripts/rust-reference-building-stone-gpu.mjs --gpu-authorized --geometry $geometry --out docs/evidence/rust-stage8/stone-source-NEW
```

The script also takes the repository's exclusive `game-lock` slot (labelled
correctness, no timing). It requires installed Chrome **158.0.8127.89**, revision
`@1de57fa19722fa6d6841d4f596c394d015580656`, real nonfallback WebGPU and Three
**0.187.0**. It never starts the game. No child lane has executed this command.
The whole lock/launch/device/capture/host-grade work has one 180-second deadline,
with elapsed-time checks and awaited event-loop turns every 128 CPU pixels.
Cleanup has a separate bounded 10-second grace and releases the lock even after
launch/close rejection. Unobserved or failed cleanup is an error. A complete
report is written only after successful cleanup. Errors preserve partial raw
artifacts and an explicit `session_complete:false` failure report; they never
turn qualification true. Prior evidence/output directories are never overwritten.

The genuine source factories, selected source constant declarations, complete
source common/buildings graphs, source Sky/grade/cloud modules, source main fog
block and sun-position statement execute in a blank page. The single reviewed
specialization removes **only** `lampLit(node, positionWorld, true);` from the
`street-facade` port. Other local-lamp entry points throw if reached. This is the
current base profile's absence of local lamps, not full source lighting parity.

`TextureLoader` / atlas loaders complete before graph construction. Genuine
facade atlas+mask, finish plaster+masks+shops+source-font signs, reflection strips
and passage texture are loaded, including dormant graph dependencies. The
source desktop pointer policy is asserted; no coarse-pointer/texture stub is
injected. The seven WebPs total **2,905,776 encoded bytes** on this source tree.
All source, Three modules and asset hashes are recorded in the report.

Reference-only bounds are explicit: each encoded asset <=32 MiB, aggregate
<=64 MiB; image headers/dimensions are checked before browser decoding; source
array is exactly 256×512×144. Adapter requires at least 4096 in 2D and 144 array
layers. Descriptor guards cap cumulative logical texture creation at 256 MiB
and buffer creation at 128 MiB. The atlas alone is roughly 100 MiB with mips.
Its source packing has **226,492,416 bytes** of simultaneous typed pixel arrays,
plus a nominal 75,497,472-byte Canvas backing and image-decoder/browser overhead.
These are known input/output/descriptor bounds, **not an arbitrary browser
decoder, Canvas, JavaScript, pipeline or driver heap ceiling**. They are separate
from the eventual small native stone kit and do not qualify Portable rendering.

## Observation protocol and future comparison gate

All 40 complete wall packets are retained; the 38 nonempty stone subsets receive
source Lambert linear HDR and exact raw coverage captures. The two empty stone
subsets remain explicit in the manifest and cause no fabricated draw.
Five styles plus a rotated wall receive color, zero-emissive, geometry-world
normal, relief-view normal, plaster sample, UV/derivative footprint and view
depth/sky-AO captures. Additional fixtures exercise wet, dirt off, cutaway, fog
and an oblique 1.75 m eye camera. Diagnostic cameras are explicit fixture policy,
not a substitute for live TPV camera production. The fog fixture frames the
actual wall from 200 m with an explicitly recomputed perspective; eye reach
remains the explicit 350 m source input. The model matrix stays identity.

HDR uses RGBA16Float with source fog, no material tone/encoding. Intrinsic
diagnostics use RGBA32Float, source mask and no fog. Clear background is
transparent diagnostic black, not a source dome. Every raw image is repeated
and must be byte-identical; all diagnostic values must be finite; coverage must
be exact binary RGBA and baseline images must be nonempty. **Every pixel is
included; no post-hoc edge exclusion is permitted.** Source depth is LessEqual,
FrontSide, opaque, depth-write/fog true and black emissive. No Standard substitute.

The bound is 192 saved jobs, 48 MiB saved raw bytes, 96 MiB actual raw readback
including repeats, 32 MiB aggregate shader/uniform metadata, plus a separate
12 MiB aggregate CPU-grade output cap reserved before allocating each image.
Native numeric/HDR
comparison tolerances are deliberately not inferred from a candidate: actual
source output, repeated stability, full WGSL and live matrix/binding capture
must be reviewed first and the exact arithmetic/HDR/coverage gates frozen
**before** native kit implementation/comparison. Texture and mask gates remain
exact; the already qualified source/native plaster mip proof is unchanged.

Each capture records physical 128² extent, actual Three f64 projection/world/view,
and the exact RenderObject observed at `backend.draw` after node/binding updates.
Its `getBindings()` and `backend.get(binding).buffer` identify active uniforms,
names/types/values, byte offsets, actual packed bytes and binding aliases. Active
sampled-texture/sampler names and GPU identities remain linked to source texture
descriptors. Complete WGSL comes from that RenderObject's actual builder state,
including when another mesh shares the cached state; no debug recompilation or
historical builder callback is substituted for the current draw.

Mesh modelView/normal fields are retained only as explicitly nonauthoritative
diagnostics, with a status comparing them against the current composed view.
Three need not refresh or consume those fields on the actual optimized path.
**The active bound uniform bytes take precedence.** A later <=96-byte family-only
normal packet must follow actual observed matrices and transpose/order.
Camera80 and shared Lighting remain unchanged; no matrix is reconstructed from
VP rows. Global descriptor/bind metadata is retained once, and the unchanged
32 MiB metadata cap now charges saved draw records plus the exact final report,
including helper hashes and its own byte-count field.

An independent existing source grade/Three RenderOutput **CPU callback** applies
to the captured half-float HDR bytes and records encoded RGBA hashes. It is
explicitly not a source GPU output-pass or whole postFX qualification. AO beyond
the current source sky attribute, local/geometric shadows, missing materials,
environment/reflections/car coat, dome, full postFX, producer limits, visual
acceptance and performance remain separate gates. No FPS claim is made.

## Failed initial source attempt and corrected admission guards

The integration owner's first 130-draw attempt did **not** produce a source
WebGPU reference. Device/queue Proxies crossed the Canvas WebIDL brand boundary;
Three fell back to WebGL. The artifacts contain `#version 300 es` and no observed
GPU uniform writes. They remain preserved failure evidence, never a golden,
normal-transform ABI source, numerical-tolerance basis or native qualification.
The same attempt exposed per-pixel AST transpilation in the legacy CPU grade
adapter; host processing was interrupted and remains explicitly incomplete.

The corrected harness keeps exact real branded GPUDevice/GPUQueue objects and
observes own methods using originals bound to those objects. It passes the real
device into Three, immediately requires `backend.isWebGPUBackend===true` and
exact backend/device identity, and checks actual requested features. Every draw
must produce WGSL `@vertex`/`@fragment` entry points, observed GPU uniform uploads
and texture/uniform-buffer resources. GLSL, missing uploads, warnings/page errors
or fallback fail closed. Browser messages/errors are bounded and retained in
failure reports. The harness uses the initialized renderer's current `render()`
method so it need not suppress deprecated-API warnings.

`prepareSourceOutput(input)` compiles the exact existing grade callback once per
owned immutable frame snapshot. The legacy `sourceOutput` stays unchanged; the
prepared closure retains the same RenderOutput setup and arithmetic. No global
frame cache or per-pixel transpilation is introduced. Offline tests compare
exact numerical results against the legacy API over actual source states,
half-float HDR/alpha, mutated inputs and reordered/interleaved closures. These
tests and mocked brand/backend guards are CPU contracts, not the still-required
corrected real GPU source capture. The native material kit remains unapproved.

## Completed root source capture and frozen comparison policy

Root's completed source-only capture is
`docs/evidence/rust-stage8/stone-source-1796040500`. All 130 jobs use the exact
real Chrome WebGPU device on the nonfallback NVIDIA Blackwell adapter. Raw
pixels and current active packed uniform bytes repeat exactly. Browser warnings,
page errors and uncaptured GPU errors are empty; cleanup completes. The capture
uses 56,885,248 readback bytes, 28,442,624 saved raw bytes, 2,818,048 CPU-grade bytes
and 8,168,781 metadata bytes. Logical source-reference creation is 125,872,972
texture bytes and 59,854,632 buffer bytes. The uniform observer creates 398,824
CPU bytes. These remain reference-only costs, not native stone-kit performance.

The two object mat3 uniforms in the actual HDR shader are identity for the
identity-model corpus, including the oblique eye case. Actual cameraViewMatrix
GPU bytes drive the source normal round trips. Mesh normal/modelView fields are
stale in several cases; their explicit nonauthoritative status must be respected.
The final family camera/normal ABI must follow the actual shader/binding facts,
without reconstructing a view matrix from VP or changing the shared Camera80 and
Lighting layouts by inference.

The source-only preview of front/wet/clean/cut/fog/eye and rotated/style examples
was inspected. It shows the selected stone pieces, not complete facades: the
other fourteen surface kinds and auxiliary drawables remain gates.

Before any native kit implementation, root froze the exact per-pixel rules in
`building-stone-gpu-gates.json`. Coverage/background/alpha, geometry identity,
input texture bytes/mips and zero emissive are exact. Fixed small float/filter
allowances apply to named diagnostics; HDR must satisfy both a four-finite-half
step bound and its absolute/relative bound. The independent CPU-grade comparison
allows at most two RGB byte codes per pixel. No edge exclusion, percentile
allowance or post-candidate widening is permitted. These deliberately scoped
first-profile gates are not universal GPU accuracy guarantees or a source GPU
output-pass qualification.

`scripts/rust-pack-building-stone-reference.mjs` packages this completed capture
offline, checking provenance, every raw/grade artifact, repeat receipts and the
existing input/output bounds. It deduplicates the 18 actual WGSL programs without
dropping active bindings or uniform bytes. The committed gzip reference has a
64 MiB inflated bound and preserves all 130 raw images and 43 source CPU grades.
It is a source reference, not native readiness or complete-scene qualification.

```text
node scripts/rust-pack-building-stone-reference.mjs --evidence docs/evidence/rust-stage8/stone-source-1796040500 --check
```

A later genuine WebGPU attempt passed 102 raw draws/repeats without browser
messages, then correctly aborted on the 32 MiB metadata gate. The old observer
selected historic builders using mesh **or** reused material identity and kept
every retired uniform buffer's last write. Those incomplete artifacts do not
freeze normal inputs or comparison tolerances either.

The corrected active-draw observer requires exact mesh, material, camera and
target identity and one real backend draw. It merges partial `writeBuffer`
updates into zero-initialized state keyed weakly by each observed real uniform
buffer, with 64 KiB per-buffer and 8 MiB cumulative observer-byte caps. It never
retains retired GPU buffers through a global history map. A buffer is copied
once per snapshot, preserving every active alias. Actual creation, size, write
bounds/alignment and exact full active CPU/GPU packed-byte agreement are checked.
Known real zero-initialized buffers with no source writes are recorded explicitly
only if every active CPU byte is zero; they are never labelled observed uploads.
Missing groups/buffers, nonzero missing writes, stale bytes, unknown binding
types and duplicate uniform declarations fail closed. Snapshots own their data,
and repeated draws must preserve exact active packed bytes as well as pixels.

`reference_helper_hashes` separately pins the exact runner, GPU page module,
source module adapter, device/session observers, grade adapter and Rust geometry
exporter. Actual source/Three/asset hashes remain separate. No metadata cap was
raised, no source fields or active uniforms were silently dropped, and no new
native material/whole-wall readiness is admitted by these observer corrections.
