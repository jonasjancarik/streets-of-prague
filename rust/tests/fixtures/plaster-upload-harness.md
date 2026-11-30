# Source plaster upload/mip qualification harness

This checkpoint **writes the harness; it has not executed the GPU path**.
It introduces no renderer layout, retained material resource, native producer,
whole-wall readiness or coarse-wall hiding. `gpu_qualified` remains false even
after a successful capture, pending integration review and a separately qualified
canonical resource boundary.

## Offline preparation and checks

From the checkout root, use a fresh candidate directory. The CPU exporter never
creates a device and refuses to overwrite an existing directory or file:

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS = '2'
$plasterAsset = Join-Path $PWD 'public/street-plaster.webp'
$plasterCandidate = Join-Path $PWD '.codex-attachments/cache/plaster-candidate-NEW'
./scripts/rust.ps1 run -p sop-render --example plaster_candidate --locked --offline '--' '--asset' $plasterAsset '--out' $plasterCandidate
node scripts/rust-reference-plaster-upload.mjs --inspect-only --candidate $plasterCandidate
node --test scripts/tests/plaster-upload-reference.test.mjs
```

`--inspect-only` validates the compiled Rust helper fingerprint, canonical source
identity, all ten dimensions/file lengths/body hashes, exact source sampler
settings and the complete CPU mip chain against an independent raw-linear center
sampling/half-up implementation. It launches no browser. File reads are capped
on the opened descriptor, including an exact-length read and trailing-byte check;
the manifest is at most 64 KiB and total mip payload is 2,184,520 bytes. Filenames
come from the fixed dimension plan, never from arbitrary manifest paths.

Regenerate a fresh CPU candidate after a source checkout/line-ending change: its
manifest fingerprints the actual helper bytes compiled into that executable.
This is provenance, not permission to replace canonical image/output hashes.

Seven offline Node tests cover descriptor/identity/readiness rejection, bounded
reads, source orientation, aligned readback offsets, odd-size center sampling,
linear-vs-sRGB filtering, exact `.5` tie diagnostics and the lease guard. The
actual Rust CPU export and complete `--inspect-only` path were run successfully.
Strict Clippy passes for the new example. No GPU process was launched.

## Integration owner only: serialized GPU command

After the CPU checks and an exclusive correctness-device lease, use a fresh
ignored evidence directory:

```powershell
$plasterEvidence = Join-Path $PWD 'docs/evidence/rust-stage8/plaster-upload-NEW'
node scripts/rust-reference-plaster-upload.mjs --gpu-authorized --candidate $plasterCandidate --out $plasterEvidence
```

The baseline is Chrome **158.0.8127.89**, revision
`@1de57fa19722fa6d6841d4f596c394d015580656`, installed Three **0.187.0**.
The harness requests a real high-performance nonfallback adapter and records
adapter identity/features, limits, browser/platform/Node versions and hashes of
served source/Three modules, assets, scripts, CPU implementation and manifest.
There is no game scene, native renderer, timing or performance qualification.

The actual `facadeFinishes.ts` module runs with only BASE_URL substituted. Actual
TextureLoader/ImageLoader decode the images. The harness waits for the source's
atomic plaster + mask callback; shop/font generation also follows source, but
only plaster is uploaded to the measured GPU texture. The source masks' 3072
height is a CPU-loaded dependency here, not a Portable GPU resource claim.

It executes actual Three187 `getFormat`, `WebGPUUtils.getTextureSampleData`,
`WebGPUTextureUtils.createTexture`, `updateSampler`, `_copyImageToTexture` and
`generateMipmaps`/`WebGPUTexturePassUtils` cached render bundles. Descriptors and
copy flags are observed before the actual device calls, not reconstructed after
the fact. Source state must be RGBA8Unorm/NoColorSpace, repeat S/T, flipY=true,
no premultiplication, anisotropy 4 and linear mag/min/mipmap. Both error scopes
are popped in LIFO order before awaiting them. Validation/OOM/uncaptured errors
or a swallowed source-copy exception fail the capture. Resources are destroyed.

## Exact evidence and budgets

All ten source mips (640,320,160,80,40,20,10,5,2,1) are copied into one aligned
readback buffer. Per-level row padding is stripped, and full raw bytes/hashes
are preserved separately from the CPU candidate. Existing evidence directories
and raw files are never overwritten; no golden/threshold is changed.

Known GPU texture/buffer payload during this probe:

| Item | Bytes |
| --- | ---: |
| Complete RGBA8 texture/mip payload | 2,184,520 |
| All ten aligned readbacks | 2,231,808 |
| Actual source flip/no-flip uniform buffers | 8 |
| Total | 4,416,336 |

These are logical payload bytes. They exclude driver/sampler/pipeline/bind-group
allocations and browser image/font/JavaScript/base64/transport heaps. The source
encoded plaster is exactly 120,538 bytes; the prior CPU preparation regression
measured 2,867,200 requested heap peak plus input overlap. This harness does not
claim an enforced browser-process or arbitrary-decoder scratch ceiling.
The 640 dimension fits the Portable2048 profile; actual browser/device release
capabilities remain independent gates.

The CPU candidate retains original top-row-first pixels. Actual source upload
uses flipY=true. For **each** level the report compares raw GPU bytes against
both original CPU rows and independently reversed CPU rows, with exact changed
counts, channel maxima, signed histograms and full hashes. Orientation is never
silently chosen to make a comparison pass.

For each lower mip, a second diagnostic resamples the **previous actual GPU
mip**, isolating propagation from base decoding and earlier rounding. It reports
mathematically exact binary `.5` ties, half-up/ties-to-even matches, distance from
the ideal and examples. No epsilon or broad RGB tolerance authorizes acceptance.
Differences remain evidence for the source shader/filter/UNORM implementation;
they do not silently rewrite the CPU or GPU reference.

The integration owner must inspect the actual results before freezing any
canonical GPU output/mip admission or proposing retained family bindings. A
partial stone family still cannot hide the complete coarse wall. Texture-copy
proof does not qualify anisotropic shading pixels, Lambert material lighting,
all facade families, live source attributes or native visual/performance gates.
