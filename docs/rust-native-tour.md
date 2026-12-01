# Native sightseeing Tour

This slice uses Source `JOBS.tour` (`src/jobs.ts:199–235`), with the same shared
mission, passenger, car/cargo, Wallet and city-identity owners. Physical remains
the only handling mode. It adds no movement or collision authority; the current
custom driving solver is interim pending the separately required Rapier R1/R2.

## Planning prerequisite

`mission_places::prepare_sights(index)` retains the complete authored Source
13-sight table in order, filtered by Source's strict map bounds and projected
through the actual map CRS. No nearest-POI substitution or far terrain/GPU load
exists. `tour_mission::plan(me, host, sights)` uses the existing Source Picker for
the 100–450m pickup, then the exact nearest-first three-sight round: each sight is
150–2600m from pickup and more than 250m from the previous point, with the original
array order retained on ties. The pickup draw occurs even when too few valid
sights produce a genuine null. Missing catalogue inputs must be refused by the
host before Core changes its definition turn, not converted to null/rerolled.

The non-Clone plan retains the actual pickup catalogue and sight catalogue plus
three indices. It exposes five typed targets: pickup, three pass points and the
original pickup for return. It is not a native admission/readiness receipt.
Sights are capped at the complete actual 13 rows; existing 4096-place/1MiB cold
catalogue and 100k planning-work bounds apply. No truncated catalogue is accepted.

The fixed Source pay is 950 Kč plus up to 200 Kč from the mean spare fraction of
the **two timed** pickup/return steps. Pickup time is `round(90+d*1.3/5)` and return
time `round(180+roundDistance*1.3/5)`. The three pass steps have no timer and require
the same genuine cargo car within a strict 90m radius, at any speed. There is no
four-second automatic Tour repeat. Final Wallet.give('tour') precedes the Tour
count/earnings update; Source taxis gain 3 and their rival loses half with the
existing JavaScript rounding (from zero, couriers become -1, not -2).

## Connected native behavior

Source Tour shares one cached `taxi.meetingPoint` between pickup and return. It
may be captured only within 180m of the original pickup and only if its actual
result is loaded. It uses actual ordered drive-near(145), strict nearest distance
85m, Source path clamp/side/offset and real nearest-walkable(20). Missing graph or
World inputs are unavailable, never an invented pavement point. This required
provider is `NativeMissionTour`. It borrows the same Navigation/World inputs as
the existing passenger, retains only the actual cached point, and drops its
bounded graph-query reservation on successful Source stop/completion. It keeps
one 64-tile query scratch reservation under the existing GraphBudget (16KiB),
with at most 16,384 candidate edges and 100,000 operations per meeting query.
Unavailable support retains the first actual probe as streaming demand. It does
not invent a ground height or demand distant terrain for the sight catalogue.

`run_with_activities(..., CourierResources, TourResources { sights,
navigation })` is the combined Main adapter. All three existing update/action
paths use it, preserving the existing after-Crowd/after-Bags/before-body-contact
order and sealed receipt observation on errors. Old runtime/host constructors
and wrappers remain Tour-closed. Tour preflight runs before Source changes its
definition turn; missing sights are temporary unavailable, not a null plan.

The existing passenger remains the sole person/cargo owner. Pickup and return
take the same cached meeting point, with the original Source Flee intent and
following-Crowd-step movement. The three pass steps use only the real current
car/cargo key and actual position. Tour adds no passenger seats/door movement,
new car class admission, or alternative movement/controller.

The separate cold `MissionSightsReady` event keeps a failed sight catalogue from
disabling Taxi/Courier. Main's existing `mission_places` status adds
`sights_ready`, `sights`, `sights_error`, and `sights_cpu_bytes`. Runtime status
keeps its existing outer `taxi_mission.runtime` path and adds recipe `tour`,
`plan.sights`, `progress.tour_done`, `pass_ordinal`, cached `tour` readiness,
and the real callback's `me`/`car_speed`. These two callback values let an
observer distinguish the mission boundary from later body contacts.

Optional saved `jobs.done.tour` is read independently. An unsupported unowned
value disables only Tour and remains raw; there is no invented zero. Completion
patches the actual Tour counter/earnings and existing reputation paths, keeping
opaque siblings and cumulative dirty capture. Scope rebind/load uses the
current/imported optional Tour counter with no wallet replay or offer-clock
reset. Native dialog/HUD retain exactly two Source briefing lines and five
actual goal cards in EN/CS; the pass cards have no countdown.

Ordinary check: unchanged genuine Praha foot save, TPV, walk/E into the
original Hatch, J for the first Courier offer, K for Source's next Tour, J and the
two real briefing acknowledgements; drive to the real tourist, complete the three
actual drive-past targets and return/dropoff. The observer must pin real actor
and cargo identities, exact reward/progress/reputation, cancellation/away rules,
pause, F5/menu/fresh load and GPU continuity without forced plans or actors.

```powershell
node scripts/rust-tour-smoke.mjs --self-test
node scripts/rust-tour-smoke.mjs --fast --binary=rust/target/release/sop-native.exe --near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin
```

