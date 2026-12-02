# Native land-use preparation preflight

This is a CPU preparation/provenance result and a proposed finite contract. No
land renderer, runtime producer, new package, GPU pictures or performance result
is claimed. It uses integration6230f2370efbe77ac90b083e14057c5eb4e3238b.
Temporary probe hooks were removed; all working logs/source snapshots remain in
`.codex-attachments/land-use/`, not in public game data or committed evidence.

## Actual missing content

Source `ground.ts`1298–1340 has a pavement-coloured asphalt base followed by ordered
LAND_USE, DTM, cover, garden/lawn/park/meadow, surveyed greenery, earth and woodland
layers. Native lattice/TIN/captured terrain currently uses one145/158/122 backing.
The existing paved producer admits only cover_asphalt, square_setts,
square_asphalt and parking. Relabelling that green backing cannot recover the
actual mapped boundaries or Source seasonal palettes.

The finite proposed bundle is the genuine base plus:

- field, yard, ballast, bare;
- dtm_yard, dtm_green, dtm_garden, dtm_wood, dtm_pitch, verge;
- cover_grass, cover_dirt, cover_gravel, cover_concrete, cover_paving;
- garden, lawn, park, meadow, ipr_lawn, ipr_grove, ipr_meadow, ipr_shrubs, ipr_bed;
- worn_edge, worn, orchard, wood, wood_clearing and the common pitch pattern.

Existing cover-asphalt/paved families retain their actual producer and order.
Plot/patio synthesis and plot washes, wood-edge shade, sport-specific surface
finishes, blades and hedges remain explicitly incomplete. Empty or absent kinds
in these three inputs are not independent visual qualification.

Home has33 dtm_green polygons/7043m²,8 dtm_yard/6366m²,10 lawn/4891m²,
1 park/4514m² and12 wood/1985m². Dense1_1 has32749m² park,29791m² dtm_green
and16218m² ipr_grove. These areas overlap; they must not be added as unique land
coverage. Probe polygon counters are visits across real ground chunks, not
counts of distinct authored polygons.

## Bounds and complete ordered-layer measurements

The probe reconstructs actual published GroundBase triangles, uses the existing
polygon/height-intersection kernels and actual64m chunk owners (each existing
chunk is bounded by8192 triangles). No terrain, support, physical IR or Source
polygon is changed. Original bore/above-only visibility is carried through the
Source layer grouping; dense1_1 genuinely contains nondefault visibility.
A no-bore assumption was refused, then corrected rather than dropping the flag.

Source itself draws layers in fixed order with no depth writes. That approach
completes these inputs without subtracting every later polygon from every lower
layer. Blended worn layers retain their backing. A new native consumer must
preserve the exact Source order/blends and existing depth/occlusion policy.

| Actual input | New triangles | New clip/index work | New laying work | Complete recorded shared work | Exact compact CPU bank | Compact chunks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Home2_1, requested standing +full directed fine cache | 59945 | 17925022 | 275390 | 74303515 | 1338044B | 81 |
| Neighbor2_2, same requested fine profile | 59769 | 18995723 | 209325 | 89876690 | 1363756B | 85 |
| Dense1_1, ordinary/no fine | 84694 | 27002662 | 74798 | 35365346 | 1893464B | 134 |

Recorded shared work includes the actual terrain clip meter where present,
existing paved clipping, pavement/road/square laying, new land clipping and new
Source laying. It is not a claim that unrelated producer counters already form
one global runtime meter. The implementation must reserve the real remaining
shared allowance and record independent work separately where no parent exists.
No100M kernel/work ceiling was increased.

The compact opportunity is exact, not lossy: final ground normals are up and
colour/blend are constants of each Source layer. Position plus actual laying
angle is16B per vertex; a per-layer descriptor retains colour/pattern/alpha,
and the original indices and visibility remain. The probe checks every emitted
position/angle bit and index against the full representation. It uses exact
length reservations, releasing unused general-vertex capacity; it does not omit
faces or quantize positions/angles. Source concrete/slab laying runs on the whole
actual after-cut layer before chunking.

