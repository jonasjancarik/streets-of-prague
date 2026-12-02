# R1 western Praha pedestrian underpasses

This continues the real `52_61` Home with its actual western neighbour `51_61`.
It is not a car tunnel: the source has two short pedestrian tunnel edges and no
tunnel DriveGraph edge. The current walker keeps its existing movement/support
authority. Rapier exclusively moves genuinely detached mapped props; the original
Hatch remains the temporary legacy kinematic proxy. R2 driving remains open.

## Complete source capture

The actual `51_61` TIN has 9,914 points and 19,507 triangles. The unchanged
triangulator preserves triangle/order/side/constraint/render data. Its opt-in
meter counts actual seed, sort, hull and flip work, with cancellation before
returning provisional output. This replaces the conservative `n²` precharge:
actual western preparation uses 1,452,538 of the unchanged 100M operations.
Home uses 636,124. Kept/lost source constraints remain 2,783/6 and 2,879/28.

The finite input count changes from 8,192 to 12,288, not the global work or byte
allowances. The conservative pre-allocation recipe is 1,024 bytes per point for
decoded owners/topology/sparse-node overhead, 65,536 side-height records at 16 B,
262,144 lookup references at 16 B and 4 MiB fixed conversion/reserve overhead. At the
maximum this is 22,020,096 B inside the same 32 MiB TIN transient phase. The edge stack
has a checked 6-per-input-point bound; exhaustion discards the whole preparation.
The 384 MiB worker, 48 MiB retained input, 96 MiB final tile and Scene bounds remain.

Tunnel floors observe the actual drape geometry before Float32 upload. Lining
uses the same producer geometry and explicitly preserves the Source
`ground.finish` Float32 XY intermediate when sampling its authored shell; it
does not recover collision geometry from a render Mesh. Floor, side walls,
soffit and lining have genuine level −1 and must have finite declared heights.
The default path retains its existing sampler fallback and render output.

Upper terrain remains a solid level 0 surface. At the eastern underpass endpoint
`[-4482.18,2348.42]`, actual upper support is 61.0350564469 and tunnel floor is
56.8652873667 relative to the map reference. The camera's floor−1..floor+6 bore
prism is a visibility policy, not physical excavation or a collider filter.
Captured terrain/road/kerb/area components reuse that same visual splitter before
indexing, preserving all attributes, material/role ranges and the upper surface.
Its captured-only allocation preflight shares the existing 128 MiB component phase
with already-staged chunks, including input, index, clip scratch, output and
old/new range overlap. Dense cuts refuse; no physical face is hidden to fit.

Actual complete western receipt with the checked paved bundle:

| Source layer | Unique vertices | Triangles |
|---|---:|---:|
| Building |2,073|2,848|
| Surveyed stair |1,451|1,518|
| Terrain |32,999|49,480|
| Road |51,797|47,509|
| Kerb |8,052|7,521|
| Barrier |810|808|
| Step wall |1,013|1,342|
| Tunnel floor |394|704|
| Tunnel soffit |287|444|
| Tunnel wall/lining |160|146|

IR is 5,391,568 B, peak 9,587,408 B; the complete tile is 26,136,393 B and normal GPU
geometry 5,104,548 B. All 12 kind states are sealed; bridge kinds are actual absence.
The source recipe includes six surveyed flights, 13terraces and 30walls.

## Paired memory boundary

Actual Parry cooks succeed for both complete source receipts. Home shape
reservation is 32,441,888 B and western 33,548,608 B: together 65,990,496 B, only 69,792 B
below the unchanged 63 MiB shape allowance. Western conversion input is 3,724,704 B.
The historical remaining-Scene compound check therefore explicitly refuses the
western recook; that refusal remains a meaningful test/evidence record.

