# Native static mapped fences and hedges

Fence leaf wind and standing-tree sway now use the same retained accepted visual
phase as native sky/asphalt/precipitation. Source `main.ts` advances `time.value`
with accepted dt, then supplies it to both weather effects and `TREE_SWAY`.
Using that existing native phase avoids freezing/jumping vegetation with Metro
or logical-clock changes; it adds no clock, RNG, resource or geometry.

The bounded static picture family now has a complete native CPU/retained-render
path and ordinary observer. Live eye/third-person/overhead acceptance is pending.
The shared visible fallback/captured Barrier height follows actual Source rules.
This does not install breakable ownership, a full Source registry or a new solver.

## Source authority and demonstrated correction

`src/map/fences.ts::fenceArrays` uses panel1.2m, hedge1.5m and railing1m defaults,
with the actual optional height overriding those values. Guard rails use their
fixed0.75m model height and chain bollards fixed0.76m, including when a tag is
present. The Source unknown-string branch is an ordinary panel. Wall heights
retain their separate existing native policy.

Actual Ujezd `2_0` fence row0 is a guard rail from`[101.87,-369.05]`, with no
height tag. The old native fallback/IR made it1.5m high. The shared Source height
helper now gives both the visible fallback and captured Barrier IR0.75m. No
kind, segment, identity, footprint, collision-cell stamping or solver changes.
The focused actual local-data test checks the sealed source/world identity and
both endpoints' true IR height span; affected default/fixed-model rules are
also tested. Historical images/receipts are preserved, not reclassified.

## Real preparation envelope before detailed admission

Canonical Source `fenceArrays` against actual retained ground inputs gives:

| Tile | Mapped lines | Sections |32B mesh |
|---|---:|---:|---:|
|Ujezd2_1|61fences|196|75,264B|
|Ujezd2_2|25fences|96|36,864B|
|Ujezd1_1|59fences+1hedge|242|126,720B|
|Praha51_61|53fences|206|79,104B|

The genuine dense hedge's two actual20m patches add365,796B of Source skin/card
attributes/indices (6,156vertices/8,010indices). These are preparation probes,
not installed native packets or GPU qualification. The small-map metadata has
353fence lines,22hedges and1guard rail; no railing/chain rows are present there.
No Source subset is deleted to fit.

Actual requested-standing+land+directed-facade packet baselines on integration
`c92472d5`, before this new bank/header is added:

| Tile/profile | Existing exact CPU | Remaining96MiB |
|---|---:|---:|
|Home2_1 R1|96,241,702B|4,421,594B|
|Neighbor2_2 R1|99,954,759B|708,537B|
|Dense1_1 R1(no nonexistent fine cache)|21,085,605B|79,577,691B|
|Home ordinary|123,019,112B|normal cache policy|
|Neighbor ordinary|126,433,013B|normal cache policy|

Normal packets follow existing768MiB cache admission; they are not silently
restricted to, or proved by, R1's96MiB contract. Final feature packets must be
remeasured after actual bank capacities/headers are present. New preparation
must share the real remaining384MiB worker allowance and its bounded32MiB phase.

The genuine public texture probes decode/count complete RGBA mip chains:
`street-fences.webp`768×1536→6,291,448B;
`hedge-face.webp`1024²→5,592,404B;
`hedge-leaves.webp`768²→3,145,720B. Shared planned GPU total15,029,572B excludes
small canonical procedural atlases. These bytes must enter actual shared
Renderer accounting; the probe does not establish a new uncharged allowance.

Two dense hedge height queries fall2–4.3cm north of its tile. Source's actual
TIN→lattice fallback gives12.9324598171/12.8527501307m. Existing captured IR
already uses this retained clamped-lattice/grade/kerb path (`capture_height`),
while the ordinary flat panel used outside-world zero. The detailed cold bank
will reuse that genuine kernel, not invent ground or clamp a sampled TIN plane.

The Source rounded hedge body is genuinely0.8m wide. Existing NativeKnown
barrier/captured IR remains a center-plane/raster approximation; full Source
volume/loose/break/TreeEscape contact is not claimed or replaced by a custom
solver. Any future detailed picture admission must expose that scope honestly.

