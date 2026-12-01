# Classic Courier practical observer

`scripts/rust-courier-smoke.mjs` is an external ordinary-control observer. It does
not implement a mission, move actors directly, change clocks/RNG, or create a car.
Root must connect the genuine Courier runtime and carried/ground-bag consumers
before running it. CPU checks alone do not qualify gameplay or appearance.

```powershell
node scripts/rust-courier-smoke.mjs --self-test
node scripts/rust-courier-smoke.mjs --binary=PATH_TO_NATIVE_EXE --near-traffic-cache=PATH_TO_REAL_BANK --bag-check
```

The default data directory is `public/data/praha_now`. The default seed is the
genuine fresh native foot save in
`docs/evidence/rust-map-seed/1796120036036-47364/profile`, slot
`hand:1796120040582`. Override with `--data=DIR`, `--seed-profile=DIR`, and
`--seed-slot=hand:NUMBER` when supplying another genuine same-map source save at
the known safe geographic site. The original seed and its clock are copied
unchanged into a fresh isolated profile. No car/heading/area patch is performed.
The selected map projection/index/lines/signals, executable, near bank, Source
files and observer helpers are hashed; the relevant inputs are checked again.

The runner takes the shared exclusive game lock, starts its own directly spawned
native child with a dynamic JSON-confirmed loopback port, and retains bounded
logs, captures, failure receipts and observed child-exit cleanup. It uses actual
`1/60` fixed steps, mute and 5Hz preview. No FPS, listening or PCM claim follows.
There are at most two owned processes: the initial run and a fresh saved resume.

## Ordinary scenario

The child uses the ordinary city-life `--cycles` profile as well as traffic and
crowds. That profile currently prepares the actual shared bag owner and all
Ground/Foot meshes; traffic plus near-car assets alone does not prepare them.
Missing consumers must refuse acceptance rather than be treated as ready.

## First live attempt

Frozen executable `56126faa…8d2f` (source `bb778877`) reaches the genuine cold
foot state, walks to the nearby original Hatch, enters through ordinary E and
shows the real Courier offer and two briefing lines. Receipt
`docs/evidence/rust-courier-smoke/1796127859559-23152` then fails the bounded
pickup approach. The actual legal road path initially heads south while the
parked car faces north. The pursuit controller attempts a forward turn into
the street edge, records 23 small collisions and trips its obstruction bound.
No pickup, reward or completed Courier job is qualified. The owned process
exits cleanly. The failed receipt remains unchanged; ordinary control must
handle the initial heading reversal without moving the body or inventing a road.

Later frozen `4f19fbbf` supplies the real walking API and the repaired parcel
units. Receipt `1796130250927-27236` retains a failed observer E selection after
its photo backstep; the real car capsule gap was 1.51 m versus the parcel's 1.68 m,
so Source correctly began boarding. The observer now walks to its actual drop
position before pickup. Four parcel TPV/Eye/top images were reviewed separately;
this does not turn the overall failed receipt into a completed-job result.

The next receipt `1796130481369-19088` passes actual pickup, orange put-down,
pickup and remount, then exposes tile `49_58`'s tunnel preparation budget refusal
on the delivery drive. It records 200.15 unpaused simulated seconds in 21.57
seconds of step-command time, with no readiness yields. Pickup had nine collisions
and zero car damage in this run; the earlier 370-collision result stays recorded.
The owned process exits cleanly. The tunnel error remains a real streaming blocker;
no filtering, payout or completed Courier job is claimed.

1. Restore the actual foot seed. Read the actual original Hatch and its authored
   front-door geometry, then walk to the nearer front door using ordinary Eye
   steering and enter with E/timed boarding. A car more than 25m away, blocked
   walk or missing source resources fails explicitly; no body is relocated.
2. While driving that same original Hatch, press ordinary J to offer and J to
   accept the classic Courier. Check both actual first-time briefing lines and
   advance them explicitly while the world keeps moving. K is not invoked: its
   next-family/other-job consumer remains outside this checkpoint.
3. Use current-map `DriveRoute` results, actual car steering geometry and ordinary
   Physical inputs. Await explicit `route_navigation` readiness, matching the
   actual current mission target, before authoritative queries. Pending metadata
   advances real Source time through ordinary steps and awaited IO event turns.
   A blocked/missing/outside/partial route is a real failure, never an empty road
   or invented shortcut. Legacy binaries lacking this status retain the old
   explicit missing-receipt wait, but still must have Courier DTOs to proceed.
