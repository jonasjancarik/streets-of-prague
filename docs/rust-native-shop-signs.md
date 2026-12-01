# Native Source shop-sign lettering

Actual facade kind13 now retains its source facade/detail/sky stream and uses
Source's printed Czech trade-word mask. Existing plain boards remain the fallback
if its optional material cannot prepare. This adds neither businesses nor new
sign locations, a general font renderer, metro rides or physics.

## Source artwork and actual route

src/facadeFinishes.ts shopLetters is executed directly by
scripts/rust-generate-shop-signs.mjs on an intercepted blank page, with GPU and
software rasterizer disabled and no server/station/game request. The original
SIGN_WORDS, Canvas commands, fonts and Three CanvasTexture state are used. The
canonical32-row512x2048 bank was exported with Chrome158.0.8127.89. The retained
asset is rust/assets/facade-shop-signs-v1.bin (94,155 bytes), SHA256
fef5e2933f6cbe30100215b6d168f66c5ccd9eed9313a1a483943bd9c7d69037.
It contains relative Source/generator digests, version, original Canvas digest,
upload digest, original words, texture state and browser provenance. The generated
descriptor binds the complete bank plus Source and decoded pixels. No font files
or private absolute source paths are included.

Source CanvasTexture has NoColorSpace, flipY=true and anisotropy4. Raw Canvas
rows are flipped exactly once by the exporter into upload order; the worker does
not flip them again. Its decoded RGBA is grayscale ink with opaque alpha. Native
uses the same single Rgba8Unorm constant for capability checks, texture and mip
targets, avoiding the earlier separately recorded masonry format mismatch.

Existing directed route caches contain81 kind13 triangles on2_1 and56 on2_2.
The real KERAMIKA (row3) front-facing board is at
[8.079609,16.550316,176.507853],9.223473m from the default walker. The nearest
board at[8.414327,16.219745,184.575607],5.743244m away, is row0 KNIHKUPECTVÍ.
The initial proposal paired that nearest distance with the wrong word; the actual
per-vertex audit corrects it. No geometry/player position is patched. These are
the Source's authored trade words, not inferred modern business names.

## Bounded owners and material

The shared sop-world::models::facade_shop_signs leaf decodes the embedded
hash-authenticated artifact on a worker; no new dependencies or public-file
loader are needed. Header/metadata/decode lengths and source texture profile are
bounded before output allocation. Cold requested heap peak4,271,404 bytes plus
94,155 borrowed encoded input fits the existing10MiB admission; warm decode is
checked too. Pixels retain4,194,304 bytes,4,194,328 with the Vec owner. The compiled
encoded bank is an additional94,155 static bytes. Ordinary GPU recreation reuses
one retained Arc; overlapping independent old/new CPU owners must be counted
separately rather than claimed free.

The12-level RGBA8 texture payload is5,592,412 bytes. Logical GPU/upload overlap
is9,786,720 bytes (mips+base upload+4-byte mip uniform), within the existing12MiB
raw-mask preparation admission. Driver/compiler/binding overhead is separate;
no global budgets were raised. Geometry/index/36-byte sidecars use the existing
facade caps/tile ticket and retain original winding and a FlatLit fallback.

The shader uses literal Source sign U/V/row selection and mixes board paint with
(.81,.72,.53) by RED ink, then actual contact/wet, CloseRelief*.16 plaster normal,
sky AO and the current native Lambert/cloud/fog profile. It shares Window's
current wet/relief frame, plaster/atlas/tables and Stone/atmosphere resources;
there is one new mask, retained binding and cold pipeline. No per-frame texture,
pipeline, file IO or allocation is added. Source local lights/shadows/full visual
parity remain current-profile limits. No pixel-identity claim is made.

Cold preparation precedes SourceScene. Status/capture shop_sign_material reports
ready/error, source hash, static encoded bytes, retained CPU/GPU bytes and chunks.
DrawStats reports world_shop_sign_draws/fallback. Missing material keeps actual
boards, with explicit fallback diagnostics. GPU recovery creates a device-owned
kit from the retained canonical CPU owner; ordinary scene changes retain artwork.

## Packaging and focused qualification

The generated bank is compiled into the executable, like the existing Source
marker/sign assets. No runtime flag or external-public-file closure expands.
A future frozen executable/hash therefore owns packaging closure; this slice
creates no new preview ZIP or release qualification.

Focused checks cover the real32 rows/source digest/decode envelope/corruption,
WGSL/caps/Send,17-kind membership and actual2_1/2_2 cache counts, plus affected
material regressions, strict Clippy and shared Render Wasm. Root owns the device
and image review; no lane game/GPU/performance run occurs.

```powershell
node scripts/rust-route-smoke.mjs --binary=ABSOLUTE_NEW_QUALIFIED_EXE --fast --shop-sign-check --device-loss --seed-profile=docs/evidence/rust-traffic-smoke/1796057010397-45272/profile --facade-cache=.codex-attachments/cache/facade-directed-route
```

The observer uses the actual cached KERAMIKA face for TPV/foot-eye and a second
nearby KNIHKUPECTVÍ foot-eye view for accented text, then normal100m overview. It
looks using ordinary controls, preserves the real player position, restores the
actual heading through Eye/orbit before continuing the established Physical
route, and checks recovered material/draw readiness. Result and failure context
retain source audit, observer SHA and returned actual heading/position receipt.
Draw submission alone does not prove a readable word; Root must review the
ordinary pictures, normals, seams, missing/fallback draws and text orientation.