The proposed ordinary demo extends the admitted standing route about32m toward
actual fence`[24.69,-137.44]→[27.97,-137.25]`, then uses a genuine WalkingWay
about193m toward the authored hedge`[-187,-56.1]→[-185.6,-77.8]`. Support/access
and pictures still require ordinary game qualification; no teleport or invented
fence location is a substitute.

## Canonical procedural atlas prerequisite

The original Source `pickets`, `leaves`, `barrier` and both `ironwork` Canvas
constructors are exported once by `scripts/rust-generate-mapped-fences.mjs`
in a blank GPU-disabled browser, using actual Three187 texture defaults.
The embedded `SOPFENC1` bank is11,851B compressed/229,376B decoded across all
five maps; the bounded World decoder validates canonical source/cache/pixel
hashes, complete ordered ranges and actual SRGB/flip/repeat/filter metadata.
It owns an independent immutable ModelIdentity and no map/World/actor pin.
No runtime browser, texture synthesis, network request or new packaging flag is
needed for these small original procedural maps. Actual photographed close
fence/hedge textures remain separate genuine runtime assets in the full feature.
This CPU atlas prerequisite is not yet a picture/placement/GPU readiness claim.


## Retained native feature and admission

`World` holds only a typed request. A boxed immutable `PreparedTile.mapped_fences`
bank borrows its exact completed World through Weak identity plus source digest;
it cannot keep retired terrain/MapIndex alive. Its real part/section/skin/card
capacities and allocation headers enter the existing final CPU total. Page host
metadata is additionally reserved there (128B header +256B per uploaded part;
Renderer asserts its actual types fit and checks actual Vec capacity). Captured
R1 packets use the actual remaining96MiB, ordinary packets retain the existing
768MiB cache policy. Both use the actual remaining384MiB worker allowance and
at most32MiB optional preparation. The optional Source kernels have a separate
10M counted-work refusal; this is not advertised as a shared terrain-work meter.

The complete original rows are prepared without truncation. Source panel atlas
rows/repeats, leaned two-face normals, rounded hedge growth/mitres, guard rail,
modelled railing and chain geometry are retained. The close hedge uses Source's
20m insertion-order patches, endpoint counts, patch-local cosmetic seed, skin
and leaf-card topology. Native prepares these bounded immutable patches cold,
rather than allocating one patch during a live frame. It never uses gameplay RNG.

The R243 storage correction retains each spray as one88-byte instance containing
the original four final-f32 corners and shared centre/normal/leaf attributes.
The shader selects those stored corners and exact0/1 UVs in the original
`0,1,2,0,2,3` order. It does not reconstruct or round a corner. Patch order,
cosmetic seeds, skin, wind, culling and Source distance/LOD rules are unchanged.
`hedge_leaf_vertices`/`hedge_indices` remain expanded logical Source counts;
`hedge_leaf_records`/`hedge_stored_indices` report actual stored instances and
index-buffer entries (zero: the six quad indices are shader constants).
The numeric262144-record and393216-index storage ceilings remain, with an
additional unchanged old leaf-buffer byte ceiling of262144×60B. The32MiB phase,
10M work,256patch,4096section and4MiB upload bounds remain. No expanded leaf
vertex/index buffer is allocated. The instance layout uses88B/seven vertex
attributes; device/appearance acceptance of this changed representation is
separate from its expanded-attribute CPU proof and shader/declaration checks.

Page readiness includes all expected fence parts. Only then is the original
mapped-fence panel fallback suppressed; walls retain their ordinary path.
CPU/input/shared-kit refusal keeps actual old visible panels and explicit
status errors. Geometry uploads are each bounded to4MiB and share the existing
Page GPU admission. Normal startup/neighbor, captured replacement and common
cold-load producers preserve the request. An already admitted bank cannot be
silently removed by a failed captured replacement. Exact nonowning World/digest
stamps, current Renderer/shared-atmosphere owner checks and Page retirement/reset
prevent stale payloads from being reused. No new retirement clock or ledger.

The8 original maps together occupy15,335,416B of complete SRGB mip payload and
176B shared uniforms, counted in Renderer totals. The3 photographs are explicit
runtime packaging entries; the5 small Canvas maps remain embedded. Decode/mips
happen cold, with fixed source hashes/dimensions and no per-frame I/O/allocation.
The ordinary Source Lambert/fog and canonical shared noise are reused. The real
season, wet/snow, sway time and storm-derived wind are read from current state.
The close hedge retains Source ranges/rank thinning and snow/wet color rules.