4. Observe the actual pickup within Source 12m and speed <=1.2m/s. The logical
   shared owner must carry `#f2a51a`; its `parcel` flag remains false (that flag is
   for the distinct footCourier handoff), and `back` remains orange even while
   the mounted renderer correctly suppresses the carried picture.
5. With `--bag-check`, stop, perform ordinary timed E exit, and walk outward from
   the actual exit anchor. Capture the genuine carried picture in Third. E must
   put down a new orange ground-bag ID at the Source .7m offset, and the next E
   must pick up that same ground bag without leaving a duplicate. Return along
   the actual walked path and remount the original Hatch. Other nearby vehicles,
   blocked support, expired Source time or refused E actions fail honestly.
6. Drive to the actual delivery place and stop within the same Source conditions.
   Observe both goTo transitions at one fixed step, bind their actual `left/limit`
   shares, and require the exact Source rounded payment, Courier done/earned,
   wallet, couriers +4/taxis -2 and cleared carry owner. No fake person/boarding
   animation is required: classic Courier uses `goTo`, not `handParcel` or Taxi.
7. Check pause freezes, ordinary F5/source validation, real saved-games menu load,
   actual device destruction/recovery, and a fresh-process same-slot resume.
   Reward/progress/standing must survive without replay. Timed original-Hatch
   resume boarding, when present, advances normally after checking the saved
   cold clock. Third, actual driving Eye and normal overhead captures require
   Root's visual review; source-body/cockpit claims come from the runtime, not
   the view request alone.

## Native contract and bounds

The compatible outer path is `taxi_mission`, with `runtime.id == "courier"`
during offer/on. The existing actual `plan`, `target`, `left`, `dialog`, `run`,
`sequence`, receipt and fault fields are retained. Both runtime progress and its
save projection expose actual `courier_done` alongside legacy Taxi `done`,
`failed` and `earned`; the projection also exposes actual standing and dirty
ownership. No classic Courier `cargo` or passenger lease is fabricated.

`cycles.carried_bag` exposes `carried`, `parcel`, `back`, `interaction_ready`.
`cycles.contacts.bags` supplies the actual `bag_id`, colour, position/height and
pose. Optional visible checks use the capture's own
`capture_draw.carried_bag_draws/carried_bag_instances` and `ground_bag_draws`.
Capture JSON is a draw record bound to the returned full status's actor pose;
it is never treated as an independent full command status.

Each leg caps 256 authoritative queries/36,000 steps/180s wall time. Metadata
waits have a separate 1,200-poll/7,200-step/60s wall budget and consume no query
budget. Only the first eight complete directions are stored across both legs;
up to 512 bounded hash/size summaries remain, including on failure. Direct car
arrival requires a reached route with actual endpoint gap <=10m. A delivery
road-end transfer can instead use the genuine endpoint within Source's 200m
goal-candidate window, as described below; this does not complete the job.
There is no off-road fallback. Whole-session wall time is
600s, each child 480s, logs 4MiB/child, JSON 16MiB/file and PNG 8MiB/capture.

The focused CPU self-check executes the unmodified Source `goTo` function at its
radius/speed/carry/end boundaries and tests observer payout, projection, owner,
metadata-block and one-step-arrival checks. This is not a new image/precision
corpus, a footCourier/contact qualification or a live Courier completion receipt.

## First live approach correction

Failed receipt `1796127859559-23152` remains unchanged. Cold foot walking,
ordinary Hatch entry, offer and both briefing lines passed on binary
`56126faa49d54ff2e38397917b0daf205ba4840a855c3497a3a9946b2c0d8d2f`.
Its actual first road tangent was -1.53522 radians (south), while the Hatch faced
+1.57080 (north). The authoritative 591.17m route was reached, with endpoint gap
1.93m. Actual source tile `52_61` identifies this first Zborovská edge as one-way,
width3.75m; its following Petřínská edge heads east. The forward-only pursuit
commanded positive throttle into an attempted U-turn. The final car had moved
north/west instead, with 23 actual collisions and no useful route progress.
This is an external control defect, not evidence that the route was missing.