Pass the actual prepared near-cache path if different; the runner uses the same
unchanged genuine Praha foot seed/profile as the existing Courier observer and
also accepts its `--seed-profile`, `--seed-slot`, and `--data` options. Correctness
mode is always fixed 1/60s, fast/muted, preview 5Hz. It retains the shared game
lock, bounded logs, source/data/binary hashes, isolated profile, deadline and
owned-PID cleanup. It selects Tour through ordinary J/K, never a direct job or
actor injection. It reads actual routes/metadata, uses ordinary Physical
controls, single-steps source transition ranges, and refuses an unreachable
endpoint rather than inserting an off-road waypoint. At the pickup it stops
outside boarding range, exits normally and uses genuine WalkRoute to review
the same tourist from third person, overhead and pedestrian Eye before
returning to the same original Hatch.

CPU qualification: nine affected Core scheduler checks; the affected native
runtime65/projection57/UI12 carriers; strict Core/Native all-target Clippy; shared
Core/World Wasm; and Node syntax/Source-plan/payout self-checks. The cache fixture
uses a bounded local toy walk edge, not a kilometre-long single walk segment
that exceeds the existing Source Crowd work cap. Restricted filesystem runs of
two unrelated atomic-transfer hard-link checks returned the known sandbox
EPERM; the permitted rerun passed without changing the guards. No game/GPU run,
completed live Tour, visible landmark fidelity, audio or performance acceptance
is claimed by these CPU checks. Root owns the actual ordinary-control run and
normal overhead/pedestrian visual review.

Read-only actual-data preflight finds all 13 sights inside Praha. A round from
the existing Újezd named place selects Národní divadlo, Karlův most and Rudolfinum;
their nearest actual raw drive segments are about 18.99m, 60.16m and 40.31m away.
That is useful input evidence for the 90m Source pass radius, not proof of a
connected live road journey, visible landmark fidelity or completed Tour.

## First live observer failure

Receipt `docs/evidence/rust-tour-smoke/1796143276763-19344` on frozen binary
`c8ad6b6f` remains failed. The genuine tourist pickup and first two sights passed;
the observer then reported obstruction while driving toward Rudolfinum, at
`[-3586.67587887842,3160.52206344930]`, speed2.879m/s, damage0, no mission fault or
missing terrain. A CPU reconstruction from its actual ready metadata matched the
last reply's436.022754197684m/105points/11edges exactly. Its junction curve contains
a sub-metre backwards cusp near station200m, stranding the old current-segment
projection while six-metre pursuit continued onto the following real segments.

The script now projects only forward on that same authored route within its
existing6m lookahead and7m intermediate corridor (at most64 local segments).
It advances external driver bookkeeping through such local cusps, never creates
a waypoint, jumps to a distant parallel road, moves a body or alters a Source
target. The final endpoint remains with ordinary pursuit, and the actual90m pass,
pickup/return predicates,600-step true-stall guard, route/deadline limits and all
money/save assertions remain intact. Failure diagnostics now retain the last
cursor and actual path/stations in the existing bounded trace. Focused Node
checks cover this actual cusp, outside-corridor refusal and final-end behavior;
the same frozen binary still needs the actual rerun.

## Checked planning leaf

Integration `ae649370` includes two focused Core and three World checks from the
feature worktree, plus strict Core/World all-target Clippy. The integration owner
also passes strict native all-target Clippy with the returned collision collector
and existing Taxi/Courier code. These checks cover the actual ordered Praha
catalogue, map filtering, strict thresholds/ties, genuine null and the Source
rates/limits. They do not open live Tour admission. The same feature owner
continues the scheduler, cached meeting point, native adapters, proposed Main
wiring and ordinary-control observer; no connected Tour receipt exists yet.

## Connected Tour qualification, 1 December

The repeat `docs/evidence/rust-tour-smoke/1796144308517-4932` passes on the
same immutable `c8ad6b6f` executable (source `2457763f`). The genuine Praha foot
seed is unchanged: no coordinate, clock, body, RNG or job fields are patched.
Ordinary J/K selection, both briefing lines, actual tourist pickup, the three
strict90m same-cargo sight passes and cached original meeting-point return all
complete. The two timed spare fractions are0.0558232932 and0.7331730769, giving
exactly1,029 Kč. Saved money is11,029, Tour count1, earnings1,029, failed0,
taxis+3 and couriers-1; Taxi/Courier completion counters remain0.

F5, menu/fresh reload and GPU recreation retain the genuine saved outcome
without paying again. Both owned processes exit0. Eight selected offer,
briefing, pedestrian TPV/Eye, paid TPV/overhead and recovery/fresh views were
reviewed: the person, instructions and payout are visible/readable. Coarse
facades, simple tourist presentation and the close cockpit/dashboard framing
remain visible limits; this does not qualify landmark fidelity or full visuals.
The journey records six contacts and damage4.2509633080, so no clean-driving
claim is made. The failed first receipt above is preserved separately.

Fixed1/60s commands cover688.90 simulated seconds in71.794 command-wall seconds
(about9.6×), excluding startup/capture overhead. This muted correctness run
does not qualify audio, frame times, physical controller hardware or Rapier.
The executable keeps the interim legacy Physical solver; R1/R2 remain required.
