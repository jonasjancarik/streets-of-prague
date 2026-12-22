# Native Source shop-sign lettering

## Whole shopfronts and the shop art sheet, 21 December 2026

`building_close/geometry/shopfront.rs` now builds the ground floor of every shop bay near
the camera as one front with its own door: painted timber with pilasters, 1960s to 1980s
aluminium over tiles or ribbed sheet, a flat modern panel, plastic frames in plaster, or
timber deep in a stone surround. A shop takes one bay or a pair. The sign is picked first
from its trade, and how the sign is made (lightbox, painted board, cut letters, neon, printed
banner) picks the kind of front; the historic centre and panel estates weight that choice
differently. The same mapped shop always gets the same front. Where a front doesn't fit
round a downpipe or a meter door, or the wall is too short, the older bay remains.

Fascias, hanging signs, posters, notices, window film and tiles come from one 2048 x 4608
sheet, `rust/assets/shop-art-v1.webp` with its list in the `.json`. Regenerate it with
`node assets/facades/shop-art.mjs`. All names and brands on it are invented. Shops the map
names show that name instead, written into one of 58 slots below the drawn part of the
sheet. Alpha is the cut-out up to one half
and the glow after dark above it. Its middle holds eight more shop interiors (a pub, a
restaurant, a tobacconist and so on), numbers 20 to 27 after the twenty of
`shop-displays.webp`, and the foot eight rows of goods, cut out, that stand on a podium
between the glass and the room. The sheet replaces the texture that held 58 streamed name
prints and takes 28 MB more GPU memory (`native_display::FRONT_BYTES`, 50.3 MB), and it adds no draw: pictures and tiles are ordinary
kind 13 faces whose colour holds the texture place and whose detail.w is
-(1 + closing hour + 32 x tile).

After dark each trade closes at its own hour. Pubs and corner shops stay lit late, some
windows stay lit all night, and others go dark or drop a shutter. Lit windows also shine on
the pavement through the contact-shade stream (alpha above one half, in three bands by
closing time).

## Connected native qualification, 1 December

Frozen `9f1f6fc8` (source `87c3a548`) passes the default ordinary route at
`docs/evidence/rust-playable-route/1796148070348-42404`. Rapier is compiled in
this candidate but remains unrequested for this run; the legacy Physical driving
baseline remains active. Six selected TPV, actual pedestrian Eye, bookshop Eye,
normal overhead, GPU-recreated and resumed views were reviewed. KERAMIKA and
KNIHKUPECTVÍ are visible on their genuine authored boards, with readable Czech
lettering and correct orientation. No new business, sign placement or text is
invented. Local lighting/shadows and far coarse facades remain broader limits.

The bookshop Eye submits 6 sign draws with 0 fallback; normal 100m overhead
submits 0 fine sign draws. The bank retains 25 chunks, 4,194,328 CPU bytes plus
94,155 embedded encoded bytes, and 5,592,412 GPU mip bytes. Readiness/draws and
the retained immutable source survive GPU recreation and fresh load. Actual
heading and player position are unchanged after the inspection.

The full walk/entry/Physical2_1→2_2/return/exit/settings/save/fresh route completes
with zero collisions. The bounded six-step cruise observer covers 213.7 simulated
seconds in 10.532 command-wall seconds (20.3×), with fixed 1/60s physics and
single-step sharp turns/interactions. Startup/captures are excluded; identical
trajectories, audio and render performance are not claimed. Source/atlas/cache
and observer hashes, word rows/locations and control sampling are retained.
Combined native feature/all-target Clippy, release and shared App/Render Wasm
checks pass. This does not qualify live R1 or close full visual/stage gates.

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
