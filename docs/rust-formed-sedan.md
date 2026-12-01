# Formed Sedan: complete cold CPU packet, not render readiness

The live preformed Sedan remains the bounded NativeProfile. This optional packet
is the complete output of the original `bodyGeometry('sedan', undefined, true,
{shell: sedan_coachwork})`, not a shell substituted into the existing Phong bank.
It does not change physics, variants, the formed Hatch, SELF or NPC appearances.

Generate locally, without a browser, Canvas or GPU:

```powershell
node scripts/rust-generate-formed-sedan.mjs
./scripts/rust.ps1 test -p sop-world --test formed_sedan --locked --offline -- --ignored --nocapture
```

The ignored working file is `.codex-attachments/cache/formed-sedan-v1.bin`.
`native_near_traffic::prepare(path, assets)` keeps its existing signature and
tries that filename beside the actual near-traffic cache. Its new
`Prepared.formed_sedan_cpu: Result<Arc<PreparedFormedSedan>, String>` preserves
missing/rejected preparation as a diagnostic; `bodies` is never replaced.
Actual absent upholstery is distinct from transport/read failure.

`models::formed_sedan::PreparedFormedSedan::decode(cache, cars_glb, sedan_glb,
upholstery: Option<&[u8]>)` returns a distinct owner, complete `body`, original
materials JSON and provenance. `identity/owns`, `retained_bytes`,
`upholstery_source` and cold `readiness()` support the next resource checkpoint.
Readiness deliberately reports `render_ready=false`, even when every available
asset passed. This is not a GPU bank or an install capability.

## Source and completeness

The generator executes the real TypeScript builder and GLTFLoader/MeshoptDecoder.
It pins Three revision 187, all six relevant source-file hashes, its own hash,
raw asset hashes, the output geometry hash and the complete aligned decoded-view
hash. No source assets are changed or embedded in a new committed artifact.

| Actual input | SHA-256 |
| --- | --- |
| `cars.glb`, 2,156,412 B | `516f7d0a8930584adbd87ea915ee5e31da9f4888cda52886a65947778cacb6d7` |
| `sedan-street.glb`, 889,928 B | `ab55bf030980c9759c4f9810505c76a1096e2ce25c16bf10b83322c251798559` |
| `sedan-upholstery.webp`, 146,220 B | `fc66e4b7b4d69fd614fc06fce9faf4d610aecf23a38580a84455803ea0528125` |

All 84,006 vertices and 368,424 indices survive. The original source groups are
opaque `0..355320` and glazing `355320..368424`. Authored cavity is already
multiplied into the source vertex colors by `bodyGeometry`; it is not discarded
or applied twice. Fractional finish codes 1–8, hinges 14/15 for instruments and
16 for upholstery, touring wheels, cabin, plate slots, underside and canonical
door pivots are retained. The complete payload hash is
`dbe159921384b9ad8c92e348a815eb6cfabcc10fe9e8ac59fd22cd489d73f7d1`.

The native decoder separately admits the actual unfiltered scalar-f32 `_CAVITY`
stream. It retains the custom attribute in raw validated source metadata rather
than stripping it to satisfy the generic glTF semantic build. Generic Model's
accepted layouts/extensions are unchanged. All 320 expanded views, including
padding, match executed Three byte-for-byte: 2,352,768 B, SHA-256
`263d9d724f3d86f9efd06356ce73d1abe92dc5efea6133c59041c86c3d214bd1`.
Compressed preparation is explicitly unsupported on Wasm until its real decoder
is connected; shared code still compiles there.

## Bounds and lifetime

Version 1 has a 64 B header: magic `SOPFORM1`, little-endian u32 version,
metadata length, vertex count, index count, vertex stride 52, payload length;
then SHA-256 of metadata + payload. JSON follows, then complete float32 vertices
and uint32 indices. Header/length/hash/count/metadata/asset checks precede expanded
geometry allocation. There are no external buffer/image URIs.

Encoded cache and retained formed CPU budgets are independently 16 MiB; metadata
is at most 256 KiB, class geometry at most 131,072 vertices/524,288 indices. Native
decoded-view output is also capped at 16 MiB before allocation. Canonical source
hashes are checked before decoder admission. Decoder output is released before
the derived geometry is allocated. Plans/JSON are bounded cold scratch, not
per-frame data; this is not a process-RSS or arbitrary-input decoder-scratch claim.

The current cache is 5,850,966 B (8,894 B metadata + 64 B header + 5,842,008 B
geometry). The retained bundle before instrument attachment is 6,060,868 B including encoded upholstery and a
conservative eight-times-JSON metadata reservation. Input cache/assets overlap
the cold preparation and are not included in retained bytes. The base all-eight
bank's 8,704,052 B geometry is kept: combined base + formed geometry is
14,546,060 B. A future complete replacement would be 13,568,280 B geometry.
Texture resources are separate; no geometry cap was increased to admit them.
The actual cold native loader reports base CPU 8,712,774 B, driver CPU 754,540 B
and formed CPU 6,060,868 B (15,528,182 B combined reported owners, before the
outer wrapper and allocator overhead). No GPU memory is created by this loader.

## Texture and next forward-family contract

