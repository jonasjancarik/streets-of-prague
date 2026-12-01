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

## Required connected behavior

Source Tour shares one cached `taxi.meetingPoint` between pickup and return. It
may be captured only within 180m of the original pickup and only if its actual
result is loaded. It uses actual ordered drive-near(145), strict nearest distance
85m, Source path clamp/side/offset and real nearest-walkable(20). Missing graph or
World inputs are unavailable, never an invented pavement point. This required
provider, the shared five-step run, UI/progress/save adapters and Main wiring must
land before native Tour admission opens.

Ordinary proposed check: unchanged genuine Praha foot save, TPV, walk/E into the
original Hatch, J for the first Courier offer, K for Source's next Tour, J and the
two real briefing acknowledgements; drive to the real tourist, complete the three
actual drive-past targets and return/dropoff. The observer must pin real actor
and cargo identities, exact reward/progress/reputation, cancellation/away rules,
pause, F5/menu/fresh load and GPU continuity without forced plans or actors.

Read-only actual-data preflight finds all 13 sights inside Praha. A round from
the existing Újezd named place selects Národní divadlo, Karlův most and Rudolfinum;
their nearest actual raw drive segments are about 18.99m, 60.16m and 40.31m away.
That is useful input evidence for the 90m Source pass radius, not proof of a
connected live road journey, visible landmark fidelity or completed Tour.

## Checked planning leaf

Integration `ae649370` includes two focused Core and three World checks from the
feature worktree, plus strict Core/World all-target Clippy. The integration owner
also passes strict native all-target Clippy with the returned collision collector
and existing Taxi/Courier code. These checks cover the actual ordered Praha
catalogue, map filtering, strict thresholds/ties, genuine null and the Source
rates/limits. They do not open live Tour admission. The same feature owner
continues the scheduler, cached meeting point, native adapters, proposed Main
wiring and ordinary-control observer; no connected Tour receipt exists yet.