The Courier driver now chooses forward or reverse from each genuine queried
route's first tangent and the actual body heading. Reverse pursuit uses a
virtual heading offset only inside the test calculation, negative throttle and
inverted steering; no actual heading/velocity/path point is modified. It uses
ordinary 6m/s straight and 2m/s turn targets (1m/s near a Source goal), compared
with the unchanged forward 9/3 targets. A direction change first brakes through
ordinary steps if needed. No invented U-turn/clearance point or reverse-distance
cap is introduced: part or all of a legal road route may be backed along, under
the unchanged Source deadlines, leg bounds and obstruction checks.

Each leg's `motion` receipt records `forward_control_steps`,
`reverse_control_steps`, `direction_change_brake_steps`, direction decisions and
`observed_forward_distance`/`observed_reverse_distance`. These distances sum
actual RPC-endpoint center chords, signed by the mean actual body heading;
unobserved substep paths are not reconstructed. Tiny stationary numerical jitter
is excluded only from the evidence tally. Forward driving is not claimed for
reverse travel. A CPU replay of the preserved first input changes throttle from
+1 to -1 with the same actual steering magnitude .43606; this is a control
calculation check, not a Physics or live-game qualification.

Repeat `1796128282049-44856` reached the genuine pickup and orange carried bag,
then passed ordinary exit, putdown, pickup and remount. It did **not** complete
the job: the delivery DriveWay ended 39.867832m from Anděl, outside Source's 12m
goTo radius. Its actual reply is retained at `last.json.last.drive_route` (the
file is a wrapper, not the reply itself): ready/reached, 2,028.48m, 32 edges,
endpoint `(-4498.676608,1326.744004)`, goal `(-4496.960345,1366.574877)`.
That is a real pedestrian-access dependency, not authority to loosen the
Source gate or drive a fabricated final segment. A genuine walking-route query
and ordinary dismount/walk are the next integration requirement.

The pickup also recorded **370 actual collisions** and damage `0.7247349638`;
its 20 replans and mixed reverse/forward travel are not a clean-driving claim.
Leg receipts now report actual before/after collision/damage values and deltas.
Every queried reply's bounded hash/state/endpoint summary is recorded before
validation, so rejected endpoints remain apparent in `result.json`, without
duplicating the retained raw command status. Bag-remount trace uses the actual
returned boarding status rather than the earlier pickup snapshot.

## Genuine pedestrian delivery access

The observer now requires the real `walk_route{x,y}` native adapter when road
access ends outside the Source goTo radius. It drives the actual DriveWay to its
last point, slows/brakes there, and uses ordinary timed E exit. It then asks for
the **unchanged** static delivery goal. Source arrival/payout still requires the
actual walker within 12m; the car's remote position cannot complete it.

Ready walking replies must have profile `native_known_foot`, the current
navigation revision, the exact actual walker/support-level `from`, and a goal
whose level remains null. `start_access:true` and `start_gap` certify the actual
Source-selected first connector, including the native access recheck to the
first emitted point. The script follows that connector and the genuine Core
points only. It accepts actual reached paths, or explicitly labelled nearest
paths whose real endpoint gap is <=10m, solely to attempt the real Source arrival
predicate. A blocked/no-route/outside/error result fails; Missing/Unready receives
bounded ordinary steps/IO turns, never an invented segment or deadline extension.

Player's actual Anděl CPU World/WalkGraph proof has 205.849m/11streets/19points,
gap .141127m and an 8.7969m certified start connector, detouring via Nádražní.
The endpoint's 39.87m straight-line distance is not a walking path. The external
driver uses ordinary Eye controls and Shift/run where appropriate, single steps
near Source arrival, and observes the actual `left/limit` completion boundary on
foot. Source clocks/limits remain unchanged. After completion a fresh genuine
walking query leads back to the actual original Hatch door for E remount and the
existing car save/menu/fresh/GPU lifecycle; no stale parked coordinate is used.

Each walking leg caps 7,200 steps/120s wall time, 64 Ready paths and 1,200 total
queries/readiness polls; unready waiting has its own 1,200-step/60s wall budget.
Two legs retain at most 2,400 summaries and the first four full walking replies
(2MiB each). `walk_directions` and the leg's `records` preserve actual flags,
start proof, hash and endpoints before validation. Focused CPU checks reject
wrong/uncertified connectors, inferred goal levels, stale graphs and unreachable
endpoints before any ordinary movement. These checks are not a live delivery.

The optional orange ground-eye capture also walks the actual player about one
metre back before aiming at the source ground-box center (`.17*SCALE`). This
keeps its full geometry in view and stays within Source's real 2m E pickup
range. It changes neither camera height nor bag geometry. Live readable pixels
and actual completion remain Root's serialized qualification work.