First atomic upgrade already has a real 384 MiB worker permit through
Work→Finished→Candidate and all stale/refusal/drop paths, then exclusively checks
final Scene shape capacity. The sealed-source recook now preflights actual
conversion bytes and reserves source packet plus conversion overlap in the same
cache before starting. Its single real permit stays with Work→Finished until
successful transfer or final stale/cancel/drop destruction, after the source and
provisional cook. This is a conservative extra charge while Parry takes ownership
of converted arrays; opaque allocator scratch/RSS remains unmeasured. The explicit
scratch-backed cook entry separately enforces remaining final Scene shapes.
Existing `Cooked::prepare` compound semantics and the upgrade 384 MiB path stay
unchanged. Status reports `pending_source_pin_bytes` and
`pending_conversion_pin_bytes`. The original real compound-check refusal is
retained beside the paired retirement/recook/stale-owner checks; no estimate or
global limit is reduced.

## Ordinary observer

Root alone runs the real device. The existing Praha observer's
`--western-check` continues after real Home contact, retreat and natural sleep.
It follows the same already-driven street and real Petřínská polyline westward
in ordinary reverse, explicitly **against the mapped one-way direction**, with
no legal-DriveWay claim, altered route, pose/clock/velocity patch or teleport.
It parks, exits through normal E, uses actual Core WalkingWay to the eastern
underpass and requires observed level −1 support near the mapped tunnel edge.
The installed whole western collider receipt and legacy walker traversal are
separate proofs. It returns through real WalkingWay with the actual authored
goal level −1, then performs a short ordinary local exit through the real portal,
uses Source interaction reach plus ordinary timed E, drives back along the same road, and requires
independent western collider retirement with sleeping Home props unchanged.

The mapped footway sequence is
`[-4494.36,2335.49] → [-4482.18,2348.42] → [-4481.90,2351.95] → [-4483.53,2356.51]`.
The observer uses the actual northern short edge of the eastern bore, at 80% of
that authored edge. Its outer/inner targets are 1.5 m outside /0.75 m inside along
the source clockwise ring's outward normal. These are query/local-control goals,
never a fabricated WalkingWay. Actual Core controls naturally enter 0→−1, visit
both mapped ends and return through the bore in 1,193 ticks. An ordinary 96-tick
local exit regains level 0 with no support/pose mutation. This CPU scene is not a
native game/device qualification.

The genuine existing graph has a remaining limitation: a level-less return
target picks an upper-level footway through the bore's west side. The real Core
walker obstructs near `[-4484.3369,2359.1507]` at level−1; that failure is preserved
as a negative test. `walk_route` now optionally accepts the EXISTING
`WalkSpot.level`, defaulting to None for all existing mission callers. The actual
authored −1 target fixes the route back through the bore, while the final local
portal exit is recorded explicitly as ordinary controls, **not** a WalkingWay
or access certificate. The routing limitation is not hidden or claimed solved.
A bypass, obstruction,
unready source, budget refusal or missing level transition fails honestly.
TPV, pedestrian Eye and normal overhead captures need Root's visual review.
No lane game/GPU/performance run or live tunnel claim has been made.

Root practical command (feature build required):

```powershell
node scripts/rust-rapier-praha-smoke.mjs --western-check --binary=YOUR_FEATURE_EXE "--facade-cache=.codex-attachments/portable-praha-20261201-27f3/Streets of Prague (native 27f3) & Praha/assets/native/facades"
```

## Standing-grove walking boundary

The later complete-standing run on `e2b66591`, receipt
`docs/evidence/rust-rapier-praha-smoke/1796172797252-31940`, verifies two
genuine Destroyed callbacks, unchanged CPU props, row16071 contact/natural sleep
and the whole western65,990,496-byte collider admission. It then **fails** the
ordinary portal approach at `[-4506.3467,2271.1202]`; the process exits cleanly.
No complete native underpass traversal is claimed from that receipt.

The genuine Way follows footway `300107401>300107403>0` along
`[-4514.97,2229.44] → [-4505.09,2278.06]`. Prepared tree855 is at
`[-4505.5,2271.19995]`, with another real tree526 to the left at
`[-4509.3999,2270.5]`. The interior standing obstacle is separate from the
actual first-connector `start_access` proof. The external walking driver does
not already route around every interior NativeKnown trunk.

