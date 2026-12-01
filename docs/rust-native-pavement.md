# Native surveyed pavement mosaic

This slice draws Source pattern 16 on actual level-zero `roads.pavement` only.
Source uses `COLORS.path` (`#d8cbb6`) for that layer. Setts, paths, asphalt
pavement, stairs, decks and tunnels keep their existing materials. Source's
choice among scattered/chess/lattice mosaic layouts comes from its original
44 m cell hash; the layout choice itself is not surveyed address data.

## Complete layer and bounded preparation

The existing after-cut road mesh is scanned immediately before the current
GroundOverlay mark/chunk partition. No raw layer is retained, reconstructed or
copied in production. Ordinary terrain cuts and captured R1 render output share
this seam. Only `UV.x` of successfully prepared Pavement vertices changes: it
carries Source `lay`, not ordinary texture UV. Positions, normals, colors,
indices/triangle order, render roles, support and collision IR are unchanged.
The indexed packet retains its existing 44-byte vertex stream and the existing
material-aware chunk partition (no new sidecar).

The cold port follows `src/laying.ts`: centimetre keys and JS rounding,
reference-corner union, original edge insertion order, strict single-use outline
edges, actual tile-border exclusion within 0.05 m, length-weighted 4-theta and
2-theta sums, and degree rounding. It operates on the **complete actual native
after-cut pavement layer**, not each polygon/chunk independently. Source's
zero angle when no qualifying outline exists remains its actual algorithmic
result; unavailable data/budgets never substitute an axis.

Initial limits are 262,144 pavement corners, 10 million index operations and
at most 32 MiB logical topology scratch. Hash/Vec growth overlap is charged and
cancellable. No global limit rises. TileJob supplies actual external live input
owners and the existing lattice-capture phase plan, including actual encoded
facade capacity. Available scratch is the minimum remaining space under the
unchanged 384 MiB phase cap and the 32 MiB ceiling. The observed check includes
live World, current road mesh, remaining kerb, indexed IR, staged chunks and
external input buffers. The TIN owner must carry its own actual capture-recipe
plan when that distinct profile is admitted; this is the current lattice plan.

All fallible topology/angle work finishes before any UV publication. Failure
retags the **whole optional pavement family** FlatLit and records a typed
`World.pavement` receipt. It never removes geometry or holds ground/physics
readiness. Direct builders without a real preparation budget report
`unbudgeted`. Cancelled captured work still cancels the enclosing builder.

Actual Ujezd layer checks passed for tiles `2_1` and `2_2`, ordinary and R1.
Home ordinary: 57,672 corners, 10,817 points, 29,139 edges, 13 components,
4,141,348 logical scratch bytes / 376,165 index operations. Requested allocator
peak on the genuine retained packet was 2,616,916 bytes, within that bound.
Home R1: 61,797 corners, 12,907 points, 32,874 edges, 22 components,
4,166,208 scratch bytes / 404,028 operations. The real directed cache leaves
16,781,594 scratch bytes; planned peak is 402,653,184 (384 MiB), observed logical
peak 59,020,822 bytes. Neighbor R1 scratch is 2,376,088 bytes. No raw layer or
resource cap was enlarged to obtain these results. These are topology/staging
results, not final 96 MiB fine-packet admission. Root must separately probe Home
and neighbor with the SAME complete fine-cache directory and current full-80B
facade indexing before a combined freeze. Renderer images are separately bounded
shared resources, not payload hidden inside the per-tile 96 MiB cap.

One original Source function comparison processes a complete genuine native
57,672-corner packet: zero float-bit angle mismatches. This qualifies the
algorithm on that input, not Source/native whole-world geometry or pixels.
The probe's indexed-packet re-expansion is **test-only**, outside production
staging. Local reports are under `.codex-attachments/pavement/`.

## Actual images and retained draw

`street-mosaic.webp`: 1024² RGB / 384,938 bytes,
SHA256 `10961ff0009cd0632833d29fca02b53afa05367aa02cbc659d440c3392f71632`.
`street-mosaic-relief.webp`: 768² RGB / 188,226 bytes,
SHA256 `003bbc69e59fe159b0732faf09bca929d01f5e253b747d5c2b19ebe52daab1b5`.
The first holds three layouts; the second supplies RG normal components and B
warm tint. The decoder authenticates both before allocating image buffers and
preserves TextureLoader flipY=true / NoColorSpace channels.

`node scripts/rust-generate-pavement-stones.mjs` executes only actual Source
`stonesData`/`stonesTexture` and their constants from `src/webgpu/mosaic.ts`
using installed Three 187. No game, browser, GPU or network is involved. The
524,607-byte embedded SOPMOSA1 cache preserves source/producer/raw hashes,
RGBA channels, flipY=false, 2 m repeat and anisotropy 8. Cache SHA256:
`08b13a906ee304c741ed9ac5bc9f254a5387fc40fbfffa9c559b50d290c328ad`.
Existing Source/Three licenses apply; this creates no release/compliance claim.