| Actual source texture | Contract | Future full RGBA8 mip bytes |
| --- | --- | ---: |
| `sedanWeave()` / authored WebP | 512×512, linear NoColorSpace, repeat S/T, linear mip sampling, anisotropy 4 | 1,398,100 |
| `sedanInstruments()` | 512×256 source Canvas, sRGB, clamp S/T, linear mip sampling, anisotropy 4 | 699,052 |

The authored upholstery bytes are retained and authenticated, not claimed as
decoded/upload-ready. There is no authored instrument image in `public/`; the
source Canvas includes Arial 12/9 text and the gauge/map art. Its genuine cold
export is now available as a separate optional resource (below). Future complete
texture resources require 2,097,152 B GPU mip storage, plus explicitly accounted
decoded/upload overlap and the existing shared plate atlas. No blank texture or
material-readiness alias is created.

The next coherent GPU checkpoint must prepare a single instanced family with
opaque `cars-coachwork` and blended `cars-coachglass` pipelines, preserving the
existing City-ID, source door/wheel/registration history and 1/4 sample Scene
lifetime. Required material semantics include source Physical paint/metal/fabric/
optic roughness, metalness and clearcoat; wet controls; actual dial/cloth UVs;
source glazing opacity by height/rear/cover/grazing; normalized wheel roll and
source 10 mm tyre contact shaping. The actual occupied flag and actual speed
must produce the source instrument engine encoding; geometry alone is not Ready.
The old Phong closure, integer paint tags and constant glass alpha cannot stand
in for these inputs. Source sky/car-coat/probe/local-light and deformation
coverage must be named honestly rather than fabricated.

Only after complete material/texture/input/GPU resources are prepared and actual
TPV/eye/overhead views are inspected may the optional family replace the Sedan
draws atomically. Until then the existing complete preformed body stays visible.
No device checks, GPU measurements or performance claims were made in these CPU
checkpoints.

## Genuine source instrument pixels

`scripts/rust-generate-sedan-instruments.mjs` executes the unchanged
`src/sedanFinish.ts::sedanInstruments` declarations against actual Three 187
CanvasTexture on a blank installed Chrome page. It uses a fresh owned workspace
profile, keeps the Chromium sandbox, disables GPU/software rasterizer/WebGL and
background networking, aborts every page request and verifies zero requests.
There is no game, source geometry change, font download or personal profile.
The actual source's ten fillText labels (0–240 in steps of 30, plus km/h), Arial
metrics/font-file hash, source/function/Three/exporter hashes and Chrome/V8
versions are recorded. Only rendered public-derived pixels and provenance are
committed; neither fonts nor browser profiles are packaged.

The versioned `rust/assets/sedan-instruments-v1.bin.gz` is 21,751 B. Its 526,743 B
decoded cache has a 64 B `SOPSDI01` header, bounded metadata and 524,288 B original
top-left RGBA8 pixels. The cache SHA-256 is
`ae4703b2a64abf1a0a72cb4ffe2d328f89daf21e7fda4ea8c48a8b745474c22c`;
pixel SHA-256 is
`8eac0d6850bbca4f8dce7a35e6e426ce79420f7f67cac8ee28aa62774a58dd45`.
The observed provider is Chrome 158.0.8127.89 / V8 15.8.62.31 on Windows, with
Arial from the recorded installed font. This is a versioned canonical asset,
not an all-browser/OS font identity claim or a new numerical comparison corpus.

Cold host use, before putting the formed owner in its Arc:

```rust
use sop_world::models::formed_sedan::textures::InstrumentTexture;
let pixels = std::sync::Arc::new(InstrumentTexture::from_embedded()?);
formed.attach_instruments(pixels)?;
```

`from_embedded()` bounds compressed input to 256 KiB and inflate scratch capacity
to 1 MiB+1. `decode(raw_cache)` preflights dimensions/lengths and authenticates
the entire cache and source pixels before storing the output. Retained CPU is
543,488 B, including a conservative metadata reservation; charge this immutable
owner once. Static compressed executable bytes are separate. Inflated-cache
scratch, the retained owner and an optional caller-provided 524,288 B row-flip
upload buffer overlap only during cold preparation; their logical capacities
are below 4 MiB. This is not a process-RSS claim.

`rgba_top_left()` retains the actual Canvas rows. `contract()` exposes sRGB,
clamp S/T, linear min/mag/mip filtering, anisotropy 4 and flipY=true with no
premultiplication. `write_flipped_base(&mut [u8])` reverses rows once for native
RGBA8UnormSrgb upload without changing source UVs; a wrong output size is atomic
error. Ten GPU mip levels require 699,052 B. They are a future preparation
requirement, not a CPU approximation or a claim that GPU mips are ready.

`attach_instruments` validates actual source identity (only exact LF/CRLF
equivalence), retained budget and immutable texture owner before mutation;
replacing an attached owner is rejected. Geometry and its cache hash
`8ec24553…` are unchanged. The formed bundle reports 6,604,356 B retained with
this attachment, source pixels ready and GPU/material readiness still false.
The old optional decoder signature and complete live preformed bank remain.

The one review image stays ignored at
`.codex-attachments/cache/sedan-instruments/sedan-instruments.png`.