`fenceCamera` uses Source's `furnitureCamera(fromStreet)` presentation choice:
close photographed panels/.19 alpha-test/alpha-to-coverage in detailed views,
procedural atlas/.5 alpha-test in normal overhead. It is not keyed to avatar
life-size; tilted detailed Photo also gets this Source detail path. Close hedge
skins/cards follow actual detail separately. All view changes update retained
bindings only. Source fences/hedges are NOT CUTAWAY-tagged: no invented Metro
radius/clip is applied; actual scene depth/earth passes remain authoritative.

## Final actual packet check

Same actual source data, requested standing+land+fences and directed-cache input:

| Tile/profile | Complete final CPU | New geometry GPU |
|---|---:|---:|
|Home2_1 R1|96,387,558B|75,264B|
|Neighbor2_2 R1|100,051,431B|36,864B|
|Dense1_1 R1(no fine-cache source there)|21,687,133B|508,536B|
|Home ordinary|123,155,480B|75,264B|
|Neighbor ordinary|126,528,965B|36,864B|

These totals include the real new bank/header capacities and conservative Page
metadata reservation. Original positions/triangles/support/IR are unchanged
apart from the separately documented, authorized fence-height correction.
Source geometry counts remain196/96/242 sections. Dense1_1 exactly reproduces
2patches,816skin vertices,5,340card vertices and8,010indices. Its optional kernel
work is16,321 and temporary peak587,272B. Caps, cancellation, foreign/retired
World/source refusal and actual off-edge heights are checked. Small-map data has
no railing/chain rows, so no live mapped picture claim for those two kinds.

Affected checks: actual normal+captured packets;2Render checks (all shader entry
points with Naga +authentic photo/atlas decode/tamper); Native+Render all-target
strict with rapier-physics; shared App+Render Wasm; Node syntax/source audit.
No device/game/GPU/performance run was made in this lane. Earlier refused
checkpoints and Source height evidence remain local evidence.

## Ordinary qualification command

```
node scripts/rust-route-smoke.mjs --binary=FROZEN_EXE --fast --fast-control-batch=6 --mapped-fences-check --device-loss --seed-profile=GENUINE_NOON_PROFILE --facade-cache=.codex-attachments/cache/facade-directed-route
```

The source audit is also runnable without a binary/device:
`node scripts/rust-route-smoke.mjs --self-test-mapped-fences`.
The complete observer uses real WalkingWay and ordinary controls to1_1's nearby
panel/hedge, then returns to the exact start/heading before the existing driving,
save/menu/fresh/GPU lifecycle. This replaces the early32m panel proposal: that
Home panel has no close WalkingWay endpoint (nearest actual edge21m away).
Actual panel row0 midpoint`[-192.545,-77.305]` has a real footway goal
`[-190.5545776,-76.3536815]`2.21m away; hedge row59 has goal
`[-184.6613803,-66.8540034]`1.64m away. The latter is the approved roughly193m
approach. Both use real map hash/edge provenance and actual supported arrival.
Six close/TPV/normal100m top pictures plus common recovery/fresh captures carry
source audit +observer SHA in result/failure records. Counters prove submission,
not per-ID raster coverage; Root must review readable images. No teleport, height
patch, hidden HUD, forced owner or pixel-identity claim.

## Connected native acceptance, 2 December

Frozen `ccb189db` (Rust `b894a022`), receipt `1796186636438-6680`, passes the
ordinary supported193m fence/hedge walk, return, streamed Physical driving,
GPU recovery, settings and Source save/menu/fresh reload, with zero collisions.
All six new close/TPV/normal-overhead pictures were reviewed. Close wire mesh and
layered hedge are visible; hedge TPV and normal overhead are readable. The small
panel's TPV view is largely obscured by the existing MVP HUD, so this is not a
claim of ideal framing. Real fixed steps cover414.87 simulated seconds in41.91
command seconds (about9.9×); this is correctness evidence, not measured FPS.
The immutable shared candidate also passes Native/Render strict, affected HUD,
release and shared Wasm checks. Lane geometry/resource/Naga checks are reused.

Remaining: Source loose/down/repair/TreeEscape registry and full hedge-volume
contact; Source dynamic shadow/lamp-map completeness; live mapped railing/chain
views outside the supplied small map; broader visual/performance acceptance.