| Input | Existing packet | General44B added bank | Projected compact packet | Headroom below100663296B |
| --- | ---: | ---: | ---: | ---: |
| Home2_1 | 94901954B | 3173228B | 96239998B | 4423298B |
| Neighbor2_2 | 98589299B | 3211948B | 99953055B | 710241B |
| Dense1_1 ordinary | 6869511B | 4736008B | 8762975B | 91900321B |

Projected totals add the actual measured compact bank/descriptors to the existing
packet. The final implementation's own receipt/owner headers must still be
charged and both full-fine cases rerun; these are not already-built new runtime
packets. No96MiB exclusion or separate uncharged family allowance is proposed.

## Preparation phases

| Input | Existing final-phase live buffers | Measured new peak including laying +compact overlap | Source laying scratch peak |
| --- | ---: | ---: | ---: |
| Home2_1 | 97327828B | 12849437B | 2367408B |
| Neighbor2_2 | 100570068B | 17364851B | 2089576B |
| Dense1_1 | 7098398B | 22042054B | 596248B |

The new phase belongs AFTER final ground/facade partition, where actual released
worker scratch can be proved. It must not be added concurrently to the old336MiB
capture recipe. Even conservatively retaining the full separately enforced48MiB
input category again, in addition to the measured final buffers, standing data
and new peak, these phases remain below169MiB. Exact production accounting must
include the real MapIndex/TileSources/catalogue pins rather than assuming them
free. Existing Home/neighbor capture peaks are385871590/385852294B and remain
within the unchanged402653184B worker cap. No global limit was raised.

The bounded diagnostic held at most32MiB raw output and reused existing mask,
query, subdivision and laying ceilings. These are probe ceilings, not a chosen
new production cap. Runtime admission must use existing packet/worker remaining
bytes with fallible reservation and whole-family refusal.

## Refusals retained

The first whole-base overlay attempt exceeded the existing16384-candidate query
bound. Repeated later-layer subtraction completed added Home/neighbor layers at
77.57M/80.15M work, but the complete base-residual attempt refused the existing
work limits; dense also refused. General44B storage on the faithful ordered path
would put neighbor at101801247B, over96MiB. None of these attempts was relabelled
as ready, truncated or fixed by raising caps. The final ordered/compact probe
preserves the full measured layers and the real dense visibility policy.

## Proposed runnable contract and ordinary demo

World-owned immutable `land_use::Prepared` would contain per-Source-layer compact
chunks, exact typed layer/pattern/blend and visibility records, actual tile/source
digest and measured stats. It has no World back-reference. Preparation borrows
actual finished ground chunks and metadata in the final TileJob phase, under
actual remaining96MiB/384MiB/work allowances. Refusal keeps the current picture
and reports the whole optional family unavailable; it does not gate support or
fabricate a material label. No shared producer edit has started.

A retained renderer bank should reuse actual GRIT/noise/weather/atmosphere,
Source seasonal ground palettes from the same validated Progress snapshot and
the established Renderer owner/ticket charge-release protocol. No new texture or
asset-download/packaging flag is needed. Draw ranges are cached in Source layer
order, without per-frame allocation or sorting. Actual original bore visibility
and the SAME Metro-frame cut must apply, including Photo's existing independent
view policies. Render only: ground/support/IR/colliders remain unchanged.

The ordinary demo can reuse the standing route to walking edge
3735951446>13095006298>0 at(-5.890667,-148.140917). Its real dtm_green boundary is
3.64m away at(-5.09,-144.59), immediately beneath the mapped tree being viewed.
Actual TPV/Eye/top should show the mapped lawn edge, courtyard/wood distinctions
and seasonal surface under the trees, then reuse the existing streamed Physical
route/GPU/return/save/fresh lifecycle. Root owns game/device/image qualification;
this CPU preflight does not close visual or performance release gates.
