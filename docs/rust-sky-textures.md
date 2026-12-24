# Source sky textures and ray checkpoint

**Since December 2026** the native game's `public/e0af0444/cloud-bank.webp` holds a cloud
volume and no longer the source's twelve by seven views; see
[sky composition](rust-sky-composition.md). The size, format, checks before decoding and
samplers below still hold. The measured bytes, fingerprints and comparisons with Chrome
describe the source's own `public/cloud-bank.webp`.

This CPU checkpoint does not install fog/dome resources, mutate SourceScene or
qualify the diagnostic solid background. BaseLightingNoPost remains unchanged.
The later [canonical admission checkpoint](rust-sky-admission.md) qualifies the
exact encoded asset/output pair against the actual source GPU upload; this
generic preparation API remains available for CPU investigation only.

`sky_textures::PreparedSkyTextures::decode(encoded, max_texture_dimension_2d)`
prepares the authored cloud bank as one retained top-row-first RGBA8 level.
`bank_rgba()`, `retained_cpu_bytes()` and `additional_texture_bytes()` expose
upload data and accounting. `NOISE_R8` is an immutable exported source lattice;
the existing shared-lighting cloud R8 is reused. No resource is created per ray.

The bank is linear **data**, including alpha: channels are integrated opacity,
skylight and two directional lighting terms. `skyAt` reads opacity from R and
direction from BA. Do not premultiply, sRGB-decode, flip rows or generate mips.
Future bank texture: RGBA8Unorm, clamp U/V, linear min/mag, explicit LOD0,
anisotropy 1. NOISE and the existing cloud map: R8Unorm, repeat U/V, linear,
explicit LOD0. Existing DFG clamp-linear and cloud repeat-linear samplers can be
shared in a later coherent layout; this checkpoint adds no bindings.

## Bounds and readiness

The actual versioned `public/cloud-bank.webp` is 1,368,848 encoded bytes,
2760 × 1610 (12 × 7 views of 224px with 3px borders). Its SHA256 is
`8965791cf3e1b243e026abcfccf59cc3f7b95d2d0f3178865a7254ae70a196d7`.
Before image decoder construction, an allocation-free preflight checks the
2MiB input bound, RIFF length, exact VP8X/ALPH/VP8 chunk order and lengths,
unanimated RGBA flags, exact outer and internal VP8 dimensions/keyframe/partition.
The output is 17,774,400 bytes; a future separate NOISE texture adds 65,536 bytes,
for 17,839,936 additional logical GPU texture bytes (no mip chain).

Native needs an actual texture dimension limit of at least 2760. The default
Portable profile's 2048 limit rejects this bank explicitly. This is a profile
gate, not evidence all browsers fail: actual browser/device limits need their
independent qualification. There is no rescale or fabricated ready bank.

On the canonical asset, allocation accounting for pinned image0.25.8 /
image-webp0.2.4 measured 408 allocations, 17,774,400 retained bytes and 46,719,904
peak live decoder/output bytes. Transient excess over retained output was
28,945,504 bytes; overlap with the caller's borrowed encoded buffer was
48,088,752 bytes. This counts requested Rust heap allocation sizes, not allocator
metadata, process RSS, staging/GPU allocations or frame performance.

**These are canonical measurements, not an arbitrary-input scratch cap.** The
image WebP wrapper does not expose the inner decoder's scratch allocator limit;
ALPH lossless Huffman tables can depend on the compressed payload. Before runtime
admission, validate the canonical versioned payload before decode or supply an
enforced decoder scratch bound for arbitrary replacements. No such runtime
identity boundary or GPU readiness is asserted by this CPU-only API.

## Reference evidence and decoder differences

`scripts/rust-reference-sky-textures.mjs` executes the actual AST declarations
NOISE_SIZE/LATTICE/NOISE from shading.ts using actual Three187 DataTexture in
Node 24.22.3/V8 13.6.233.17-node.63 and a blank Chrome 158.0.8127.89 /
V8 15.8.62.31 page with GPU/software rasterizer disabled. All 65,536 bytes match:
`9d0e2c6d0549dc4b2adce364288b8580e5513bb76e1bcdd2756517b5ce2dc805`.
The source integer LCG uses neither Math.sin nor Math.random. This does not
resolve the separately tracked wardrobe Math.sin engine-identity gate.

The actual cloudBank.ts TextureLoader callback is also executed on that blank
page (only the build-time BASE_URL is substituted). Its observed ready0→1,
2760 × 1610 image, clamp/linear, no-mip/no-flip/no-premultiply, NoColorSpace and
anisotropy 1 state are retained in the fixture, rather than inferred from names.

The script also records actual HTMLImage→Canvas2D and separately WebCodecs
ImageDecoder RGBA output (`colorSpaceConversion:none`, requested
`premultiplyAlpha:none`, native frame BGRA copied to RGBA), engine/source hashes
and 512 deterministic pixels per chain. Complete decoded chains are local cache
evidence. Rust output SHA256:
`8def536cd59f4c2452afd17ec3e2c2f4bd41586cf98111bfc3ea8509edc41046`.
It is **not byte-identical to these Chrome CPU probes**. Across the entire bank, maximum absolute
RGBA byte differences are [5,6,6,0] against Canvas and [3,3,3,0] against
WebCodecs. Alpha agrees throughout. Canvas additionally incurs its own color /
premultiply-roundtrip behavior; neither CPU path proves source GPU upload bytes.
The fixture retains each hash and per-channel counts/sums separately. Close RGB
is not exact authored-atlas/browser parity, and no renderer admission follows
from those CPU probes. The later actual source GPU-copy proof matches Rust
byte-for-byte and is recorded separately in [canonical admission](rust-sky-admission.md).

## Ray and sampler math

Inactive `sky_samples.wgsl` preserves source ray origin, height clamps, angular
12 × 7 view selection, 3px atlas borders, four-view interpolation and fair-cloud
channel reconstruction. Actual source AST subexpressions from the ready-bank
skyAt branch and vnoise callback run through a numeric TSL adapter for 396 rays
and 7 noise coordinates, with explicit bank/cloud sample values. Parsed/validated
WGSL helper IR agrees within 4e-5 relative-plus-one; this is CPU math evidence,
not GPU texture/filtering/precision evidence. Source float mod uses
`x-y*floor(x/y)`, including negative NOISE coordinates, rather than WGSL remainder.
The CPU bilinear sampler separately checks texel centers, repeat seams and clamp
edges without color transfer or alpha modification.

The [next pure composition/ray checkpoint](rust-sky-composition.md) qualifies
full sampled skyAt math separately. Current WGSL defines descending star
smoothstep; source zenith normalize remains explicitly degenerate. Neither
behavior is silently redefined here. Actual host graphics/showDome/camera inputs, coherent fog/dome
bindings, complete owner/resource readiness, resize/recreation, source GPU atlas
sampling and overhead/TPV/eye views remain required before activation.

To refresh: run the texture script, set SOP_SKY_DECODE_EVIDENCE to the lane cache
`sky-textures-chrome/rust.rgba` while running the sky_textures test, rerun the
texture script to record Rust comparisons, then run rust-reference-sky-samples.
No game, native GPU process or timing scenario is used.
