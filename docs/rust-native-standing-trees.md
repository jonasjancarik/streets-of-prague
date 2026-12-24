# Native standing trees

## Crowns to stand under (24 December 2026)

The street trees within 58 m (150 m ahead) carry small sprays of leaves at true size: lime
6 to 10 cm, plane 12 to 20, false acacia leaflets 3 to 5. `street_leaves` in
`assets/trees/crowns.py` grows three or four curved twigs from every branch end and three or
four sprays along each. Boughs, trunk and collisions are as they were.

- `daylight` counts the leaves between a point and the sky, and `part.w` carries the result:
  bright outside, dark inside. `LIGHT` is the mean, the same for all detail levels.
- Light shines through a leaf only where the sun reaches it (`glow` in
  `standing_trees.wgsl`), so crowns in a building's shadow glow far less than before.
- The .5 part of the wood bank begins with larger sprays that only cast the shadow
  (`shadow` in `wood.rs`). The shadow pass draws as many triangles as before.
- Triangles near you, small and large crown: 3986 and 5096 (were 2492 and 3193), medium 3352
  and 4309, low 1519 and 1831. Far and overhead crowns keep their meshes.
- Every card of a far or overhead crown is a three-metre branch (`bunches` in `leaves.py`): many
  narrow shoots with bunches of leaves a foot wide. Broad lobes in that picture, or the near
  sprays on such a large card, look like huge maple leaves from above.
- `preview.py --shade` puts the street in a building's shadow.
- A tree's green follows the aerial photograph, but its red stays under three quarters of its
  green (`leaf_tint` in `crowns.wgsl`): dry crowns and roofs read from the photograph made one
  tree in twenty lemon yellow. Purple trees, one in three hundred, are wine red.

## Crowns, leaves and bark (22 December 2026)

The native game no longer draws the TypeScript game's ball of tufts. A small crown has 14
boughs and a large one 26, each with twelve to fifteen leaf cards, and every tree reaches,
lifts, sizes or drops its boughs by its own place, so that one shared mesh gives crowns that
differ (`own_bough` in `rust/crates/sop-render/src/standing_trees/crowns.wgsl`). The mean
reach is that of the old crowns. A few of the smallest young trees (under 1.75 m) stand between three stakes.
`own_bough` and `vs_tree` hold far boughs back, because walls and lamps stand just outside
the surveyed radius; `preview.py --reach` measures it. Shadows use fewer leaves: the `shadow`
part of a distant crown, and the coarsest wood bank for a near tree.

- `assets/trees/leaves.py` draws the leaf atlas and packs the bark scans.
- `assets/trees/bark.py` makes the bark sheet from the packed scans. It tiles, so a trunk has
  no mirror line and no seam, and its furrows are dark, so the relief also reads in the shade.
  The sheet goes round a trunk a whole number of times and stays about 60 cm wide
  (`bark_place`); two places of it take turns up the trunk (`bark_seen`). `bark_colour` holds
  what the species differ in, the algae on the north side of the foot and the earth on it.
- On a slope the foot of a broadleaf trunk follows the ground, so it neither hangs over the
  lower side nor sinks into the upper one. `Prepared::slope` measures the ground half a metre
  either way once, when the tile is prepared; a drop of over a metre counts as a wall.
- `assets/trees/crowns.py` builds `rust/assets/standing-trees-v3` and
  `standing-tree-wood-v3`. Trunks, branches and the far shrubs are copied from v2, because
  cars hit the wood; a test compares it. New sizes and hashes go into
  `rust/crates/sop-world/src/models/standing_trees.rs` and `wood.rs`.
- `assets/trees/evergreens.py` makes the conifers and the bushes near by: spruce and pine, each
  with a near and a far model that share their branches, and an arching, a dense and a creeping
  bush. A far shrub, and any shrub from above, is still the one from v2. Near follows the
  rule of the broadleaf trees. The shader stretches a conifer between its foot and its top,
  takes a few branches off each and keeps needles near their true size (`own_green`, `own_bark`).
- `assets/trees/preview.py` pictures a street with the real shader, without the game; `--green`
  pictures conifers and bushes.
