# Canonical source sky texture admission

**Since December 2026** the admitted picture is the native cloud volume baked by
`assets/sky/cloud_volume.py` (`native-cloud-volume-v1`). The checks are the same: exact
length and fingerprint before decoding, and the fingerprint of the decoded pixels. The
comparison with the source's GPU upload below was made with the source's earlier bank.

The previously reported RGB discrepancy compared Rust with CPU Canvas/WebCodecs
probes. **It is absent from the actual source rendering path.** The integration
owner ran the guarded source-copy probe on the serialized device, and all
17,774,400 unpadded texture bytes exactly match the existing Rust decoder output.
No derived raw pack, new large asset, decoder replacement or Cargo dependency is
needed. This checkpoint still adds no GPU resources, SourceScene generation,
active dome/fog profile or native producer.

## Actual source path and proof

Three 187 TextureLoader uses HTMLImageElement. cloudBank.ts sets flipY=false,
premultiplyAlpha=false, NoColorSpace and no mipmaps. The actual
WebGPUTextureUtils._copyImageToTexture method passes the image to
copyExternalImageToTexture with straight alpha and its descriptor's default sRGB
copy color space. NoColorSpace selects RGBA8Unorm texture sampling; it does not
itself bypass browser image extraction/conversion.

Pinned [Chromium 158 external_image_utils.cc](https://chromium.googlesource.com/chromium/src/+/refs/tags/158.0.8127.89/third_party/blink/renderer/modules/webgpu/external_image_utils.cc)
uses ImageExtractor for coded HTML images with the requested destination alpha
and color space. [ImageExtractor](https://chromium.googlesource.com/chromium/src/+/refs/tags/158.0.8127.89/third_party/blink/renderer/platform/graphics/gpu/image_extractor.cc)
can redecode coded images without alpha premultiplication. The pinned WebP
decoder chooses straight/premultiplied BGRA/RGBA modes as appropriate. Both the
Rust image-webp implementation and libwebp use their fancy upsampling paths;
there is no evidence supporting a switch to simple upsampling as a correction.
The precise intermediate stage responsible for differences among CPU image
consumers is not asserted here.

`scripts/rust-reference-sky-upload.mjs` loads the actual source cloudBank callback
and actual Three module, executes that actual upload method with its reusable
descriptors, observes the source/flags and reads back RGBA8Unorm. It requires
explicit --gpu-authorized and the integration owner's serialized device lease.
It has no game, shader, native scene or timing workload. This lane only prepared
and syntax-checked it; the integration owner performed the GPU run.

Reference: Chrome 158.0.8127.89, revision 1de57fa19722fa6d6841d4f596c394d015580656,
V8 15.8.62.31, real NVIDIA Blackwell adapter, isFallbackAdapter=false, Three 187.
Observed HTMLImage source, no flip, no premultiplication, sRGB copy tag, mip 0,
2760 × 1610. Readback uses 11264-byte padded rows, stripped to 11040-byte rows.
Source texture/Rust SHA256:
`8def536cd59f4c2452afd17ec3e2c2f4bd41586cf98111bfc3ea8509edc41046`.

The WebCodecs/raw unpremultiplied ImageBitmap candidate hashes d556…5766 and
differs by up to [3,3,3,0] RGBA bytes from the actual source copy; Canvas hashes
8942…030f and differs by up to [5,6,6,0]. Those probes remain separately identified.
Neither substitutes for the source GPU upload. Full byte comparison, engine,
adapter, actual source-method/asset hashes and pinned Chromium primary-file
hashes are retained in compact sky-admission.json.gz. Raw readbacks stay in
ignored local evidence. The guarded probe is not run by ordinary CPU tests.

## Qualified CPU boundary

`sky_admission::CanonicalSkyTextures::validate_encoded(encoded,max_dim)`:

1. Rejects any length other than 1,368,848 bytes before hashing/decoding.
2. Applies existing allocation-free structural and actual/profile dimension
   preflight: exact authored RIFF/VP8X/ALPH/VP8 shape and 2760 × 1610 dimensions.
3. Verifies the full original source SHA256 before constructing an image decoder:
   `8965791cf3e1b243e026abcfccf59cc3f7b95d2d0f3178865a7254ae70a196d7`.

`CanonicalSkyTextures::decode` then uses the pinned existing decoder and verifies
the entire output SHA256 against the actual source GPU reference. It returns a
private qualified wrapper, with readonly bank_rgba, version, retained_cpu_bytes
and additional_texture_bytes accessors. CanonicalSkyVersion has private fields
and only readonly metadata access; callers cannot supply a replacement hash or
convert an unqualified PreparedSkyTextures into this type. Future GPU sky
preparation must require this qualified wrapper. Generic PreparedSkyTextures is
retained for CPU investigation and does not grant runtime resource admission.

All structurally similar changed/foreign payloads are rejected before the image
decoder/output allocation. A decoder upgrade producing different bytes fails
the output fingerprint. An asset change requires a new explicitly qualified
version. The browser continues loading the original authored WebP.

Portable's default 2048 texture dimension rejects this bank; Native must supply
an actual/profile limit of at least 2760. Actual browser limits have their own
independent gate. No rescale, missing-bank readiness or browser release claim is
introduced.

## Allocation and integrity checks

Only the exact approved compressed payload reaches the decoder. This closes the
arbitrary-input Huffman scratch exposure for the canonical route, without
claiming that image 0.25.8 offers a generic scratch allocator cap.

Canonical checks succeed with zero heap allocations. Decode still requests 408
allocations, retains 17,774,400 pixel-heap bytes and peaks at 46,719,904 live Rust
heap bytes. Including the caller's borrowed 1,368,848-byte input gives 48,088,752
bytes. The regression enforces the 64MiB canonical preparation budget including
that overlap. The immutable version descriptor is static; wrapper/Vec headers
are ordinary inline state. Heap measurements exclude allocator metadata, process
RSS, call stacks, other prepared assets and GPU staging. No frame-time gain is
claimed. Future retained GPU bank+NOISE bytes remain 17,839,936; the existing cloud
map is shared and counted elsewhere.

The allocation-free SHA256 implementation uses fixed stack arrays and the
standard [FIPS 180-4](https://doi.org/10.6028/NIST.FIPS.180-4) algorithm. It is
private to public canonical asset fingerprints. It passes 129 actual NIST CAVP
short/long byte-message vectors and 19 independent Node crypto padding/binary
probes. The primary [NIST vector archive](https://csrc.nist.gov/projects/cryptographic-algorithm-validation-program/secure-hashing)
is pinned by SHA256 `929ef80b7b3418aca026643f6f248815913b60e01741a44bba9e118067f4c9b8`;
individual response-file hashes are retained in canonical-sha256.json.gz. These
are informal correctness tests, not NIST/CAVP/FIPS module validation. No new
crypto package, native library or Cargo change is introduced.

## Remaining admission work

The existing sampled composition/ray and atmosphere math is still inactive.
Coherent GPU fog/dome resources, private ownership/readiness/generation gates,
actual host graphics/camera producers, resize/capture/recreation and live
overhead/TPV/eye checks remain integration work. Actual GPU star/hash precision,
remaining source material families and full postFX/performance/browser release
gates remain distinct. BaseLightingNoPost stays available unchanged.
