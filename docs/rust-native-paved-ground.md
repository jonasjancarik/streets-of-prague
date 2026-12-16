# Native mapped paved surfaces

This bundle completes a bounded set of actual Source ground materials, not all
terrain or bridge presentation. It adds no movement, support, collider, clock,
RNG or save behavior. Actual device pictures remain Root's acceptance gate.

| Actual producer | Source pattern / colour | Native consumer |
| --- | --- | --- |
| roads.road | asphalt / #626264 | Existing road faces, Source tint |
| roads.sett | setts / #8a847a | Existing faces + complete after-cut laying |
| roads.pavement_asphalt | asphalt / #92908c | Existing surveyed pavement faces |
| areas.parking | asphalt / #6a6968 | Existing R1 faces; new ordinary render layer |
| areas.cover_asphalt | asphalt / #6e7174 | New genuine area render layer |
| areas.square_asphalt | asphalt / #626264 | New genuine area render layer |
| areas.square_setts | setts / #9c958a | New genuine area layer + separate laying |
| Actual tunnel floor | sheltered asphalt / #46484c | Existing actual level floor; no rain/snow |

Source references: ground.ts layers/deckLayers/tunnelLayers, laying.ts,
streetSurface.ts, webgpu.ts pSetts/weathered/groundGraph and surface.ts.
Source ordinary ground has **no physical presentation lift**: its ordered ground
pass handles overlapping layers. The native forward adaptation keeps all
existing geometry/order/roles/support/IR unchanged and adds only genuine authored
area faces. New faces inherit Y from the same completed visible GroundBase
triangles, already cut by the actual terrain/TIN/stair producer. There is no
second height sampler, reconstructed terrain, raster box, guessed lift or drape
onto a collider. Actual later Source areas and roads subtract earlier surfaces;
bridge-shadow footprints do not erase earth. Same-layer overlaps are emitted
once. Original source face IDs are restored after the bounded index query.

New disjoint area surfaces use depth testing, no depth writes and a retained
(-2 slope, -8 constant) offset. This is an explicit native render adaptation,
not Source ordinary-pass identity. Existing base depth still protects buildings
and later authentic foot shade; areas do not write an offset depth that could
hide contact shade. Missing material kits use the same area-depth policy with
flat Source colours. No per-frame sorting, geometry preparation or allocation
is added. Existing road and tunnel depth behavior stays intact.

The native bridge producer currently emits the real slab/parapets, not Source
**deckLayers** mosaic/road/surveyed finish. It is not relabelled asphalt. Likewise
the generic green native base is not a qualified Source paved base. Full base
land-use layers, bridge finishes, road paint/rails, relief/sky-view and planar
scene/lamp mirrors remain open; the present material uses the existing real
shared sky/Lambert/fog inputs. Square-asphalt, cover-asphalt and tunnel wiring
have CPU admission checks; the representative route does not claim close visual
review of every such region.

## Ownership and bounds

The new area child borrows one actual completed ground component only during its
existing cold builder phase. Its worker-local AABB tree is capped at2MiB, query
stack32, candidates16384, source polygons4096 and corners8192 per polygon.
Indices refer to borrowed real triangles; no copied raw terrain layer or new
World/tile lifecycle is retained. The existing bounded source Mask gains only an
inside-selection wrapper; its default outside/physical clipping arithmetic is
unchanged. World owns a fixed-size preparation receipt; final chunks and their
actual capacities enter existing per-tile/global accounting.

Area output is at most4MiB and source/index/clip/reallocation scratch at most12MiB:
the16MiB phase reservation is admitted against actual TileJob external owners,
existing capture recipe and remaining384MiB. During clipping the8MiB Mask meter
also charges borrowed input slices. Sequential authored intersection and later
coverage subtraction never retain two Masks. Output growth, source vectors,
index and policy capacities are bounded; partial output never publishes.
Missing/unbudgeted/invalid/resource/cancel cases are explicit whole-family
refusals. Cancellation still cancels the real tile job. Old ground remains.

The initial10M optional-area estimate genuinely refused Home during the
conforming preparation. Local records actual-ground-conforming-final.log and
actual-ground-indexed.log preserve those failures. The approved20M optional-area
bound now admits the actual inputs. For captured ground it is additionally
capped by the **actual remaining** existing100M parent clip allowance; receipts
record parent and combined work. Ordinary rendering has its independent bounded
producer, not an invented globally enforced100M counter.

With explicit native spacing the worker first captures physical support,
retires its cut index, then builds the render ground that paving actually
clips against. R771 bounds each traversal at 100M for paving admission.
The render traversal and paving together must fit 100M. Both traversals,
witness metadata and paving together must also fit the native 200M budget.
The 20M area ceiling, full parent and combined receipts, downstream land
use charges and single-traversal and Shared limits remain in force.

Actual full representative inputs after the conforming/index refinement:

| Tile/profile | Area work | Parent + area (if shared) | Area owned mesh + heap |
| --- | ---: | ---: | ---: |
| Home2_1 ordinary | 12,150,412 | independent | 721,824B |
| Home2_1 R1 | 5,884,164 | 55,690,739 | 360,704B |
| Neighbor2_2 ordinary | 9,773,941 | independent | 180,768B |
| Neighbor2_2 R1 | 7,594,113 | 70,214,903 | 180,480B |
| Square1_1 ordinary | 7,875,502 | independent | 721,440B |

These are preparation counters, **not FPS or process RSS measurements**. Each
actual layer still uses atomic laying preparation within its existing32MiB /
10M limits and actual384MiB phase headroom; setts and square setts have separate
Source layer topology. Only UV.x changes on the original sett faces. No global
limit is increased. Final full fine-cache Home and neighbor retained admission
is checked independently: Home2_1 is94,878,730B and neighbor2_2 is98,576,411B,
both below96MiB. These use the same actual complete directed-cache fine packet
(24/43 groups), not a no-fine stand-in. Sealed IR remains3,827,920B /4,184,272B
and the existing source/support comparison passes. The later reporting-only
measurement correction includes40B of semantic headers; it changes no owned
allocation, geometry or final packet total. Older pre-refinement figures are not
final evidence.

## Actual assets and runtime

public/street-setts.webp is the original1024x1024 packed RGB Source scan,
413190B, SHA256 ae76dbf40a13184ee7bde2c56c9d5c1422edc63daeb9f615f9ef7c5f2fac532d.
The decoder authenticates length/hash before decode, rejects animation/profile
changes, flips rows as TextureLoader does and preserves NoColorSpace channels.
Requested decode peak7,340,032B plus413,190B encoded fits12MiB; unique retained
pixels4,194,304B, GPU mips5,592,404B. Raw Rgba8Unorm is used consistently for
capability validation, image storage and mip rendering. No new GRIT allocation,
weather uniform, context, timer or actor is created. Samplers/pipelines/bindings
prepare cold; actual street/life-size policy controls close scans (Photo stays
non-street). Source tunnel shelter suppresses rain/snow rather than faking local
weather. Canonical pixels survive GPU recreation through the existing App Arc
pattern. The package runtime whitelist includes this real scan; no new launcher
flag or existing ZIP mutation.

Native status/capture expose paved_material (actual kit, input, bytes, chunks and
per-ticket preparation receipts). Draw counters world_setts_draws/fallback join
existing asphalt counters. Ready assets alone never qualify a missing area
receipt or draw.

## One ordinary qualification route

Root runs the owned child under the existing device lock:

~~~powershell
node scripts/rust-route-smoke.mjs --fast --fast-control-batch=6 --paved-ground-check --device-loss --seed-profile=<genuine-noon-profile> --facade-cache=<actual-directed-cache> --binary=<next-qualified-candidate>
~~~

The observer reads the actual source polygons and real walk-edge coordinates,
then uses the installed read-only WalkingWay provider and ordinary Eye controls:
parking3 by the initial street, asphalt pavement0 around(85.87,-99.96), road
setts0 around(-62,-76), square_setts0 around(-175.30,-269.22), then returns to the
original spawn and heading. Source footprint/look and walk-edge hashes are
recorded. No actor, camera, clock or geometry assignment is used. Actual ready,
finite/unblocked support, camera, complete layer and draw checks remain required.
Four meaningful Eye images plus square TPV/normal100m top precede the established
Physical drive/GPU/settings/save/fresh lifecycle. Actual OS input, full-map
appearance, performance and pixel identity are not claimed.

## Checked handoff

Focused actual three-tile preparation, inside/outside source-mask cases, atomic
unbudgeted/full/cancel refusal, both complete fine-cache R1 packets, canonical
image allocation/admission and Naga shader checks pass. Feature-enabled strict
Native/Render/World all-target Clippy and shared App/Render Wasm checks pass.
Two existing package closure/tamper fixture checks pass with the new scan.
Node syntax, actual four-target source audit and the existing walk helper
self-test pass. Walk evidence is bounded to128 files /16MiB total.

These are CPU/build checks only. The new bundle has not run on a game/device
or received visual, performance or extracted-package qualification. Root must
review the ordinary route pictures and GPU/fresh lifecycle on a future frozen
compatible candidate; existing asphalt/pavement/Foot receipts remain separate.

## Connected representative batch, 2 December

Shared `77ac0e18` (source `256165ab`) passes ordinary route
`docs/evidence/rust-playable-route/1796169300578-42872` with paved-ground,
Photo, fast control batch 6 and device-loss checks together. Actual parking,
asphalt pavement, road setts and square setts walking precedes the streamed
Physical drive, GPU recreation, settings and Source save/fresh resume; collisions
stay zero. Nine selected surface Eye/TPV/top, Photo and recreated views were
reviewed: intact source outlines, visible close patterns and no missing draws.

568.25 simulated seconds take 43.02 seconds of step commands (about 13.2×), excluding
startup/captures; muted low-rate rendering is not an FPS/audio result. This is
representative clear-noon acceptance. Full base land-use, bridge finishes,
unreviewed asphalt regions, relief/reflections and wider weather remain open.
The separate early R1 GPU crash on this candidate remains failed and does not
qualify western physics traversal.