- Species (lime, maple, plane, horse chestnut, false acacia, small-leaved) are inferred, one kind to a
  neighbourhood of about 110 m with one tree in ten replaced (`standing_trees/species.rs`).
  The map tells only birches, conifers and flowering trees apart. A mapped conifer in paving
  is a ginkgo: about 400 in the city, at least three times as tall as wide, with a crown that
  narrows upwards (`spire` in `crowns.wgsl`) and turns yellow in autumn. Any other conifer over
  1.9 m in radius may be a pine, mostly in groups; the rest are spruces. The map has no yews.
- From above, map tiles outside the picture are skipped, then single trees.

## Dense contact-reader repair, 3 December

The later R27 funicular route exposes a standing-contact work refusal. Native
now sorts its existing fixed stack body bounds by centre X, performs conservative
interval queries, and rejects distant authored wood before the exact Source-fit
triangle test. It retains all tree rows, canonical collider triangles and Source
selection order; Rapier/effects/clock ownership is unchanged. Template bounds
include all wood/junction vertices and absolute outline widening. Float padding
keeps interval queries conservative. The exact triangle scan retains authored
order within its wood index span, excluding unrelated foliage. No per-step heap
allocation or raised query cap is introduced.

The actual five Worlds from the failed route contain2726 trees. Eight captured
body roots with conservative Source-class dimensions and1.3m sweeps pass the same
production reader in49276/65536 work. Real upper-wood6m/s contact, the historical
row26 empty-crown rejection and canonical cold cook counts also pass. Two fixed
templates add64B (4376B total), charged through existing size-based accounting;
Scene/cache/shape/actor caps stay unchanged. These are CPU geometry/bounds checks.
The combined ordinary funicular route and native performance remain separate gates.


This slice connects the existing Source land/placement kernels to immutable native
Worlds, authentic standing geometry, retained view selection and a practical
ordinary walking observer. It is not grass, hedges, falling trees, the complete
Source collision registry, tree rigid bodies or complete shadow/mirror parity.

## Data and preparation

The actual decoded tile JSON supplies ordered roads, areas, mapped trees,
explicit shrubs and optional canopy runs. Tile size/origin come from the already
validated box. Source patches for paving/beds/pools are applied before land paint;
nonempty family plots refuse the whole optional family because their patio
producer is not installed. Source grounded-building/known IPR-solid outlines are
used. External landmark-solid additions are not a claim of this NativeKnown
world profile. Source local seed42 is reused, never gameplay RNG or per-frame
placement. Mapped counts and resulting procedural instance counts are distinct.

Preparation calls actual World terrain and every declared bridge's unmasked
sampler, preserving Source minimum-positive-clearance rules. Missing/nonfinite
terrain or declared bridge data refuses preparation. An evaluated nonfinite bridge
sample outside its actual prepared deck mask is certified absent at that point;
an inside-mask nonfinite sample still refuses. Only actual absence of a
positive deck permits NoDeck. No flat ground or infinite-room guess is made.
The existing land/instance fixtures remain the kernel evidence; no new numerical
reference corpus is generated.

Standing preparation is explicitly requested by the Native source-atmosphere
profile. Default/off-profile builders remain unrequested and install neither
pictures nor occupancy. The typed request is carried through streamed startup,
neighbor jobs, restore/hospital reuse and sealed R1 replacement. R1 workers copy
the actual old World request and refuse to replace an admitted standing family
with a failed candidate. Requests are not readiness proofs.

For the requested profile, the actual model/image/GPU bank is required before
GPUReady/new-scene publication. Preparation errors propagate through the existing
scene failure/hold path; they are not logged and then ignored while invisible
trunks block play. GPU recreation retains game/World state and cannot publish a
new blank tree bank. A runtime packet failure holds simulation before fixed-clock
admission until an actual successful picture refresh; it cannot leave invisible
blocking trunks while actors continue moving. The optional CPU data refusal
publishes neither arrays nor occupancy.

One cold phase runs after actual ground/IR/fine preparation and before World Arc
publication. Its16MiB ceiling is additionally limited by the actual remaining
384MiB worker allowance. Complete decoded Source ownership is conservatively
reserved before parsing. It caps final instances at16,384, final owned tree data
at2MiB, and total land/placement work at100M. Source image/placement failures are
explicit whole-family errors, not a partially planted tile. Cancellation is
checked around this finite cold phase; it is not claimed to preempt Canvas work.

Actual requested-allocation probes:

