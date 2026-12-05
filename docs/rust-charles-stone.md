# Charles Bridge sandstone and walk finish

This slice ports `src/bridgeStone.ts` and the corresponding `surface.ts`
street-view material switch. It uses the actual `charles-sandstone.webp`
(98,886 bytes, SHA-256
`85ecfaa99d2fe1afe2adcb1dfb02e46d5eb94d4cc5533ca94244f1eec659d737`).
It adds no bridge, ground, collider, support or simulation owner.

The genuine bridge emitter matches its twelve-vertex plain parapet sections
against the existing projected Charles parapet guides. The test uses the same
independently rounded Float32 cap endpoints, parallel threshold, clipped guides
and 2.5m distance as Source. Matching wall/cap UVs use the Source 5.8m station,
0.070–0.761 wall strip and 0.803/0.978 cap strip. The whole original slab layer
receives `CharlesStone`; its untouched top and unmatched vertices keep UV zero,
and the separate steel rails keep their original material. All positions,
normals, original colors and pre-Float32 collision callbacks remain unchanged.

Street view uses the real sRGB photo with Source white Lambert/concrete,
GRIT, weather, snow, lamps, fog and cut. The texture repeats S, clamps T,
uses trilinear filtering/anisotropy 4 and reproduces Source's image flip.
Overhead retains the original concrete. The river pass binds its own camera,
sample count and frustum to the same stone kit and slab pages. Its reflected
view never overwrites a scene camera cache. The existing opaque sun-depth
consumer uses the same geometry; sandstone does not need another caster.
Until the authenticated kit is prepared, both views retain the existing
concrete/asphalt fallback. Local-only or non-Charles bridge recipes keep it.

The footbridge walk reuses the already paid `static_tram::DeckAsphalt` part:
only actual generic deck order −599 triangles whose centroid is within 12m
of accepted parapets on that same declared level are put first in its existing
index vector. The vertex stream stays 16 bytes, at the existing H+0.12m finish.
The selected prefix uses the existing Source setts/GRIT bank, #807b70 and
`atan2(-.259,.966)`, with the existing no-depth-write/depth-offset policy.
Other indices, road decks, rails and paint retain their original paths.
There is no duplicated overlay or lifted physical floor.

## Ownership and invoices

World vertices remain 44 bytes. `CharlesStone.index()` is 20 and the complete
material table has 21 entries. A part stores one `usize` prefix count; its GPU
part stores one `u32`, inside the existing checked per-part allowance. Their
actual production sizes are charged by the existing retained-page formulas.
Cold selection reserves its real index permutation and classification flags
before allocation, inside the unchanged static-deck 32MiB preparation/2MiB
retained/10M-work guards. Bridge guide/side/rail scratch is checked against
the same held tile-worker loan and all live Source/render owners immediately
before bridge production. The worker and geometry caps do not grow.

The immutable encoded photo uses a same-cache `TemporaryCpu` loan, at most
320KiB during bounded read; it shrinks to actual retained bytes after decode
authentication. Epoch/serial/cache checks reject stale completions. A separately
prepaid 256KiB fixed CPU allowance covers the Native coordinator, old/new GPU
handle metadata and samplers/pipelines. Upload holds a 16MiB CPU loan, including
bounded WebP decode, RGBA/mip and shader overlap. Preparation error scopes pop
in reverse order even when a fallible upload fails.

The photo's full mip chain is 2,796,204 GPU bytes, plus a 16-byte cut uniform.
Old + new + base Queue upload and cut writes are 7,689,612 bytes, below its
8MiB reservation. The reservation is subtracted from the existing 512MiB
presentation budget. Existing GRIT, setts, camera and atmosphere resources are
shared and remain charged to their existing owners. Together with the accepted
arches and statue banks, both old/new retained banks plus the largest sequential
Queue upload are 64,622,736 bytes, below the three 72MiB reservations. The
renderer retains CPU source across GPU recovery and recreates only its GPU kit.
Normal page replacement/eviction retires geometry with its existing full ticket
and map owner; the immutable photo never pins a World.

## Focused checks and ordinary view

The lane uses private coherent Source metadata and stable third-party deps;
it does not link a game or run GPU checks. Root runs these focused cases in its
next combined graph:

- World `--test charles_stone
  actual_charles_stone_same_source_faces_deck_indices_and_lifetimes --ignored`
  with `SOP_TEST_PRAHA_DATA` and `SOP_TEST_ASSETS` pointing at the real data.
  This builds the existing 52_64/53_64/54_64 sources, checks the authenticated
  asset, all emitter face positions against the same slab upload, UV station,
  genuine deck prefix/order/level, retained/preparation guards and layouts.
- Render `--test charles_stone
  charles_stone_and_existing_setts_shaders_and_joint_upload_are_bounded`:
  actual Naga parsing/validation for both generated shaders and the joint
  old/new/Queue invoice.
- `node scripts/rust-street-lamp-smoke.mjs --charles --stone --binary=FILE`
  reuses the existing ordinary Na Kampě walk and genuine Foot save runner.
  It captures day eye, night eye/third, overhead fallback, GPU recovery and
  fresh restore. Draw counters distinguish sandstone, overhead fallback,
  selected setts and independently culled river stone. Root reviews the
  pictures at normal overhead zoom and pedestrian eye height.

GPU/visual acceptance and performance remain unclaimed until Root's serialized
run. This slice does not replace the other authentic bridge families: arches,
all procedural statues/cutwaters, Nepomuk and the general slab/deck roles remain
their existing owners. Remaining city/world/vehicle/stage work stays required.

Final private metadata passes include Core, World, App, Render, shared Physics,
Native feature/default, Main test declarations and both focused test
declarations after merging Root `ba116a76`. The syntax check, existing runner
self-test and actual sandstone/source-file audit pass. These are compile and
read-only asset checks; actual Naga execution and actual World case execution
remain for Root. Ignored working receipts/argument files are under
`.codex-attachments/charles-stone/`; private metadata totals about 118.3MB,
below the 150MB scratch bound.