Measured cold requested heap peak for all three images is 12,517,376 bytes;
573,164 encoded scan bytes bring it to 13,090,540, below the explicit 16 MiB
CPU preparation envelope. Warm decode and integrity refusals use the same test.
Unique new retained pixels are 10,747,904 bytes. New GPU texture payload is
14,330,528 bytes including mips. Logical texture/upload/mip overlap is
25,078,444 bytes, below 24 MiB. Driver/compiler allocations are not claimed
bounded by these payload envelopes.

The pavement kit reuses the actual asphalt GRIT texture and 48-byte weather/
clock/eye frame, plus shared noise, light, clouds and fog. It creates no second
weather clock or frame write. Source street-camera close imagery is separate
from detail: Photo stays non-street and uses the far bank. Raw Rgba8Unorm is
used for image allocation, format capability checks and every mip destination.
Source close samplers use anisotropy 4 and the far bank 8. Immutable CPU pixels
survive GPU loss; the new Renderer creates only its own GPU resources and checks
actual owner/shared-atmosphere/sample-count before draw. No per-frame asset IO,
material allocation, texture creation or geometry rebuild is introduced.

The shader preserves actual Source layout, tint, normals, grit, broad variation,
wet/puddle/rain and snow formulas. Pattern 16 is paved but not road: snow lie is
`0.15 + 0.85 * streetSnow`. No invented PBR or transparency is added. As with
asphalt, per-tile relief/sky-view and scene/lamp planar mirrors remain absent;
status keeps both flags false. This is partial native ground appearance, not
full Source pass or global visual parity.

## Host and ordinary observer

The new native child bounded-reads both real public scans, decodes once on a
blocking worker, retains an Arc, then prepares the GPU kit after asphalt and
before SourceScene. Main's existing shared-weather frame opts in pavement;
Photo overlays/life-size policy remains unchanged. Status/capture expose
`pavement_material`: kit/input errors, bytes, actual chunks and per-tile typed
preparation receipts. DrawStats reports real `world_pavement_draws` and
`world_pavement_fallback_draws`. Material statistics add Pavement at index 4.

```powershell
node scripts/rust-route-smoke.mjs --binary=ABS_NEW_FROZEN_EXE `
  --seed-profile=ABS_GENUINE_NOON_PROFILE --facade-cache=ABS_ROUTE_CACHE `
  --fast --fast-control-batch=6 --pavement-check --device-loss
```

The observer uses ordinary Eye look plus walking inputs from the genuine
starting pose to pavement polygon 9 around (7,-180), checks actual support/
blocked status and captures ordinary TPV/Eye/100 m top. Captured eye height uses
real walker support and walker offset, with no nonexistent `ground` default.
It walks back through the same actual controls, restores heading, then runs the
existing Physical route/save/settings/fresh load and GPU recovery. There is no
warp, injected paving or gameplay-position patch. Source/asset/observer hashes
remain in result and failure receipts. Root owns visible seam/readability,
normal/shading, actual walking and GPU qualification; no lane game/device or
performance run is claimed.

The package whitelist adds the two genuine public scans; the far bank belongs
to the new binary. No new CLI flag/path is required. Existing frozen packages
remain unchanged and receive no retroactive closure or qualification claim.

## Connected batch, 1 December

Frozen `2a3230ba` (source `3d8c471e`) passes the combined pavement/asphalt/Home
shade and ordinary Physical route at `rust-playable-route/1796162327802-45172`.
The walker reaches the real pavement through ordinary controls, views it at
TPV, 1.75 m eye height and normal overhead, then returns within 0.125 m and
restores heading. The route crosses 2_1/2_2, returns, exits, edits sound settings,
saves and resumes in a fresh process; GPU recreation retains the material. Zero
collisions are recorded. Five selected pavement/recreated/resumed views were
reviewed for readable laying, intact ground and coherent close shading.
The captured kit retains 10,747,976 CPU bytes and 14,330,528 GPU bytes, with
292 resident pavement chunks. Missing relief/sky-view/mirrors remain explicit;
clear-noon acceptance does not qualify every weather or ground surface.

The same binary passes the separate R1 neighbor scenario, including pavement
within both unchanged 96 MiB captured-tile limits. Combined CPU probes retain
94,762,358 bytes for Home and 98,546,351 for the neighbor. Strict Native feature
Clippy, shared App/Render Wasm and the affected package integrity/tampering test
pass. The ordinary route advances 228.47 simulation seconds in 11.22 command
seconds (about 20.4×); this is muted correctness, not rendering or audio timing.

The earlier combined attempt `1796162293886-6412` stopped at Photo availability
before pavement observation. Its failed receipt is preserved. Photo's production
focus/modal/readiness guard stays intact; its observer repair is being handled
without another Rust rebuild or full lifecycle replay for that helper alone.