| Actual tile | Mapped trees | Final instances (ordinary / big / shrub / conifer) | Owned tree data | Requested preparation peak |
| --- | ---: | --- | ---: | ---: |
| Home2_1 | 72 | 168 (70 /14 /18 /66) | 23,200B | 757,901B |
| Dense1_1 | 707 | 1,232 (670 /163 /372 /27) | 171,040B | 902,556B |
| Bridge neighbor2_2 | 25 | 94 (68 /7 /12 /7) | 12,864B | 875,632B |

These are CPU allocation requests, not process RSS or performance measurements.
Final World heap accounting charges actual instance/index capacities; inline
headers are charged once with World. Existing96MiB packet and768MiB cache limits
are unchanged. World owns prepared arrays and occupancy without a back-reference;
there is no World/Prepared cycle. Replacement uses genuine World/MapIndex owners.

## NativeKnown static occupancy

The separate immutable sparse index is derived only from admitted Float32 tree
matrices and genuine tile Geo. It uses Source stampTrunks' radius
`0.35 + 0.06 * hypot(matrix column0)` and the actual two-cells-per-metre disk
enumeration. Sorted unique cells provide allocation-free queries. Work is capped
at2M candidate visits and262,144 temporary cell entries. No empty base raster,
loose/furniture owners or unique Source Trunk identities are fabricated.

Index and visual arrays publish together. Existing native blocking/base queries
union the index at supported ground level0; underground, bridge and rooftop
cell queries retain their existing policy and do not inherit ground trunks.
Height/support geometry and sealed physical IR are unchanged. Static occupancy
uses the existing movement consumers; it is not a new solver. Snapping, flattening,
tree falling, TreeEscape exemptions and Rapier trunk colliders remain open.

## Authentic geometry, materials and lifetimes

`rust-generate-standing-trees.mjs` executes the unmodified Source crownShape,
pineGeometry, streetTreeGeometry, canopyGeometry and coniferGeometry constructors
with the original seeds/arguments and Three187. It runs in Node without a browser,
renderer, network or game. The ten shapes retain all original attributes and
index order: four far groups, two street broadleaf shapes and four canopy/bough
templates. Source geometry totals5,869 vertices /16,464 indices; the canonical
embedded bank is702,270B raw /181,380B gzip. Its adjacent descriptor records exact
normalized Source/generator hashes and bounds. The bounded decoder authenticates
the complete raw bank and refuses inconsistent counts/ranges/nonfinite data.
Existing game/Three notices apply; no new third-party code is downloaded.

(Until 22 December 2026.) Original `street-trees.webp` (1536x512,370,190B) and `bark.webp` (512x512,113,642B)
are authenticated before decode. Their Source sRGB interpretation, TextureLoader
flipY, bark mirrored repeat, linear mip filtering and anisotropy4 are preserved.
Unique RGBA pixels total4,194,304B; GPU mips5,592,404B. App caches the immutable
models/pixels across GPU recreation. The normal runtime asset whitelist includes
both images; no new flag is required and old frozen packages stay unchanged.

The bounded bank reserves65,536 packed picture slots,128 World selection receipts
and at most16MiB GPU storage including models/images/poses. It refuses whole
visible packets on overflow. Selection receipts retain only WeakWorld identity;
retired geometry is not pinned, and weak allocation/header/mask storage is
reported. Mixed MapIndex owners are refused. No per-frame I/O, geometry rebuild,
sort or instance allocation occurs on unchanged owners/view. Source6m reuse,
150m range,6m hysteresis and directional-view thresholds govern repacking. Normal
overhead restores actual far groups/canopy pictures; street detail uses actual
render_detail, independently of Photo life-size scaling.

Actual current season/weather supply BARE, colour, leaf/twig/needle selection,
wet/snow and wind strength/direction. Sway uses the existing elapsed simulation
clock, which holds while paused. The shader preserves original sampled bark and
cards, crown outlines/height fitting, DoubleSide alpha-cut geometry, Source
Lambert/fog and after-solid/before-contact-shade ordering. Native directional
tree shadow casting, lamp lighting, crown-stencil car outlines and the full
fine-leaf normal/shadow treatment remain explicit material limits. No pixel
identity or full forest-render parity is claimed.

The Root-union Metro hook must use the SAME actual `metro_trip.frame()?` receipt
as the ride renderer. Pass DIG as `[picture.x, ground-DEPTH, -picture.y, HOLE]`;
never infer it from View/actor height. The marker-only base has no active ride and
passes None. The checked patch `scripts/patches/rust-standing-trees-metro.patch`
applies the concrete integration below on the actual Metro branch.

