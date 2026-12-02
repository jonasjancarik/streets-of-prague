# Native static tram track pictures

This slice draws mapped Source `rails[kind="tram"]`, genuine `roads.trambed`
polygons when present, and the Source finishes of declared decks carrying tram
tracks. It does not change tram movement, support, collision IR, boarding or
other railway classes. General bridge finishes remain separate work.

The production inputs are the actual map-specific tile metadata, surveyed
ground/kerbs and declared level masks/heights. Missing `rails` is unavailable;
an explicit empty array is a complete empty family. Explicit `deckRails` wins;
the absent-field compatibility path uses Source's sampled bridge-mask selection
over actual level lines. Unsupported deck paint is refused rather than silently
omitted. No new runtime flag, asset download or external texture is required.

## Source and geometry

The local CPU audit executes the actual Source ground/deck constructors. Ujezd
tile `2_2` has six tram lines, two genuine deck spans and one tram-bearing level.
It has no trambed polygons; the other ballast areas are not relabelled. The whole
small map similarly has no `roads.trambed` polygons. Both authored deck spans are
retained, including the Source level's other finish polygons.

The rail ribbons preserve Source offsets `[-.648,-.792]` and `[.648,.792]`,
1.435 m gauge, direction, section coordinates and triangle order. Existing
Source subdivision/cut/kerb/declared-ground kernels prepare the picture. The
16-byte stream is position plus track/along coordinate. Masks are the actual
already retained declared-level masks, uploaded as raw R8 without colour-space
conversion. Ground and deck arrays are not collision meshes.

Source's deck picture is sampled at `H + .12 m`; its support sampler remains at
`H`. This existing Source render clearance is preserved, rather than lowering
the tracks or changing the support/collision surface. The actual two-span audit
checks the final f32 vertices against the genuine level sampler.

### Ordinary visible ground adaptation

Ordinary native road pictures have an existing presentation lift while the
captured R1 road pictures do not. Drawing the unadapted Source rails under those
ordinary road triangles would hide them. Street track pictures therefore reuse
the existing bounded conforming render-only adapter against the **same actual
final resident ground chunks**, preserving rail XY and track coordinates. It
does not guess a lift or change terrain/support/collision geometry.

The worker pins only the actually intersected available tile cohort (at most
nine). A conservative source extent excludes unrelated faces from its temporary
index; every genuine ground face is still scanned and charged. Compatible
duplicates preserve source order. Crossing real render planes are split at the
actual equal-height line and use the visible upper plane on each side. This
crossing policy is tram-only; existing contact-shade behavior is unchanged.
Final-f32 exact index compaction changes no position/coordinate bits or triangle
order. Existing exact-collapse and narrow cosmetic quantization diagnostics are
retained. A missing/ambiguous larger coverage region refuses the whole output.

## Retention and admission

`PreparedTile.static_tram` owns the cold bank beside its actual `Arc<World>`.
The bank contains only a weak World proof, tile and actual source digest. Final
raw bytes enter the existing tile CPU accounting. The bounded raw family is
2 MiB, preparation at most 32 MiB/10M work, further limited by actual remaining
384 MiB capture-phase space and, for R1, actual remaining 96 MiB final packet.
Ordinary packets use their existing 768 MiB cache admission.

The street worker retains actual World/ChunkArc owners only under the existing
shared cache temporary-CPU permit, including conservative stale MapIndex pins.
Its source/index/output/scratch limit stays 8 MiB, 10M work, 8,192 source faces,
32 local candidates, finite subdivision depth eight and 131,072 output vertices.
The compact retained output is a separately named SourceAux allocation, at most
1 MiB per tile across rail/trambed kinds, charged exactly to the existing
768 MiB cache. Like contact shade, it is separate from the unchanged 96 MiB
source packet; it does not pretend the raw-packet proof covers auxiliary output. The two coordinators' bounded
metadata allowance is separately charged once to that cache; it is not a new
uncharged family budget. There is one projection worker at a time.

Published signatures are weak and bind the actual home World, digest, bank,
needed tickets and exact ChunkArc owners. Retirement/replacement invalidates
them. The existing pre-replacement hook releases the old exact charge before
base accounting changes. GPU receipts additionally bind the real Renderer owner;
device reset preserves CPU outputs and clears old GPU receipts without releasing
against the new owner's counters. Deck parts and masks use retained Page
admission/commit/retirement. Street uploads wait for that exact committed Page.

The renderer reuses genuine GRIT, asphalt, mosaic/relief, actual weather and
accepted cosmetic time. It adds seven small pipelines, a 16-byte cut uniform,
one white-mask texel and its 16-byte bounds uniform, plus actual geometry and
per-deck mask payloads. Normal depth testing remains enabled. All actual texture
and buffer bytes are reported separately without double charging mask textures
as buffers. Actual Metro cut input is the same tracked trip frame used by the
other mapped presentation families. There is no new gameplay clock or RNG.