Only the Western observer now has a bounded ordinary local detour callback. On
real lack of progress near a reported standing tree at level0, it considers
short left/right offsets from the **actual current Core Way segment** and
rejoins an exact interpolated point at most4m ahead on that same segment,
retaining its real endpoints/fraction. Before movement, all segments require
real read-only Surface readiness, exact current level, finite height, clear
cells and the genuine .3 m foot probes at intervals no greater than .2 m.
A conservative local height discontinuity also refuses the candidate. At most
four local maneuvers are admitted within the unchanged overall walking step/time
bounds; each keeps its actual tree, Surface refusal/selected points and controls.
Slow normal Eye input remains subject to real movement/collision. No tree, cell,
geometry, support, clock or actor pose is patched.

This maneuver is explicitly **local controls, not a WalkingWay/access
certificate**. After its actual arrival, the old route is discarded and a NEW
Core route is requested to the unchanged portal goal. Missing/blocked corridors
or an actual runtime obstruction still fail. The ordinary Courier helper's
default controls are unchanged. The Praha wrapper now retains the supplied
`courier_walk` summary, including the final actual target/control even when its
first64 sampled rows are full; local preflight failures are retained too.
Focused Node syntax/source-plan/local-refusal checks pass without a game, GPU
or Rust rebuild. Root must replay/review before any new traversal qualification.

The next unchanged-binary receipt `1796173693006-19508` verifies the actual
left0.9 m local maneuver: 150 genuine Surface queries and291 ordinary ticks,
reaching `[-4505.7803,2274.9878]` and then requesting a new route. It remains
**failed overall**: the shared7200-tick walking limit fires at7202 while the
walker is still progressing near `[-4497.9531,2317.6632]`. No collision or
underpass completion is inferred from that limit failure.

Only the Western caller now derives a finite allowance ONCE from the first
matched usable Core Way. For this actual521.8677698 m /67-point Way and its
10.1593596 m certified start gap, the allowance is33,712 ticks: actual length
plus start gap at a conservative1.2 m/s planning pace (below ordinary .4-throttle
1.44 m/s), .5 s per real point for turns/settling,5 s final settling, and the
existing four×1200-tick local-maneuver ceiling. Any already-consumed readiness
ticks are included. The admitted components and limit are retained in
`courier_walk.step_allowance` and the successful walking receipt; replanning
does not reset or expand it. An actual derived result above36,000 ticks refuses
before following that Way. Western final batches are clipped to the remaining
admitted steps. The default Courier7200 limit,120 s real walking wall bound,
240 stalled ticks, four local detours and600 s owned-scenario wall bound stay
unchanged. No Source deadline, speed, route, arrival or support rule changes.
Focused syntax/actual-length allowance/refusal and existing walking checks pass;
Root owns the unchanged-binary replay. No Rust build/game/GPU was run in lane.


The later unchanged-binary receipt `1796174252233-34492` remains failed.
The first tree855 detour succeeds again, but the next obstruction is tree442 at
`[-4496.20020,2322.80005]`. The actual walker stops at
`[-4496.92632,2322.65027]`, only0.740m before the actual Way corner
`[-4496.92,2323.39]`. All six direct-side candidates refuse before movement:
Surface reports real ready level0 cells255 at their first lateral samples.
This is a blocked corridor result, not missing data or proof that no local
walking passage exists.

The Western-only local driver now tries the same six direct-side candidates
first, then twelve candidates with a0.6m or0.9m retreat opposite the current
actual segment direction before the side move. Retreats may not extend behind
the real previous segment endpoint. Their forward side leg and final exact
on-segment rejoin point stay unchanged; the actual current corner is retained
as that rejoin in this failure. Every retreat, side, forward and rejoin segment
passes the SAME genuine Surface/level/height/cell and0.3m foot-probe preflight
before any ordinary movement. No probe, current cell or unknown support is
waived. Actual geometry may still refuse every candidate.

Each complete candidate remains at most14m; the existing total2400Surface
queries,1200ordinary ticks,30s local wall bound, four local maneuvers and
first-Way/global bounds remain unchanged. Candidate receipts add the exact
retreat length and all actual points/refusals. These are ordinary local controls,
not an invented WalkingWay/access certificate. A successful maneuver still
requires a new real Core route to the unchanged portal goal. Focused syntax,
actual-corner geometry, no-movement-on-refusal and existing Praha source checks
pass in CPU-only mode; Root owns the unchanged-binary replay.