## Ordinary qualification and integration

The returned Main patch includes cold preparation/cache retention, live/capture
updates and `standing_trees` status/capture records with mapped/final counts,
source digests, NativeKnown readiness, bounded nearest actual poses, resource
bytes, render cohorts and explicit remaining gaps.

The current Metro integration uses this private helper. Capture propagates its
Result with `?`; the refresh path composes it with the update through `and_then`
and reports the resulting presentation error:

```rust
fn standing_tree_cut(&self) -> anyhow::Result<Option<[f32; 4]>> {
    Ok(self.metro_trip.frame()?.map(|f| [
        f.picture.x as f32,
        (f.ground - sop_core::metro_trip::DEPTH) as f32,
        -f.picture.y as f32,
        sop_core::metro_trip::HOLE as f32,
    ]))
}
```

Root runs one ordinary route on a compatible frozen candidate:

```powershell
node scripts/rust-route-smoke.mjs --fast --fast-control-batch=6 --standing-trees-check --device-loss --seed-profile=<genuine-noon-profile> --facade-cache=<directed-cache> --binary=<candidate>
```

The observer uses real WalkingWay and ordinary controls from the default spawn
to foot edge3735951446>13095006298>0 at(-5.890667,-148.140917), about38m north.
It finds the actual prepared mapped tree at(-6.1,-143.6), then captures pedestrian
Eye, TPV and normal100m overhead. It restores real position/heading before the
established Physical drive/GPU/settings/save/fresh lifecycle. Actual support,
no blocked/collision state, complete preparation and draw receipts remain gates.
The captured cohort counts include GPU-clipped trees; they are not per-ID raster
proof. Readability/realism requires Root image review. No lane game/GPU/audio/FPS
run or new package qualification is claimed.

Final requested-profile directed-fine R1 Home retains94,901,954B (24groups) and
neighbor2_2 retains98,589,299B (43groups), within the existing100,663,296B limit.
Their sealed IR remains3,827,920B and4,184,272B respectively; the full existing
support/geometry comparison passes. Tree pictures
are offered only for actual Coarse/Fine GPU page receipts, so a newly decoded
World is not drawn above missing ground. Static Source-array counts stay distinct
from submitted picture/draw cohorts.

Focused offline validation passed: feature-enabled Native/Render/World all-target
strict Clippy, canonical geometry/image/hash/Naga checks, actual Home/dense/bridge
preparation plus off-profile/refusal/static-level checks, retained LOD/Weak owner
lifecycle, both requested full-fine R1 packets, and shared App/Render Wasm.
The ordinary observer source audit, Node syntax and affected packaging closure/
tamper checks passed. The connected checkpoint below supplies representative
views and lifecycle acceptance; neither CPU checks nor fast commands qualify
performance.

## Connected standing checkpoint, 2 December

Frozen `47f5abdf` (source `6230f237`) passes the combined standing/paved/Photo
ordinary route at `docs/evidence/rust-playable-route/1796171275117-296`.
The walker reaches the actual mapped tree by the real foot edge, turns through
ordinary controls and returns to the original route. Standing placement/model/
season receipts and near/far draw cohorts pass, followed by four genuine paved
target walks, Photo controls and clean export, streamed Physical driving, GPU
recreation, settings, Source save/menu/fresh resume and zero collisions.
Four selected standing Eye/TPV/top and recreated TPV images were reviewed.
The close standing views look up into the winter canopy; the recreated frame
checks ordinary chase-camera framing. This is representative winter appearance,
not every season, landmark or lighting condition.

The run advances 599.43 simulated seconds in 45.70 seconds of fixed-step
commands (about 13.1 times real time). Physics still steps at 1/60 s; muted
low-rate rendering is not an FPS or contact-audio measurement. The first
attempt `1796171219738-43828` remains failed: its observer omitted route byte
length from the bounded stored-walk receipt. Returning the already checked
actual byte length repairs the observer without rebuilding the executable.

Standing pictures and NativeKnown static disks are now connected. Full trunk
identity/rigid-body heights, snapping/falling, grass, hedges, dynamic shadows,
complete landmarks and R2 trunk contact remain required separate work. The
Prague R1 western scenario also has a separately recorded retired-device
callback failure; this successful route does not erase it.