## Qualification and ordinary observer

CPU-only evidence lives under `.codex-attachments/rails/`. Earlier all-ground
index and initial small-bank refusals remain there. The canonical source audit
uses metadata SHA-256
`cb71ddd0922872b2de9b33c6f55fca3259cfc76a1657fca29c98e197b6821517`
for `2_2.json`; it records Source constructor/input hashes separately. No game or
GPU run was performed in this lane.

The optional shared route observer uses a genuine validated noon foot seed:

```powershell
node scripts/rust-route-smoke.mjs --binary=PATH --fast --fast-control-batch=6 --seed-profile=NOON_PROFILE --facade-cache=.codex-attachments/cache/facade-directed-route --static-tram-check --device-loss
```

It walks to actual street footway `2100509972>13095901199>0` near
`[-17.01,-36.41]`, then to genuine level-one bridge footway
`2570781804>2570781805>0` near `[93.999,-18.976]`. Each provides Eye, TPV and normal
100 m top pictures, followed by ordinary return and the shared save/GPU/fresh
lifecycle. Heading is restored using the actual Eye controls. Readiness requires
the real street projection upload, not merely a prepared material kit. Draw
counts prove packet submission, not per-pixel or per-ID raster visibility.

Parent-owned visual acceptance must check rail readability, street/deck seams,
mask orientation and bridge clearance at Eye and ordinary top zoom. Per-tile
relief/skyview, scene-lamp mirror lighting, other rail classes and missing general
bridge/deck content remain explicit appearance limits. This is not a complete
railway, visual-parity, audio or performance qualification.

## Checked CPU checkpoint

Actual complete source packets, including the existing directed fine cache for
Home/neighbor and existing standing/land/fence requests:

| Tile | Ordinary CPU | R1 CPU | Raw rail/deck bank |
| --- | ---: | ---: | ---: |
| Home `2_1` | 123,155,784 B | 96,387,862 B | 280 B (complete empty) |
| Neighbor `2_2` | 126,904,297 B | 100,426,763 B | 375,308 B |
| Dense `1_1` | 15,067,237 B | 21,714,493 B | 27,336 B |

The genuine resident projection cohort for `2_2` is `1_2`, `2_2`, `3_2`.
Ordinary output is 675,024 B including its Arc header, 18,162 unique vertices,
96,054 indices and 4,971,061 work. The actual mixed R1/ordinary cohort produces
529,880 B, 14,135 unique vertices, 75,876 indices and 3,668,799 work. Both fit the
separate 1 MiB SourceAux and unchanged 8 MiB preparation limits. The mixed test
uses genuine ordinary `3_2`, matching the host capture scope; forcing every
neighbor through R1 exposed an unrelated existing aggregate-render-vertex
refusal, which is preserved rather than mislabelled as successful capture.

The full neighboring `3_2` deck bank is 2,074,520 B, with 5,450,929 work and
5,034,312 B cold scratch. This measured whole input determines the 2 MiB raw-bank
bound; earlier 512 KiB refusals are retained in local evidence. No deck faces or
Source rows were removed to meet it.

Passed: six actual raw normal/R1 packets, Source gauge/direction/cancellation,
real normal/mixed-cohort projection and retirement/reset/stale completion,
both complete shader-module Naga validations, World/Render all-target strict
Clippy, Native bin/new carrier strict Clippy, and Node source audit/syntax.
Shared union Wasm/build and all device/visual qualification remain parent-owned.

## Connected native route, 2 December

Frozen `8bff9076` (Rust `d5cce80b`) passes ordinary receipt
`1796192565829-26644`: genuine street and level1 bridge walking, return, streamed
Physical driving, GPU recovery, settings and Source save/menu/fresh reload.
Root reviewed all six new Eye/TPV/normal-overhead pictures. Metallic rails and
grooves are visible on both street and declared deck; the bridge joins remain
present. The compact English HUD is readable and leaves more street space.
Commands cover358.90 simulated seconds in38.10 command seconds (about9.42×),
with fixed physics steps. This is not a native frame-time or audible-output result.

The shared five-crate all-target strict, release, affected weather/HUD and Wasm
checks pass once for this candidate; unchanged lane geometry/resource/Naga cases
are reused. Below-deck DoubleSide/topOnly fidelity, general non-tram finishes,
paint, moving-tram behavior, railway/station finishes and full Stage4/8 remain
open. The subsequent general-deck slice owns that known sidedness correction.

## General road/pedestrian extension

The later complete general-deck and held-paint extension is described in
[rust-native-general-decks.md](rust-native-general-decks.md). The tram-only CPU
and visual checkpoints above remain historical evidence. The extension adds
actual declared non-tram decks and Source worn/held paint, replaces the prior
back-face-only deck pipelines with faithful DoubleSide/topOnly choices, and
extends the shared frame from 16 to 32 bytes. Railway/station finishes and water
remain unavailable. Captured Centrum's nonfinite source IR remains explicit.