## Completed delivery, independent return-approach correction

Receipt `1796131443006-42996` on source `eff23cb8`/binary `6f08869b…`
completed the real Courier: paid454, money10454, Courier done1/earned454/failed0,
couriers4/taxis-2/pubs0. The Source remaining-time ratios were .1847368421 and
.3575107296. Actual delivery completed on foot at
`(-4502.345397,1355.876457)`, within the unchanged 12m predicate. The 205.98m
WalkingWay describes the available route, not distance fully traversed: this
live approach stopped earlier when Source goTo completed (692steps/11.53s).
The original payout and failed-return evidence remain preserved. Save/reload
qualification was not reached; this does not undo the actual completed job.

The subsequent return path ended at a previously chosen far-side door. At the
failure, the walker was car-local `(along=-.27778,left=+1.245)` and the selected
door `(-.2775,-1.425)`: its static final segment crossed the real parked Hatch.
Intent speed2.88 with a stalled actual position is consistent with the car's
dynamic collision boundary; ground/support were ready. `native_known_foot`
certifies static-world connectors, not dynamic cars, so this is not evidence
that native ground or waypoint heading failed.

The observer now ends that return approach at the **actual Source E region**:
`interaction::Vehicle::gap <=1.8`, using its length-based capsule formula,
not a width rectangle or an arbitrary .6m door-point requirement. It retains
the actual Core path/goal, creates no wraparound points, and calls ordinary E.
Source selects the nearest eligible body/support/door; a nearer body or lying
bag can still take priority. Only the subsequent real boarding result proves
the same original Hatch was admitted. The script records the approach gap and
still verifies that body key, reward and source-save lifecycle. This changes no
mission-arrival radius, collision geometry or runtime eligibility. On-foot
delivery and source on-foot saving remain legitimate game behavior; remount is
this observer's separate lifecycle check, not a production completion gate.

## Persistence before the new scene's first ordinary tick

Receipt `1796131901070-20184` completed449, returned and remounted the original
Hatch, then F5 saved the real money10449/Courier1/earned449/failed0/standing.
The actual menu load restored those values at epoch3/sequence0 and the exact
saved clock, with an available idle mission owner and no pending receipt/fault.
Its acceptance `ready` flag was false and traffic state null at Game.elapsed0.
This is the scripted first-tick lifecycle, not lost progress or an asynchronous
resource preparation that status polling can complete. The old observer
incorrectly required job-acceptance readiness in its persistence assertion.

`mission()` remains strict for accepting/running jobs. `assertPersisted()` now
independently requires the actual available idle owner, current scene epoch,
consumed receipt, matching runtime/projection sequence, no active plan/cargo/
dialog/passenger reservation, exact counters/standing and wallet. It cannot
accept an absent/foreign/faulted owner or mismatched runtime progress merely
because a projection happens to match. It accepts completed persistence before
the first ordinary tick without advancing a clock or advertising a new job.

## Shared-mission regression after Tour integration, 1 December

Frozen `3a55e522` (source `90822cd3`) passes the affected classic Courier
observer at `docs/evidence/rust-courier-smoke/1796145420801-17120`. The genuine
unchanged Praha seed, actual orange parcel putdown/pickup/remount, ordinary
delivery/return and F5/menu/fresh/GPU lifecycle all pass. This run's actual
timed spare fractions0.1686842105 and0.3590128755 yield exactly453 Kč; saved
money10,453, Courier count1, earnings453 and existing reputation are preserved,
with Tour/Taxi completion counters still0. Both owned processes exit0.

Eight selected parcel TPV/Eye/overhead, paid, recovery and fresh views were
reviewed. Parcel and payout are visible; coarse-world and close cockpit framing
remain limits. There are237 pickup contacts and damage0.7307695006, so this is
shared-mission/ownership/save evidence, not clean-driving qualification.
Commands cover478.4 simulated seconds in66.527 command-wall seconds (about7.2×)
while other CPU compilation was active; no render-performance or audio claim.
This default no-facade-cache route does not exercise the separately failed
masonry mip pipeline. That failure and its corrected candidate remain separate.
Existing world/GPU readiness waits and exact cold save-clock assertions remain
unchanged. CPU checks replay that actual saved-load DTO and reject wrong
ownership, receipt, sequence, runtime/projection counters, wallet or reservation;
the actual menu/fresh/GPU lifecycle still needs Root's serialized repeat.
