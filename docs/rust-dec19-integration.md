# December 19 Rust city integration

Local Windows preview based on the main changes through eea9ee1b1 plus the traffic port from dc5366c3c. Use the
19 December 13:53:33 UTC Prague survey. Keep earlier data and profiles separate.
This is a city preview. The release and qualification criteria still apply.

## R110 Windows worker scheduling experiment

Keep R108 recommended. During ordinary driving avoid filling both city
slots with optional scenery. Allow a required direct Rapier cook to take
a fresh, separately charged pin alongside one uncancelled, current loading
ticket. Require a second slot, two maximum reservations of headroom and
a whole worker below the current target. Retain the single pending cook,
epoch and completion checks. No change to physical readiness. 116 focused
tests passed, including stale ticket, slot count and memory checks.

Three completed High Wilsonova runs out of four attempts. slots110b
ended at 662 m with contact against car slot 7 and failed the unchanged
distance check. Preserved last state, inputs, trace and failure. Completed
runs used 3/3/4 concurrent cook starts. Median longest step fell from
R109 583 to 306 ms (R108 389). Total held median 1.819 vs 1.898 and
1.675 respectively. Median elapsed 66.519 vs 66.651 and 65.489 s.
Individual longest steps 363/129/306 ms. No sampled mandatory rebuilds
on these runs. Peak sampled CPU 3276 MiB, GPU 1471 MiB. Confirm had
a wanted star. Reviewed overhead, cockpit and chase endpoint captures.

Pobřežní shifted110 completed in 128.091 s, 2.122 s held vs R109
2.332 and R108 4.014. One run each, variable traffic and step counts.
63_67 first sampled loading near (-2018,2981), about 830 m to its
closest boundary. Rebuilding it at step 6884 accounted for most of
the 539 ms worst pause. At 3072 MiB CPU, limited110 completed in
74.712 s with 2871 MiB sampled peak but had zero concurrent cook
starts, 13 mandatory rebuilds and 9.289 s held vs 8.048 and 7.894.
Separate optional pairing from direct admission in further comparisons.
No sampled lamp loss or pedestrian holds on the five completed drives.

Local docs/evidence/r110 includes measurements110.json and costs110.json.
Excluding held frames, normal Wilsonova p95 CPU work 14.17–14.30 ms,
simulation 6.65–6.73 ms, submit 3.58–3.74 ms and street sweep
1.64–1.66 ms. Timers overlap. Submit measures CPU time, not GPU duration.
Frame p95 above 24 ms still misses the 60 Hz target. Windows only.

## R109 Windows experiment

Keep R108 as the recommended preview. On fixed High the initial support
pass discarded three paid worlds with over 5 GiB city CPU headroom. R109
also applies the existing optional expansion retention during cold support
when no room request or scatter is pending and two workers fit below the
pressure limits. The same 49-row cap, worker-sized retention bound and
image retirement apply. This can also run during load support. No new
loads or physics claims. 115 focused tests passed.

All three 960 m Wilsonova drives avoided immediate duplicate builds of
59_65, 62_59 and 63_63 and sampled no mandatory collision rebuild. That
did not translate to a consistent speedup. Other worlds including 63_61
and 63_62 were built again later. Median elapsed 66.651 vs R108 65.489 s,
intervals held 1.898 vs 1.675 s, median worst step 583 vs 389 ms.
R109 individual worst steps 226/583/640 ms, p99 frames 28.12/28.15/27.96
ms, no missing lamp input or pedestrian waits. Peak sampled city CPU
3216/3350/3198 MiB. At 3072 MiB CPU the new retention did not fire.
12 mandatory rebuilds, 75.787 s elapsed, 8.048 s held, worst 1.198 s.
Worker delays near steps 1370–1460 overlapped required 58_65 and 60_65
loads and optional 61_65 and 62_65. Inspect actual jobs before changing
their priority. A wait label can outlast the jobs.

Extended drive via the Wilsonova exit to Pobřežní. Both first attempts
stopped near (-1998,3552). Camera replay shows cars blocking the lane.
Preserved failed assertions in diverge108, diverge109 and impacts109.
A separate controller shifted toward the centre lane and slowed earlier.
Both passed the unchanged endpoint assertion, 1324 m displacement, about
1.55 km on the odometer. One pair, R109 first, High, normal memory.

| Build | Elapsed s | Held s | Worst ms | Physics replacements | Final physics step |
| --- | ---: | ---: | ---: | ---: | ---: |
| R108 | 134.854 | 4.014 | 558 | 2 | 7874 |
| R109 | 127.731 | 2.332 | 549 | 1 | 7568 |

Different step counts and traffic prevent attributing elapsed savings
to retention alone. Both rebuilt 63_67, ended with 253/253 active and
no sampled lamp loss. Reviewed overhead, cockpit and chase views. See
local docs/evidence/r109 for traces, controls, diagnostics and screenshots.
No browser change. Further work needs repeat checks on both routes.

## R108 Windows driving preview

Predict up to eight seconds of car travel, capped at half a tile. Keep
collision input for already scheduled streets within the original ring
or the projected one. The cold private neighbour trial uses a tile
diagonal. Both paths use the existing funded loans and pressure checks.
No new demand, readiness waiver or changed physics radius.

Wilsonova High, about 960 m, matching controller with variable timing.
Compare the three R107 runs below plus confirm107 with ahead108a/b and
confirm108. Confirm ran R108 first. Median elapsed 66.60 to 65.49 s,
held intervals 2.516 to 1.675 s, median worst step 724 to 389 ms.
R108 worst steps 431/389/375 ms. Frame p99 28.05/28.74/27.33 ms,
one frame 102.49 ms. First live step 57.78/38.20/38.47 s. Sampled
city CPU peak 3136/3341/3242 MiB and GPU 1469/1470/1467 MiB.
No missing lamp inputs or pedestrian holds. Reviewed overhead, cockpit
and chase endpoints. All 99 focused tests passed.

60_66 no longer needed a mandatory rebuild. 59_65 still did. In
ahead108b the three additional cold captures (59_65, 62_59, 63_63)
were built again immediately after handoff. Revisit that speculative
cost separately. Worker contention remains.

One High drive each at SOP_CITY_CPU_MIB=3072, R108 then R107. Both
finished with 12 mandatory rebuilds. R108 vs R107 sampled city CPU
2884 vs 2876 MiB, held 7.894 vs 10.466 s, longest 1.041 vs 1.256 s,
elapsed 76.780 vs 75.915 s. No end-to-end win demonstrated at this
cap. Charges do not measure process RSS. Local traces and results in
docs/evidence/r108 and earlier controls in r107. Windows only.

## R107 Windows driving preview

The first outer streets were already prepared privately for late parking.
When the existing two-worker reserve, pressure target and capture budget
allow, include real collision data in that same preparation. Charge its
retained bytes until transfer to the live ticket or expiry. Keep ordinary
publication, cancellation, occupied parking and active collision checks.
The game does not add a demand for a private tile.

### Same Wilsonova drive, 1920 × 1080 High, DX12

| Run | Metres | Drive s | Held s | Worst hold s | Sim s/s | Frame p50 / p95 / p99 / max ms | >50 / >100 ms | CPU / GPU MiB | First live step s |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | --- | ---: |
| rail105a | 960 | 72.85 | 8.13 | 1.25 | .833 | 11.12 / 24.78 / 28.55 / 89.94 | 2 / 0 | 2974 / 1479 | 50.11 |
| rail105b | 961 | 72.64 | 7.29 | 1.50 | .837 | 10.81 / 23.99 / 28.18 / 63.22 | 2 / 0 | 3041 / 1470 | 37.46 |
| early107a | 961 | 66.43 | 2.19 | .73 | .916 | 11.03 / 24.38 / 27.94 / 87.67 | 1 / 0 | 3190 / 1470 | 49.62 |
| early107b | 960 | 67.92 | 3.42 | .90 | .895 | 10.83 / 23.86 / 28.66 / 73.16 | 2 / 0 | 3345 / 1471 | 38.00 |
| reverse107 | 960 | 66.74 | 2.77 | .72 | .911 | 10.69 / 23.80 / 27.58 / 67.27 | 1 / 0 | 3268 / 1469 | 38.79 |
| reverse105 | 961 | 72.39 | 7.59 | 1.20 | .852 | 10.65 / 23.63 / 27.18 / 62.76 | 1 / 0 | 3008 / 1470 | 37.76 |

A and B are first and repeat launches with separate profiles. No OS cache
flush. Reverse pair ran R107 before R105. Same saved start, population
time, weather and steering policy, with variable traffic and input timing.
CPU and GPU are sampled peak charges in the measured driving window.
First live step includes setup and restore. No input latency claim.
The 3-run median held time fell 64% while p99 frame intervals were
similar. Worker cook waits rose from 0.09–0.14 s to 0.59–0.81 s. Peak CPU rose by 304 MiB across
the three driving runs, with no sampled pressure. Neither extra memory
nor the remaining subsecond pauses should be treated as free.

Both first R107 drives reused 16 prebuilt collision inputs (72 MiB).
Scene replacements visible during holds fell from 10–12 to two in all
three runs. 59_65 and 60_66 remain. No placement or police holds and no missing lamp input
samples during measured R107 drives. End counts 387/387, 386/386, 386/386.
All six exited cleanly. The endpoint overhead, driver and third-person
captures showed matching road and light coverage with different vehicles.

Local records in docs/evidence/r107 include measurements107.json, raw
traces, timeline samples and the reverse pair screenshots. Full runtime
logs remain in r2-check. R107 affects Windows. R105 Chrome is unchanged.
Outstanding work includes constrained drives, walk and rail arrivals,
turns, braking, input latency, pursuit and full release qualification.

98 focused native tests passed with SOP_SURVEY_DATA set to R8. Keep
r107-tests.log (missing terrain files) and r107c-tests.log. The isolated
61_64 JSON differs from R8 and was left intact. The new test reads the
complete packaged survey, checks shared collision identity, absence of
a live private ticket and refund on drop. Only test code changed after
building the measured executable. The older 52_55 test uses the matching
local metadata with missing survey payloads restored.

## R106 collision capture on the moving street boundary

A queued tile can be outside the 400 m view when its first build starts.
On rail105b, 60_65 was 492 m from the car and 62_65 was 590 m away.
The car or a simulated vehicle later needed collision there, forcing a
second build while driving. Include collision inputs within one extra
tile on funded driving jobs. No change to demand, Scene admission, job
count or CPU reservations. Low memory still declines optional captures.

| Run | Metres | Elapsed s | Held s | Worst s | Collision s | Cook s | p99 frame ms | Sampled peak CPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| ring106a | 960 | 70.32 | 5.28 | 1.06 | 4.56 | 0.50 | 30.73 | 3051 |
| ring106b | 962 | 70.48 | 6.49 | 1.52 | 5.81 | 0.39 | 27.29 | 3158 |

Same Wilsonova conditions as R105. Sampled Scene rebuilds fell from
12 and 11 to eight each. Seven remaining tiles on each drive came from
the startup parking preparation. More cook time, a slightly worse longest
pause in B and higher CPU peaks than R105 (2974 and 3041 MiB). No pressure
samples, missing lamp input, placement or police holds. Both drives
finished at 386/386 people and 1,624 parked cars with no failed, missing,
pending or stale tiles. Package hashes and clean exits checked.

94 focused native tests passed in r106-tests.log.

## R105 local Windows preview and remaining simulation waits

Run Streets-of-Prague-eea9ee1-R105/play.cmd in the r2-check folder. Keep
R8 and R11 alongside it. See README.txt for saves and diagnostics.
Local preview only. The quick checks used the packaged executable and
launcher options with isolated copies of the reference save.

| Wilsonova High | Metres | Elapsed s | Held s | Worst s | Placement | Collision | Parking | Police | p99 frame ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| light98base | 961 | 96.97 | 31.02 | 2.78 | 19.30 | 7.78 | 2.00 | 1.68 | 26.04 |
| rail105a | 960 | 72.85 | 8.13 | 1.25 | 0 | 7.81 | 0.061 | 0 | 28.55 |
| rail105b | 961 | 72.64 | 7.29 | 1.50 | 0 | 6.91 | 0.023 | 0 | 28.18 |

Same 1920 x 1080 DX12 route, fixed starting population time, real Rapier
and audio. Count interactive held-frame intervals between drive start and
final driving step. The game redraws during a hold, so frame times alone
hide the longest pauses. Overall p99 frame intervals were 2.1 to 2.5 ms
higher on R105, which spends less time redrawing a held simulation. Both runs ended 387/387 after 16 and 22 deferred
choices. 1,624 parked cars including 10 and 4 active. No sampled light
loss, failed or missing tiles, stale results or pending jobs at exit.
Both patrols were present during the drive. Neither run reached a star
or dispatched an ambulance. The R104 one-star regression remains open.
These runs do not establish isolated speedups for rail or guided tours.

The rail preparation pass now checks current and next contact bodies first.
An empty local cohort without a passenger can wait for graphics while play
continues. Retain the device, CPU assets and picture checks for selected
bodies and riders. Existing picture paths skip unavailable GPU assets.
Keep owned cars, selected wheels and standing trees strict where missing
models could hide hazards. No cross-scene picture reuse.

An unpublished tour start with no floor drops the offer and finishes the
same step. Keep group release, corners and current members protected.
Manual tram door alighters belong to a real passenger operation. Retain
that gate. Do not remove waits for a sealed refuse truck, patient, fire
dispatch, active furniture or building collision. Neither drive measured
a hold from those consumers. Live vehicle footprints still account for
89/94 and 104/104 sampled missing tile observations on collision holds.
The other five overlapped rail or air support. Preserve genuine contacts.

12 tour tests and 93 native tests passed, including a real-car parking
conflict before IDs, rail admission and the medical corridor. Checksums
verified. Keep the older Újezd sign failure recorded under R103. Longer
checks include live worker replacement, late GPU upload and device recovery,
medical dispatch, save/replay divergence and pursuit under streaming load.

Chrome 159 R105 passed the Rust WebGPU traffic tests on 52_61 and 52_62
separately. Each authenticated the December file hash, submitted graphics,
moved the walker and advanced Rapier with static colliders. Peak sampled
WASM linear memory was 499,580,928 and 501,809,152 bytes. Charged CPU
was 601,177,672 and 614,822,392 bytes at settle. The 300 MiB CPU case
refused a 368 MiB worker before launch. Both packaged launcher checks
passed. The traffic view can have gaps outside its one home tile.
No browser drive or browser performance parity is implied.

## R104 ambient patrol and physical support

Two R103 drives recorded sealed patrol birth geometry pending. R104 skips
unpublished patrols on missing ground, unavailable candidate streets or
blocked birth clearance. Retry on the existing two-second timer. Unknown
observation rays count as obstructed. Active police, shots, physical cars,
arrests and direct action checks retain strict support. Missing route
receipts can use ordinary no-route steering and replan. No change to
shared emergency pathfinding limits. Timing and random choices may diverge.

| Run | Metres | Elapsed s | Held s | Worst s | Placement | Collision | Parking | Police |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| patrol104a | 960 | 74.67 | 9.90 | 1.76 | 0 | 9.41 | 0.041 | 0 |
| patrol104b | 961 | 76.24 | 9.11 | 1.32 | 0 | 8.75 | 0.023 | 0 |

Regression relative to park103a/b. Both reached one star while both R103
drives stayed at zero. Both recovered patrol presence after a gap, ended
386/386 and 1,624 parked, no missing light samples or police faults. All
125 and 140 sampled missing tile observations on collision holds matched
a real vehicle support footprint, including 11 and 3 overlapping rail or
air support. Counts can repeat a step. Keep those physical requirements.
A future handoff needs to preserve vehicle motion and approaching contacts.

81 tests passed including dispatch, shot resume, patrol transfer and
obstructed sight. The first run lacked a fire route fixture. Retain
r104-tests.log and r104b-tests.log. Restored only missing local fixtures
from the same index and checked hashes. Package checksums passed.

## R103 late parking and requester tracing

Keep startup, retirement and accepted picture readiness strict. A live
addition can now wait for a worker or publication capacity while play
continues. Recheck current vehicle, player, responders, destinations, taxi
and loose bodies before assigning IDs. Skip occupied spaces at half the car
length plus 3 m. Discard out-of-view or stale work. Replacements still
require an authenticated ticket and old worker completions lose authority.
Late cars and identity order can vary with loading.

| Run | Metres | Elapsed s | Held s | Worst s | Placement | Collision | Parking | Police |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| park103a | 962 | 71.94 | 6.87 | 1.21 | 0 | 4.30 | 0.045 | 2.13 |
| park103b | 962 | 72.99 | 8.14 | 1.21 | 0 | 6.72 | 0.048 | 0.94 |

Same Wilsonova protocol as R102. Both exited 0 with 1,624 registered cars,
387/387 pedestrians, no sampled lamp input loss and no parking error.
Police time shifted upward on the first run. Observed holds were patrol
birth clearance. 79 and 90 missing tile samples during unattributed
collision waits matched Scene body or step requirements, plus one Hatch
sample in A. Some active simulated vehicles remain hundreds of metres away.
Do not drop support by distance. Further attribution and live occupied-slot
and replacement tests remain open.

58 tests passed including December medical retirement and parking radius.
One legacy physics test stopped before its assertions with the same Újezd
traffic-sign art mismatch as R46. See r103-tests.log. Package hashes checked.
No long qualification or save parity claim.

## R101–102 resident ambient placement and ambulance holds

Only far maintenance tries alternatives against the available grid. Unloaded
cells are solid. A failed support or appearance check abandons the tentative
choice until another pass. Existing actors keep their identities. Constructor
placement, physical interactions and player support still require readiness.
Availability can change RNG consumption, density and actor order. No replay
equivalence claim. The earlier opt-in cache experiments are parked.

In mixed100breuse the pending patient's slot 1232 generation 3 moved during
maintenance just before the ambulance stalled. Protect dispatched and queued
patients by full ID. During a held medical prefix keep already validated
service pages required until the next retry rechecks them. Release on
completion or cancellation. Keep mixed100breuse and the initial failed
wrapper-size test in r102-tests.log. Streaming now pays for the page set.
51 focused tests passed in r102b-tests.log. The additional service fixture
uses the observed corridor through 59_67 under forced retirement.

Wilsonova High, same December survey and seed, about 960 m. Seconds from
drive start through the final driving step, grouping holds across consumers.

| Run | Elapsed | Held | Longest | Placement | Collision | Parking | Police |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| light98base | 96.97 | 31.02 | 2.78 | 19.30 | 7.78 | 2.00 | 1.68 |
| ambient101a | 77.25 | 12.23 | 2.76 | 0 | 8.17 | 3.77 | 0.01 |
| ambient102a | 77.08 | 12.46 | 2.80 | 0 | 8.24 | 2.54 | 1.41 |
| ambient102b | 75.61 | 11.61 | 1.20 | 0 | 7.14 | 2.38 | 1.78 |

Both R102 drives exited cleanly. They deferred 14 and 19 choices and
finished at 386/386 and 387/387. No missing lamp input samples. Neither
dispatched an ambulance. Keep live incident replay open. The local play.cmd
requires the sibling R8 and R11 assets, with a separate profile.

## R100 retired CPU preparation and unchanged simulation steps

pair99reuse upgraded 64_65, 64_66 and 65_65 during/after the first
762 m retry. Their original tickets bypassed ordinary retirement.
R100 lets the existing opt-in people bank retain a clean, CPU-only
preparation on non-Scene upgrade with separate credit, while keeping
the current live tile on the normal publication path. No larger bank.
Nine replacement tests, 41 native tests and three analysis tests passed.

pair100reuse and pair100breuse reused four and five such preparations.
On the first drive all four tiles on the second 762 m request were reused
(35 ms vs 1425 ms initially). That included ordinary retirements. The
new handoff specifically recovered 64_66 ticket 179 as 195. The repeat
still had a 1.44 s request on the same street. Drives took 94.323 and
98.579 s. mixed100reuse took 91.468 s with 24.206 s held but did not
reuse any of the three upgrade returns. No overall speedup established.

The separate longestUnchanged metric uses first and last observed time
on one physics step including unheld redraws between holds. On mixed100reuse
step 2392 a 1126 ms crowd hold and 972 ms parking hold with intervening
redraws left the simulation unchanged for at least 2181 ms. Retain the
existing contiguous waits and their original attribution.

Do not recommend the R100 mixed trial. mixed100breuse failed the 90 s
driver deadline after step 3093. The simulation stayed at 3095 waiting
on actual_medical_source_prefix. Ticket generations cycled on tile 59_67
at the edge of the view. Preserve timeline.jsonl, run.log and last.json.
Stop cache tuning and address ambient waits directly.

## R99 Wilsonova paired work and repeat costs

R98 step 2393 needed 60_61 and 61_61, then 59_60 and 60_60. The last
two had just been evicted at the first request, despite having no GPU
owners and an invoice of 75,258,245 and 30,721,213 CPU bytes. Reloads
started 1.32 and 2.26 s later. Reusing the existing R55 driving floors
option alone still did not improve the trip. The original trace did not
record the exact cause of serialization.

SOP_LATE_FLOOR_PAIR=1 allows a second ordinary full terrain job to
join a still running first CPU-only job on a later frame of the same
driving scatter if an external slot is now free. No new demand.
Require the same current tickets, active region, no cancellation, no
capture, no dynamic country, no optional worker or active upgrade and
no pressure. Pay the full second worker and preserve two full physics
loans of headroom. Keep the completion handle for ordered enqueue.
Neither ticket can publish without the usual normal result checks.
The private target uses its existing path. Off by default.

40 focused release tests passed (r99-tests.log), including one byte
short, exact fit, GPU promotion, stale first, faster second enqueue
ordering, and the actual police restore. In pair99repeat, 58_61 ticket
192 dispatched with one external job. 44 ms later, ticket 195 for 58_62
joined. Their worker intervals were 258 and 244 ms. Both results were
accepted, in order, 29 ms apart. This overlap was rare.

High 1080p real-time with audio, from merge to braking. Same driver and
station restore with different live traffic and different retry choices.
Only floor99live uses the older R55 switch. pair99reuse adds the existing
12-slot reuse bank. mixed99reuse adds private placement, swept interest,
private pose hints and adaptive page capacity to that configuration.

| Run | Drive s | Held s | People s | Worst hold s | Frame p99 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| light98base | 96.969 | 31.015 | 18.847 | 2.780 | 26.04 |
| floor99live | 100.076 | 31.880 | 21.642 | 2.742 | 27.70 |
| pair99live | 99.150 | 33.125 | 22.833 | 1.939 | 25.47 |
| pair99repeat | 105.500 | 35.414 | 24.557 | 2.540 | 25.56 |
| pair99reuse | 91.971 | 25.751 | 15.420 | 2.241 | 25.48 |
| mixed99reuse | 91.284 | 25.946 | 11.984 | 1.750 | 26.58 |
| mixed99breuse | 97.870 | 28.729 | 17.128 | 1.513 | 27.25 |

Local count99.cjs matches accepted tickets to scatter job timestamps in
the driving window, then unions overlapping worker intervals. On R98,
5.113 of 17.996 s of these jobs covered only repeated pages. On
pair99repeat, 10.784 of 23.302 s covered only repeats. With the bank,
pair99reuse had 15 reuse hits in 48 such jobs and 1.396 of 14.500 s
covered only repeats. Worker time is distinct from blocked time.
The 762 m retry in pair99reuse asked twice for 64_65, 64_66, 65_65
and 65_66. Only the last tile had a returned preparation. Investigate
retirement and eligibility before increasing capacity.

Both mixed drives settled with zero pending, missing or failed pages.
The profiler reported 3606 MiB peak sampled CPU and 1217/1215 MiB GPU.
There were 4/13 stale results and 32/47 private preparations during
the full runs. Of those, 22/28 had later public jobs on the same tile.
Check that cost against future journeys and actor order before any
default change. Both mixed drives kept input and glows in 2917 combined
driving samples. No repeatable total journey improvement established.

Local R99 Try-support.cmd selects the mixed settings with High. The
driver ran the packaged executable with separate test profiles, fixed
population time, DX12 immediate and diagnostics. The launcher keeps
normal menu input and its own R99 profile. Seven hashes verified.
R98 Chrome remains unchanged.

## R94–98 shared terrain lookup and lighting regression check

R94 replay diagnosis (rng94.cjs). At step 941 all three R93 runs started
the crowd at draw 319624. At 942 the baseline and reuse started at
319887, the repeat at 319886. Each consumed 262 crowd draws at 942.
The offset lasted through 944. At 945 all three started at 320675.
The first value differed because the streams shifted by one draw outside
the crowd update. The caller remains unknown. Parking at 942 is a lead only.

Seven December pages in order (61_66, 64_65, 64_66, 65_65, 65_66,
59_61, 62_66) with R11 landmark and furniture inputs. Temporary timers
in profile94–96 showed 2.321 s building the full world out of 3.540 s
in one run, and 1.431 s for ground in a separate run. Timers removed.
R97 stores ordered triangle indices in contiguous 4 m cells when the
rectangle fits 16,384 cells and has at least one reference per cell on
average. Other inputs use the ordered tree. Preserve edge ties, triangle
order, step cells and reference caps. Check extreme area multiplication,
bill construction passes and count retained array capacity. Only sparse
trees pay the additional tree node allowance in the source sampler.

Uninstrumented release examples with --queries-only --upgrade, three
pairs in new/old, old/new, new/old order. Local old97[a-c] and new97[a-c].

| Seven page totals | Previous median | New median |
| --- | ---: | ---: |
| Full build ms | 3352 | 3289 |
| Placement ms | 892 | 853 |
| Upgrade ms | 4325 | 4269 |
| Full world retained bytes | 63942681 | 60478045 |
| Placement retained bytes | 56902761 | 53438125 |

All seven comparisons passed without fallback in each run. Historical
capture topology fixture expects 2879/28 kept/lost for 52_61, but both
1e453832f and R97 see 1317/0 (t97-old.log and t97-kit.log). Preserve
the original assertion. t98-cells.log reused an old binary and ran zero
tests. Exclude it from results.

R98 real Chrome WASM traffic probes dense-traffic98 and dense-neighbor98
each reached one coarse and one collision page with zero missing required
pages. CPU charges 612009972 and 612277286 bytes, maximum sampled WASM
memory 499384320 and 538181632 bytes respectively. dense-low98 passed
the 300 MiB CPU / 128 MiB GPU refusal. Both browser launcher preflights
and 29 file hashes passed. Distant traffic scenery remains incomplete.

Rebuilt release tests (t98-rebuilt.log) passed both cases, including
an independent comparison of every ordered triangle list and total
reference count on the seven timing pages and four capture fixture pages,
plus edge ties, empty buckets, negative coordinates and overflow.

Windows light98base High, audio, 1080p, ordinary flags. Verified all five
listed package hashes. Wilsonova 960.61 m in 96.969 s. From merge to
brake 31.015 s held including 18.847 s in placement vs 31.375 and
20.106 s in light92base. One run cannot establish a route speedup.
Frame p95/p99 22.92/26.04 ms despite a 2780 ms simulation hold at step
2393. Two consecutive retry windows there took 1446 and 1326 ms
(59_60/60_60/58_61 then 60_61/61_61). All 1441 driving samples had
lamp input and glows, including 246 crowd, 27 parking and 18 air waits.
No failed or missing pages at finish. Keep R8 and R11 alongside both
R98 previews. Run play.cmd for ordinary native play.

## R92–93 mounted riders and Wilsonova replays

lane88reuse failed inside the external cycle contact callback with a
missing full ID. The last observed mounted rider was distant. The old
host filtered by predicted proximity before solving. R92 reserves the
existing bounded request list for all mounted Traffic and loose riders
except the player's vehicle. It no longer scans peers for every rider.
This does not create speculative actors, draw RNG or query ground.
Actual falls still require matching IDs, appearance, bag, owner,
capacity and the live support query. The 1024 request ceiling and bag
and crowd limits still apply. Watch for capacity holds in dense cohorts.

53 release tests passed (r92-tests.log). A new test uses slot 85,
generation 1 and the logged coordinates, proves preflight succeeds,
rejects the player and checks that cancellation restores capacity.
The exact failed collision has not been reconstructed.

| R92 live High | Metres | Drive s | Held s | People s | p99 ms | Peak CPU / GPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| light92reuse | 962.59 | 97.285 | 28.343 | 17.766 | 27.22 | 3629 / 1229 |
| light92base | 959.67 | 98.027 | 31.375 | 20.106 | 26.78 | 3600 / 1215 |

No observed rider wait, refusal or missing lamp input across 541
crowd-wait samples. Both finished past step 3856 with no required pages
missing. Reuse had 29 hits but the longest hold still took 3.082 s.
At step 3043 the 762 m retry on 2687053835>4949262951>0 needed four
missing tiles. Without fresh side measurements, the complete edge must
be sampled at roughly 3 m intervals. The selected station alone cannot
supply indoor and lateral clearance. An offline cache replay (sim93.cjs)
on light92reuse found only two more potential hits for a doubled bank.
Keep the bounded 384 MiB experiment opt-in. Six local R92 file hashes
verified. Normal play.cmd uses the existing sibling banks.

All three scripted R93 runs completed the same 4314 steps with the
park65high input SHA256 48b00280e55927b02572241f5b73ce61d4212992a5e5041a59d723c344530964.
All failed the original distance gate. tape93base and tape93reuse ended
at the same car coordinates 860.61 m from the merge. At step 2929 actor
1240 generation 2 had identical selected edge 21634088>10557452667>0,
station and draws, with graph revisions 180 vs 181. The first sampled
pose difference at 2940 was this person walking in opposite directions.
The first crowd update difference was step 3508, the first different
scatter choice 3580. tape93repeat, a second uncached run, ended at
403.78 m. Already at step 942 the same actor list had a different draw
stream (one draw offset, equal crowd counts, revisions 61 vs 57).
First pose difference at step 960, first scatter difference at 1407.
No causal claim or replay speedup. Local logs and comparison scripts
audit88.cjs, cursor93.cjs and pose93.cjs are retained.

## R90–91 night lighting across simulation holds

The user observed streetlights going dark at stalls. Before each extraction
the native host cleared the frame input even though the simulation hold
kept the last complete GPU light bank and skipped the next lamp upload.
R90 invalidates on GPU adoption instead and keeps the accepted same-epoch
view through authenticated holds. Quality invalidation and ordinary
rebuilds still clear the input. No change to simulation readiness.

Live High 1080p with sound, ordinary flags, isolated station restore.
The probe samples Status and Input responses, not every rendered frame.

| Driving samples missing lighting input | light90base | light90fixed |
| --- | ---: | ---: |
| Crowd placement | 416/416 | 0/399 |
| Police air surface or picture | 19/19 | 0/11 |
| Parking | 0/87 | 0/38 |
| No consumer wait | 0/1137 | 0/1142 |

32 vs 30 distinct crowd wait steps. Both drives completed. 962.26 m in
105.582 s vs 959.78 m in 108.690 s. Held 37.760 vs 39.952 s with 25.550
vs 30.225 s overlapping crowd waits. No stall reduction claimed. The
separate shots91fixed night capture at step 435 retained 122 glows before
and after capture in the same placement wait. Reviewed wait1.png, eye.png
and overhead.png. The station service ramp still has rough terrain.

r90-tests.log had 54 passes and seven asset failures. With R11 model
assets r90-kit-tests.log had 59 passes. The two unchanged Újezd outage
fixtures still fail at TileSources::fetch on missing production sign art.
R90 play.cmd uses sibling assets and ordinary settings.

## R88–89 Wilsonova controls and cyclist failure

lane88base completed 962.65 m in 99.844 s, 32.272 s held, 19.536 s
overlapping pedestrian waits. lane88reuse stopped at step 3856 after
20 hits. The control client reported a timeout. The native process
reported a fatal cycle ejection preflight failure for slot 85 generation 1
with no matching rider request. The last client snapshot showed the
mounted bike at (-2139.49, 2922.28), about 417 m from the car. This does
not identify the exact contact or establish that reuse caused it.
No performance score for this run. Both controls themselves first
differ in crowd updates at step 407.

tape89base, tape89reuse, tape89bbase replayed the same 1062 fixed steps
on High with one interaction, reverse, merge, drive and braking. All
boarded and reached the same endpoint 160.12 m from the merge.
The reuse run hit after step 94 (24,188,771 charged bytes). Exact match
across 2957 scatter choices, 1062 update records and 44 floor snapshots
after removing only asynchronous revision from the logged fields.
The local audit88.cjs checks the entire ordered record prefix. The
fixed replay stops well before the fatal contact. Keep reuse off.

## R87 browser optional scenery trial (withdrawn)

Chrome WebGPU on the December map, traffic and Rapier. The trial
allowed optional camera pages to use the existing GeneratedWithin
recipe with 4 MiB reserved for frame work and no Scene borrowing.
Both 52_61 and 52_62 passed the tile hash, GPU home, collision and
movement checks. A 300 MiB cap still refused the 368 MiB boot worker
before tile loading. See dense-traffic87, dense-neighbor87 and dense-low87.

Across 20 one-second samples the viewer requested up to nine pages
but never showed more than one coarse page at a sample. Stale results
rose from zero to three and two respectively. Peak sampled WASM linear
memory rose from 509673472 to 567214080 bytes and from 525664256 to
552927232. This differs from charged CPU bytes. Final CPU headroom on
52_61 was 200593664 bytes against a 184549376 byte traffic ground job.
The snapshots do not establish which request caused each retirement.
Withdrew the trial. Preserve gameplay priority and trace the retiring
owner before another scenery admission change. R81 remains the Chrome
preview.

## R85–86 Wilsonova and retired CPU pages

Two ordinary runs (standard85 and standard85b) turned back near
(-2080, 2852) with damage after 431 m. The lane85 driver shifts the
target toward the road centre locally. No game steering was changed.
All comparisons below use that adjusted driver with High and live audio.
Times cover the merge through braking. People time overlaps holds.

| Run | Distance m | Seconds | Held s | People s | p99 ms | Worst hold s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| lane85base | 962 | 99.601 | 33.097 | 17.747 | 26.90 | 1.816 |
| lane85floors | 960 | 94.384 | 27.933 | 15.592 | 28.52 | 1.822 |
| lane86returns | 962 | 85.078 | 20.503 | 9.744 | 26.80 | 1.245 |

lane85returns stopped short at 659 m with 13 hits and a reversed
heading. It failed the distance check and is excluded from timed finishes.
R86 reclaims obsolete origin records after unfenced eviction or replacement
when the table fills. Exact ticket identity remains mandatory. This is
independent of the failed drive. No evidence that this short route filled
the table. The turnover test spans twice the table capacity and holds a
second live ticket throughout. All 45 focused native tests passed.

R86 had 15 reuse hits, 0 frames above 50 ms, 3629 MiB peak reported CPU,
1216 MiB GPU and no outstanding missing pages at finish. Frame times
exclude real simulation holds. Different traffic and retry timing can
change the result. Keep SOP_REUSE_PEOPLE_TILES opt-in until repeated
controls and gameplay checks. Local Try-reuse.cmd selects High and this
flag. The 12-slot, 45-second, same-cache cost and eviction checks remain.

## R82 and R83 driving handoff

At fence81on step 2270 the Rapier demand gained 58_62 and 58_63.
The first intersected a private page. The refresh path dropped all 17
private pages at 07:05:48.385 UTC, including 61_66. That tile later
took 860 ms in the full worker. Ten other recordings without a bulk
clear show why a single repeat cannot verify this branch.

R82 retires the captured page and its navigation ticket and returns
the loan. The active physics demand still owns the public build. Other
published pages must pass fence refresh. Missing physics or a fence
failure still clears the trial. Queued work has its original publication
checks. The regression test passes the 17 recorded tile IDs to the
retirement loop with the two new capture IDs. Only 58_62 retires, and
a second call has no effect. All 43 focused native release tests passed.

capture82on (road79.mjs, live fixed High, all adaptive trial flags) did
not hit a private capture. 962.79 m in 94.325 s. 8228 drive frames,
p50/95/99 9.73/24.70/29.20 ms, worst 60.15 ms, three over 50, zero over
100. Held 25.610 s, 13.284 s overlapping people. Worst hold 1.490 s.
CPU/GPU peaks 3655/1214 MiB. No failed, pending or required missing
pages at the end. No speedup can be attributed to selective retirement.

At step 2241 tile 63_64 took 788 ms on the full path. The projected car
box cleared it by 471 m although the player was only two tile indices
away. R83 extends SOP_SWEPT_PEOPLE to the second ring using the same
whole-tile distance from the camera, car and three-second prediction,
the 40 m extra margin and existing consumer checks. First ring stays
excluded. Both trials remain disabled in normal play.

range83on completed 961.22 m in 106.229 s with 9697 drive frames,
p50/95/99 7.66/24.54/28.77 ms, worst 48.90 ms. No second-ring
candidate was logged. 63_64 was selected from three tiles away and
retired after collision joined. Held 33.012 s including 20.451 s
overlapping people, worst 2.024 s. Peak sampled CPU/GPU charges
3655/1226 MiB. No failed, pending or required missing pages at end.

## R84 private builder failure

range83on ticket 212 on 66_64 could not answer a tree overhead-room
query. A full worker completed ticket 213 but the private rejection
also removed 16 unrelated paid pages. Later waits at steps 2890 and
3138 overlap repeated jobs for 64_65, 65_65 and 65_66. These overlaps
do not establish time saved. Keep the tree rejection evidence.

R84 records the failed tile as public-only for this relocation,
returns its unpublished reservation and makes the ordinary request
eligible immediately. It never uses incomplete tree or furniture data.
The list is bounded to eight candidate IDs, charged in Trial and reset
with the target. Stale ownership, pressure, publication failure and
invalid fence history retain the existing fallback. The focused test
covers the rejected ID, unrelated queue entry, repeat and capacity.

All 44 focused native release tests passed, including the capture IDs,
second-ring prediction and blocked retry. R84 checksums verified.
local84on completed 962.20 m in 106.310 s. Of 9745 drive frames, two
exceeded 50 ms and none exceeded 100. p50/95/99 7.68/24.11/28.32 ms,
worst 70.22. Held 33.678 s, 17.508 s overlapping people. Worst hold
2.166 s at step 2478. 25 private pages and 11 retirements with public
owners (50,436,805 bytes of private data). Peak sampled CPU/GPU charges
3655/1224 MiB. No failed, pending or required missing pages at end.
No private capture, second-ring hit or rejected private worker in this
drive. The tests cover the decisions. Live fallback and actor parity
are still open. Keep the switches off. Investigate the repeated 295 m
edge at steps 2332 and 2487. Tile 64_65 consumed 36,407,979 bytes each
on tickets 181, 209 and 221. The third dispatch was outside the
constructor, so suppressing the first two is not automatically a win.

## R80 and R81 fence checks and live vehicle support

phase80on enabled SOP_NATIVE_CPU_SPANS=1 on R79 and disabled per-person
trace output. The 4045 crowd_step spans totaled 10.34 s. For updates
3001–3500 the mean was 5.08 ms, p95 15.2 ms and worst 26.2 ms.
CPU span logging adds overhead. Its three slow intervals are insufficient
to explain every R79 outlier. The drive stopped near the destination at
(-1985.89,3368.22) on step 4045. actual_ridden_vehicle_support persisted
until the 90 s harness deadline despite zero missing pages and no pending
jobs at the last sample. The process required termination after shutdown
timed out. Keep phase80on/last.json, run.log and timeline.jsonl. No final
trace was written. This evidence does not tell which vehicle failed.
R81 adds finite_vehicle_support to diagnostic status beside the existing
CPU-only field and reports chassis, rider_level or transform with the
vehicle and requested region at most once per five seconds per thread.
No change to the admission checks.

Standing previously scanned every section even on distant pages. Keep
the exact f32 endpoint extrema per bank (16 bytes in the existing
size_of charge) and reject only beyond the most permissive hedge reach.
Section order, exact distance, elevation and fall checks remain intact.
Native private queries also reuse the slot in hand while retaining public
owner priority. Shared release mapped_fences tests passed 13 with 2
ignored Újezd data tests. The new comparison covers 4032 scalar cases
including published falls and hedge margins plus an empty bank.

R81 fixed High, same live adaptive settings and road79.mjs as road79bon.
fence81on completed 960.18 m in 99.711 s. 9132 drive frames, p50/95/99
7.81/24.01/27.75 ms and worst 116.81 ms. Two over 50 and one over 100
versus 160 and 67 in road79bon. The worst followed 93.55 ms of stream
installation. Advancing frames ending at steps 321–3960 spent 14.845 s
in simulation versus 27.511 s in road79bon, both covering 3640 steps.
The car took 3.633 s longer and held 30.806 s including 18.179 s overlapping
people. Worst hold 2.137 s. No end-to-end win claimed. Zero failed,
missing or pending pages at end. Peak sampled CPU/GPU charges 3655/1215 MiB.

phase81on repeated the instrumented run, 959.27 m in 98.575 s. Across
4276 crowd_step spans the mean fell from 2.55 to 1.06 ms. Updates
3001–3500 averaged 1.34 ms, p95 3.04 ms and worst 4.35 ms. The two
runs differ in support demand and completion. Neither R81 run repeated
the vehicle timeout. Leave it open. The instrumented drive had one
698.10 ms interval at frame 3218. Frame 3217 charged 684.76 ms to city
picture but the paint_city span itself reported 143 microseconds and
the next paint_people close appeared 685 ms later. Logging or scheduling
delay is possible. Keep this outlier in the evidence. Instrumented runs
use phase80.mjs and phases81.cjs. Keep adaptive retention opt-in.

R81 WASM in Chrome 159.0.8154.110, dense-traffic81 and dense-neighbor81,
each with traffic and Rapier. 52_61 reached frame 1289 with 1296 steps
and ten static colliders. 52_62 reached frame 1287 with 1301 steps and
eleven colliders. Both moved with zero failed pages. Sampled peaks
CPU 757667550/757888886 B, GPU 536372954/536793446 B, WASM linear
509673472/525664256 B. dense-low81 passed refusal before fetch at 300 MiB.
Both local R81 Chrome launchers reached frame 32 with ten static colliders.
Single resident traffic page per test. Contiguous coverage remains open.

## R79 live Wilsonova input

Local R79 Windows preview with R8/R11 content. road79.mjs uses the game
lock, a fresh copy of the station save, High at 1920×1080 with immediate
DX12 presentation and normal mixer. No scripted Step commands. Send
continuous controls through Input and sample Status for pursuit roughly
every 12 physics steps. The engine advances itself at its normal rate.
Input is refreshed during holds. The existing opt-in live resume profiler
keeps only throttle, steering and handbrake across pad polling while
driving for under 750 ms. Clear on focus loss or input reset. No new
input path is enabled for ordinary launches. The test still incurs
local status calls and diagnostic logging.

Keep realtime79off (R78 pad polling cleared inputs before movement)
and live79off (boarding rejected during city preparation). road79.mjs
retries just that preparation error at most 100 times, 100 ms apart.
Use the R78 flags with SOP_ADAPTIVE_PEOPLE=0/1 and no other changes.
Local scripts and receipts are in r2-check. window79.mjs joins the
existing parking breakdown to physics steps after merging through the
final brake. prefix79.mjs ends at the first car sample with y ≥ 2790.
The startup span array reached 4096 on the control. Use frame and
placement records for these figures, not a reconstruction of every
worker from startup spans.

road79off completed 959.88 m in 104.346 s. 9048 drive frames, p50/95/99
7.16/27.61/39.41 ms, worst 86.65 ms, 15 over 50 and zero over 100.
Fixed steps were held 36.807 s, including 23.028 s overlapping people
requests. Step 2072 remained held across 331 frames for 2.349 s. A
retry for the pedestrian search overlapped 60_67, 61_66 and 61_67.
road79on failed the distance check at 452.59 m. The car took more
damage and stopped. No cause established. Do not compare full times.

road79bon completed 959.55 m in 96.078 s. 6755 drive frames, p50/95/99
10.68/30.62/99.95 ms, worst 272.65 ms, 160 over 50 and 67 over 100.
Held 23.249 s including 7.366 s overlapping people. Worst hold 1.502 s.
The redraws immediately preceding the 67 slow intervals spent 8407 ms in
simulation out of 9037 ms of redraw work. Investigate individual fixed
steps around 2414–2441. Only 14 of 68 slow intervals across the whole
interactive log overlapped logged scatter choices by wall timestamp.
Do not assign all simulation cost to relocation. Both full drives ended
with zero failed, pending or required missing pages.

The opening stretch to y ≥ 2790 took 31.416/30.321/27.917 s in run
order with 2.660/2.524/0.158 s overlapping people. The spread between
adaptive drives and different step counts preclude a stable speedup
claim. Leave all experimental cache settings disabled by default.

## R76–78 driving and pedestrian support

Fixed High Wilsonova, station restore and adaptive steering in fixed76.mjs.
All runs use private placement, parking decode, initial streets, wait for
scene and parking retry. Each row adds one switch to the previous trial.
Defaults unchanged. Times in seconds. People is the duration of held
intervals overlapping pedestrian work, not a causal attribution.

| Run | Drive | Held | People | p95 ms | Retired with public owner |
| --- | ---: | ---: | ---: | ---: | ---: |
| swept76off | 96.141 | 59.534 | 29.175 | 90.06 | 8/14 |
| swept76on | 82.606 | 42.805 | 16.237 | 98.47 | 15/21 |
| swept76bon | 93.407 | 50.606 | 19.572 | 95.73 | 17/22 |
| swept76boff | 82.793 | 49.598 | 23.370 | 90.56 | 6/9 |
| poses77off | 84.725 | 44.821 | 16.690 | 96.84 | 18/23 |
| poses77on | 92.598 | 51.941 | 24.630 | 94.80 | 7/15 |
| adaptive78off | 101.032 | 59.343 | 32.415 | 91.01 | 7/13 |
| adaptive78on | 105.648 | 51.249 | 18.319 | 107.66 | 20/42 |

SOP_SWEPT_PEOPLE=1 lets third-ring driving requests use private floors
when the entire tile clears the eye, car and three-second prediction
by at least the larger of street range and 400 m plus another 40 m.
In R76 the first actor difference was step 621, sample difference 630
and choice difference 652. The car traces first diverged at 2418 and
1830. Both pairs reduced people overlap but frame p95 rose in both.

SOP_PRIVATE_POSES=1 skips optional stationary CPU pose hints strictly
inside an already paid remote private page. Public owners, boundary
footprints and separate physics demands retain their priority. The first
pose difference in R77 occurred at step 1500. There were 29 ordinary
constructor dispatches without capture while eight private slots were in
use versus nine in the control. This count includes unrelated work.

SOP_ADAPTIVE_PEOPLE=1 allows slots nine through 24 only if another
full worker fits within cache credit and the live memory target after
reservations. The pool size, pressure handling, promotion and total page
limits still apply. The private page table is charged at its new size.

The R78 pair completed 961/959 m with no failed or missing pages at the
end. Peak slots 8/21. Charged CPU 3655/3600 MiB and GPU 1214/1214 MiB.
Longest hold 3363/2058 ms. Full accepted results 97/64. First sampled
pose difference step 1500, car 1830, actors 1963 and choices 1977.
Interactive frame intervals over 150 ms increased from 18 to 101.
The p99 interval increased from 141 to 271 ms. Keep Try-adaptive.cmd
experimental. Reconcile elapsed time outside recorded redraw work
before attributing the slowdown to a particular system. No reverse
repeat for this slower trial.

The driver sends 12 steps per steering decision. In 17/18 and 85/101
intervals over 150 ms, physics advanced at least ten steps between
successive recorded frames. The slow intervals accumulated 210/1109
steps. These are scripted throughput measurements. Repeat with
unbatched input before extrapolating to player-visible frame pacing.

All 42 focused release tests passed with December survey data, including
placement, priority, worker pool, parking window and ground spacing.

### R78 browser neighbor

The neighbor mode of scripts/rust-browser-dense.mjs exercises 52_62
as home with traffic and Rapier. The first coordinates put the walker
south of the intended tile. dense-neighbor78 fetched the right bytes
but failed the residency check. Keep that failure. With latitude
50.08210, SOP_DENSE_SETTLE=1 and R45 WASM, dense-neighbor78b passed
in Chrome 159.0.8154.110. Verified SHA-256, movement, 1334 frames,
1342 physics steps, 11 static colliders and no failed pages. The
resident tile held 28,245,095 CPU and 10,299,468 GPU bytes. Sampled
peaks were 817,889,268 of 817,889,268 CPU bytes including reservations,
536,793,446 of 582,657,628 GPU bytes including external charges, and
551,026,688 WASM linear bytes. This tests one resident traffic tile.
The constrained police route from 52_61 and continuous scenery remain open.

## R74 native render target sizing

Use R74 play.cmd with the existing R8 and R11 sibling assets. Try-retry.cmd
also opts into the R72 streaming experiments. Keep the 19 December survey.
All five package entries matched SHA256SUMS.txt. No changes to profiles,
survey or browser sizing.

A 2560 by 1440 4x HDR buffer alone requests 206438400 bytes, exceeding
the 128 MiB ceiling (stress72on). The native resolution policy now finds
the largest integer long edge whose HDR, mirror and post targets all fit
their per-target ceilings. Actual allocation still requires the complete
cache reservation. Preserve the physical viewport, camera aspect, UI,
input and sample choice. Keep explicit DPR exact. Startup, resize and
quality preset requests use the same calculation. An explicit oversized
DPR can still be refused. The existing feedback screenshot path requires
a one-to-one target, so scaled feedback capture remains limited.

views73on passed target admission and failed the exact chimney camera
check at the first street frame. Smoke now uses the viewport aspect in
the weather packet. Raster dimensions remain the internal pixel size.
Keep the exact camera equality check and both earlier failure logs.

views74on restored the station at 2560 by 1440. High used a 2063 by 1160
internal target with 4 samples and 147961536 GPU bytes. Auto changed to
Medium at step 3089, using full-size rendering with one physical sample
and 50992640 GPU bytes. Both charges matched owned bytes exactly. The
959.08 m drive finished in 83.377 s with 53.088 s held across R2. Frame
p50/p95/p99/max in ms were 14.39/84.98/114.24/715.30 including captures.
Longest hold 3.177 s at step 3094. No missing or failed tile at exit.
High and Medium settings have different AA. Manual AA and resize transitions
still need separate interactive checks.

high74on held 4x through both station views at step 72. The two 1440p
pairs are from different positions. Do not compare them as matched AA
screenshots. 8 focused release tests passed in r74-retest.log. The
initial renderer-only Cargo selection included an unavailable native
feature. The corrected selection exposed the old 104-slot AA assertion
in r74-render.log. The installed and funded counts are 106 with 5 fence,
10 tram (including EndCurtain and PathBorder) and 91 donor slots. Updated
the expected counts without changing production funding.

Known issue near Wilsonova station, different from Pod Sychrovem II.
high72on (1080p) and high74on (1440p) show the same sunken ground
beside the road in overhead and eye views. Both use High, 4x and the
same eye [-2253.254008385247, 30.683167895921887, -2457.6189422597404].
Trace the elevation and collision inputs before changing the survey.

## R75 Wilsonova station terrain comparison

ts75b reproduces the depression in the TypeScript preview at 50.08174, 14.43412,
heading 12 degrees. Tile 60_62 TIN SHA256 matches both previews
(db7622cc7efaef0d425674be2e727ea89054c95c922a84d9eb27d2e6c3f3e5c0).
Ten TypeScript ground probes at 3 m north, 0.61 m east increments from
(-2253.31, 2457.325) reach 29.878 then 26.177 m local ground. A bridge
footprint covers part of the depression and a stair route runs south
to the tunnel. Keep those separate authorities intact in any repair.

The station service road 290929524>11987243138>0 starts at (-2237,
2495.24), level -1. Cross sections follow its axis uphill. The trench
is a descending approach. Do not flatten it up to surrounding pavement.
scripts/trial-wilsonova-ramp.mjs is a separate experiment, not part of
R74. It changes 370 single-level TIN vertices in the approach. Max change
118 cm. SHA256 of compressed output is
7ab40906e22e806dfd4438090da55ccfa61fc3ad7735ff01a01420cd2778603e.
Rebuilt output matched. Existing destination and wrong input rejected.

ts75profile and ts75smooth5 sample 53 rows from y 2450 to 2502, each
at x = -2237 + (y - 2495.24) * .404 plus offsets -5 through 5 metres.
Use the Vite middleware before map-data. Earlier overlays had no confirmed
tile interception and were excluded. On the central three tracks y 2455
through 2492 mean absolute second difference fell from 5.78 to 1.16 cm,
worst first difference 23.34 to 15.97 cm. 325 of 583 level-zero probes
changed, with max change 79.62 cm. All 60 lower-level probes unchanged.
Ground interpolation changes extend beyond edited vertices, including
4.28 cm at the north end from y 2494. No full traversal proof.

pilot75on uses the R74 binary and a separate survey subset with the same
compressed trial tile. At 72 steps Rapier was ready, zero required
missing or failed, eye height 30.542 versus 30.683 at matching XY.
The overhead HUD still showed loading. Both previews show rough banks
and the tunnel mouth needs a full approach test. Keep ordinary maps
unchanged. See Compare-R75.html for matched pairs within each game.

## R69 to R72 collision and parking scheduling

Use R72 Try-retry.cmd alongside R8 and R11. It enables initial streets,
private placement, parking decode sharing, SOP_WAIT_FOR_SCENE and
SOP_PARKING_RETRY. It disables roof reuse and R66 collision ordering.
The new switches remain off by default. Windows only. No browser change.

An installed Rapier source must match both ticket and physics owner.
After step zero, a missing required source can delay starting another
quality-only rebuild on a page already installed in the current scene.
Keep passage, landmark and ground prerequisites eligible, leave additive
continuation handling unchanged and finish workers already in progress.
Use the normal publication and memory checks. R69 incorrectly excluded
the always-required crowd constructor cohort, even while driving. Its
two runs are negative controls. R70 checks live R2 steps instead.

Auto 1080p station save, muted, scripted release. Timing varies with
worker completion, crowd choices and graphics changes. Columns give
seconds from driving start, seconds held across interactive R2 including
startup, p95 frame interval and the sampled Low transition step.

| Run | Drive s | Held s | p95 ms | Low step |
| --- | ---: | ---: | ---: | ---: |
| gap69on | 90.787 | 52.180 | 81.31 | 3450 |
| gap69off | 70.745 | 39.348 | 86.96 | 3942 |
| gap70on | 87.017 | 49.120 | 87.28 | stayed High |
| gap70off | 96.607 | 58.962 | 74.49 | 2730 |
| refresh70off | 82.323 | 48.177 | 89.24 | stayed High |
| refresh70on | 98.887 | 61.771 | 73.63 | 2526 |

The gap trials include R68 roof reuse. The refresh trials disable it.
All six reached the destination with required terrain and roofs ready.
Keep the 3746 ms raw interval at gap69on step 3486. It was outside
fixed-step hold accounting. Neither R70 on run logged a deferral.
Do not attribute the timing differences to this rule.

gap70off held step 2887 for 7812 ms. The parking analysis attributed
3181 ms to people alone and 4328 ms to parking credit alone. Actual
parking_credit_transition at frame 4236 reported pool_busy, upgrade
running and 5933 MiB headroom. It granted at 4554. The profiler label
does not by itself prove a memory shortage. R71 retains one charged
ticket slot for a live pool_busy refusal. The next eligible planning
pass consumes it once. A changed parking home or generation invalidates
the request. Parking still has to obtain its own loan.

Both R71 and R72 pairs enabled collision deferral in both passes and
varied only parking retry. The on/off labels in these pairs refer to
parking. The routes use adaptive steering. Counts include R2 startup.

| Run | Auto from High | Drive s | Held s | p50 / p95 / p99 / max frame ms | >50 / >100 | Peak sampled CPU / GPU MiB | Collision / parking deferrals |
| --- | --- | ---: | ---: | --- | --- | --- | --- |
| retry71on | Medium 2706 | 90.459 | 52.940 | 14.17 / 83.83 / 130.70 / 204.81 | 381 / 113 | 3655 / 1240 | 5 / 3 |
| retry71off | Low 3018 | 93.189 | 57.984 | 13.41 / 74.76 / 118.45 / 179.12 | 379 / 109 | 3600 / 1236 | 12 / 0 |
| retry72off | Medium 3222 | 79.764 | 46.256 | 13.81 / 83.85 / 117.44 / 200.50 | 391 / 93 | 3655 / 1240 | 5 / 0 |
| retry72on | Medium 3354 | 72.730 | 40.633 | 14.29 / 84.46 / 122.63 / 273.35 | 371 / 84 | 3600 / 1238 | 17 / 0 |

R71 step 3114, parking home 63_66. First busy refusal at frame 3702,
three visual candidates deferred at 05:01:28.913 UTC, then generation
255 on 62_63 entered before parking tried again. The grant came 1077 ms
after deferral and 2424 ms after refusal. R72 preserves the ticket
between planning passes until a new parking decision, cancellation or
changed home. Only yield with the current wire receipt. All five R72
package checksums verified.

No sampled new installed Scene refresh during a missing collision interval
in these four drives. This does not cancel in-flight jobs. In retry72on,
3.271 s of installed jobs still overlapped 12.995 s of sampled gaps.
Required ground and roof readiness returned, no missing pages, failed
jobs or pending jobs at the final check. Peak counters are streaming
charges, not total process memory. The R72 pair made 37 versus 25
pedestrian requests. The faster run never exercised the parking yield.
No controlled journey gain yet.

retry72bon repeated the same on drive in 80.009 s. Medium at 3282,
11 collision deferrals and no parking opportunity. The separate 2048 by
1152 stress1152on run reached 959.13 m in 82.902 s with required terrain
and roofs ready. Its worker was granted at frame 3882, 810 ms after
refusal and 144 ms after first deferral. 21 collision and 50 parking
candidate skips include repeated passes over the same tickets. Different
resolution and timing preclude a direct speedup claim. stress72on at
2560 by 1440 exited 1 before play at the HDR target limit. Preserve it.
39 focused native tests passed including actual police restore, priority,
parking window, worker budget and retry generation. See r72-tests.log.

## R68 retained rooftop detail trial

In placement67retry, the 7.249 s hold at step 3006 waited for 59_65.
61_64 was already running. Seven more jobs started on installed pages
before 59_65. Six of those seven have a prior sampled job with clutter on
and unchanged spacing. The original generation of 61_63 was not sampled.
All seven new jobs requested clutter off. Including 61_64, seven observed
on-to-off transitions overlapped this gap. Across the drive, 11 such
installed transitions were visible with matching prior generations.

SOP_REUSE_ROOFS=1 lets richer resident pages meet a lower roof request.
Spacing, passage donors, ownership and incoming descriptors still matter.
The entire page stays charged until replacement or eviction. A sparse
page cannot meet a richer request. The frame hides RoofClutter only when
disabled across the main view, secondary views and sun shadow pass.
Flat equipment and roof surfaces keep their existing visibility.
There is no change to the browser's streaming policy.

Run Try-roofs.cmd with R8 and R11 alongside R68 for the opt-in combination
from R67 plus roof reuse. All five checksums verified. Both locked Auto
drives from the same copied station save completed without outstanding
jobs or missing tiles. The driver steers adaptively. The runs follow
different timing, actors, routes and tier histories.

| Run | Metres | Medium / Low step | Drive s | Held s | Worst hold s | Frame p95 ms |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| placement67retry | 959.57 | 2826 / none | 87.176 | 59.300 | 7.249 | 78.08 |
| roof68first | 957.46 | 2694 / 2988 | 100.511 | 63.608 | 6.108 | 80.79 |
| roof68views | 959.13 | 3006 / 3534 | 84.102 | 53.258 | 2.947 | 77.31 |

Neither R68 run showed an installed clutter downgrade at unchanged
spacing among sampled pairs. Low requested fine 4 and flat 8. At step
3000 in roof68first five new installed refreshes preceded missing 60_65.
In roof68views no installed refresh started during a sampled missing
interval. 59_65 was requested at step 3008. Overhead and driver's eye
captures after timing show the road and surroundings in Low. They do
not independently qualify reflection, shadow or manual switching parity.
Frame metrics include the capture tail in roof68views. Keep reuse off
by default. A consistent journey improvement is still unproven.

Focused release tests passed 10 native and one renderer case after updating
the shadow test fixture for the visibility argument. Preserve r68-tests.log
for the initial compile failure and r68-retest.log for the successful run.

## R67 private pedestrian geometry

Try-placement.cmd enables initial streets, private placement and parking
sharing. It explicitly disables collision-first ordering. Keep R8 and R11
beside R67. Ordinary play.cmd leaves the trials off. All five SHA256SUMS
entries verified. Use the same December station save in an isolated profile.

New TileBytes::build_placement_with_navigation takes the existing private
SourceSupport worker path. The semantic terrain sampler, road families,
kerb inputs, landing edges, stamped steps, rail endpoints, signs, fences,
furniture and navigation still run. With a private support owner, no
collector, no picture and no witness, omit terrain triangulation and
lattice wall cuts. Skip step wall and parapet faces for this private owner.
The regular support API, full render and Rapier paths retain the previous
geometry policy. No changes to memory limits or remote eligibility.
A promoted page must still go through ordinary admission and construction.
The Rust browser has not opted into the new private builder.

The five pages from the last request at cook66control step 3322 were
63_65, 64_65, 64_66, 65_65 and 65_66. Temporary instrumentation in
r67-time.log measured 295 ms in ground preparation and 285 ms in a
later stage including step walls, flood fill and bridges. Removed the
instrumentation. Run the release sop-world placement_support example
with MAP --landmarks PUBLIC --furniture [--queries-only] followed by the
five IDs. In order, ordinary, private, private, ordinary. Same executable.
File fetching and the independent full reference are outside support time.

| Run | Support ms | Full reference ms |
| --- | --- | --- |
| r67-oldA | 1036.24 | 2409.47 |
| r67-newA | 743.29 | 2417.32 |
| r67-newB | 738.96 | 2411.03 |
| r67-oldB | 1041.82 | 2422.75 |

Mean 1039.03 to 741.13 ms, 28.7% lower. All five improved. The offline
comparison deliberately exercises every page. The live path only takes
remote CPU-only work outside the protected radius with no landmark or
capture requirement. The entire five-tile request cannot be presumed
eligible. No change in retained support bytes in this comparison.

With --queries-only --upgrade --live, r67-live and r67-load matched
187459 and 65449 recorded queries, 33 page comparisons each without
fallback. The upgrade rebuild uses real collision inputs. With the new
private step count and empty mesh assertions, r67-checked replayed the
five pages plus 52_61 and 69_52. Seven passed, with 1801 fence sections
and 1077 individual furniture removals across the set.

The new ignored production-data test in cache_ground_source.rs passed
with SOP_SOURCE_DATA=R8/public/data/praha_now and SOP_NATIVE_PUBLIC=R11/public.
It injects cancellation on poll four, retries, checks navigation, the base
digest and roof readiness, and compares placement_raw, cell_at and the
bits of the ground height against ordinary support at each half-metre
cell across all seven tiles. See r67-private.log.

cook66.mjs with initial streets, private placement and parking sharing on,
collision first off, same locked Auto DX12 test as R66. placement67old
uses R64. placement67new stopped at 820.19 m with the car still occupied
and speed near zero. Keep the failed arrival assertion and exclude that
drive. placement67retry reached 959.57 m vs 959.13 m for the control.
Dispatch through ready measured by run.log timestamps in times67.cjs.
All five jobs paired by tile and retained size shortened, in total
1025 to 698 ms. This includes queue time. No fallback or unmatched dispatch.
The final two runs settled with zero failed, required missing or pending jobs.

| Run | Steps | Drive s | All held s | Overlap with people s | Private / full builds | CPU / GPU peak MiB |
| --- | --- | --- | --- | --- | --- | --- |
| placement67old | 4278 | 75.304 | 45.148 | 18.054 | 15 / 55 | 3655 / 1232 |
| placement67retry | 4062 | 87.176 | 59.300 | 23.843 | 14 / 69 | 3600 / 1245 |

Intervals p50/p95/p99/worst ms 14/83/108/170 vs 14/78/103/211.
Different routes, physics steps and requests. No overall speedup.
The trial's longest continuous hold was 7249 ms at step 3006 after
High to Medium. Required 59_65 was missing. Seven newly observed
upgrades refreshed installed tiles before it. No parking or pedestrian
overlap. The control changed quality later. A follow-up should check
combined priority with the actual eligibility of 59_65 and the cost
of refreshing installed physics for visual changes. Keep both trials
disabled by default.

The existing actual_source_support_world_omits_only_unused_render_publication
test still fails. Identical count mismatch on an isolated build of dc3bde726
(r67-original.log) and R67 (r67-ordinary.log), full (52961,6030,84635,8416,8566)
vs general support (0,6030,2209,5578,8566). The baseline archive needed
the same compile-time src files and public map index. The test stops at
its first assertion. No later assertion is credited. Keep it unchanged.

## R66 collision priority and Wilsonova comparisons

Local package R66 is the trial binary from 79857d940. Its scheduler
prioritizes missing required Scene physics input among already eligible
R1 replacement jobs in the same phase. Passage precedence and distance
ties remain. No changed demand, cancellation, publication or budget gates.
Try-drive.cmd adds R64 initial streets and R56 parking sharing. Keep R8
and R11 alongside it. All five SHA256SUMS entries matched. The next
source revision gates the ordering behind SOP_COLLISION_FIRST=1 because
the drive did not improve. Do not use R66 as the ordinary preview.

tier66base used the R64 binary, road66.mjs, R65 Auto settings including
initial streets and decode sharing, with residency debugging. High fell
to Medium at step 2898. Revision 150 omitted 18 paid worlds (47 ready,
2927 MiB CPU, no pressure or mandatory need for room). No later
reserved_tile_result was observed for the 18 collision tickets. At step
3008 frame counters sampled r1_source_or_bin during a 6695 ms hold.
Increasing retention alone is poorly supported by this run.

cook66.mjs added compact per-poll Scene and upgrade status to the same
driver. Use choice66.cjs to compare the active upgrade's old generation
with installed tickets during sampled gaps in required Scene coverage.
Count intervals only between consecutive missing reports at the same
step. A job first observed during a gap can have been selected earlier.
Sampled times are approximate. Use rust-parking-holds.mjs for contiguous
profiler holds. R64 control, R66, R66, R64 control. All settled at the far
end of Wilsonova without failed, pending or required missing tiles.

| Run | Metres / steps | Drive s | All held s | People alone s | Missing sampled s | Already installed overlap s | CPU / GPU MiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| cook66base | 961.55 / 4242 | 82.924 | 49.970 | 20.801 | 10.544 | 1.528 | 3600 / 1238 |
| cook66first | 961.78 / 4062 | 93.539 | 62.307 | 27.450 | 15.092 | 3.021 | 3655 / 1233 |
| cook66second | 960.43 / 4314 | 94.154 | 62.809 | 29.496 | 10.257 | 0.971 | 3629 / 1234 |
| cook66control | 961.55 / 4242 | 85.591 | 53.754 | 22.012 | 9.654 | 1.092 | 3620 / 1242 |

Interactive p50/p95/p99/worst intervals in ms in the same order were
13/80/100/144, 14/73/95/209, 14/78/97/144 and 14/75/99/214.
First control step 3095 held 2856 ms. While 60_65 was absent, replacements
189 and 190 for installed 61_65 and 61_63 appeared before 60_65.
No such newly observed refreshes on either trial or the last control.
Existing jobs can still overlap new gaps. The two trials were slower,
with different demands and paths, so do not claim a causal improvement.

At control step 3322 three pedestrian requests occupied a 3855 ms hold.
The final 762 m edge needed five nonresident pages in the rectangle.
geom66.cjs matched all 164 requested edge IDs across the four drives.
A segment box estimate with road half-width, side probes, thin-wall
and 2 m margins excluded only 7 of 197 nonresident references. This
estimate does not verify exact lateral offsets, support coverage or
unique builds. Prioritize cheaper support preparation over narrowing bounds.

Guarded release tests with the December survey (r66-tests.log) covered
source priority, worker pool, support residency, GPU profile and R1
upgrades. 76 passed including the new ordering test, one ignored. Same
four failures as r63-survey.log. Two fixtures lack production traffic-sign
art. Border and tram counts remain (1482,808,1) and (65,5,6) against
(1504,820,1) and (68,4,6). Keep the original assertions and receipts.

## R65 distinguish parking waits from pedestrian waits

Use node scripts/rust-parking-holds.mjs DIR ... with SOP_NATIVE_PARKING_TRACE=1,
run.log and trace.json. Match interactive held frames to parking transitions
in the same scene. Split frame intervals at placement transitions and
isolate any simultaneous time. This measures gate occupancy. Other work
can run concurrently. No inference from elapsed time between log writes.
The separate startup span buffer was full on init64long so do not infer
which specific tile the upgrading worker was decoding.

R64 init64long step 3210 held for 3051 ms. Parking 63_66 generation 149
waited 2902 ms for credit (pool_busy, upgrade running at the denial, one
pending job and 5218128700 bytes CPU headroom). Its worker then took
149 ms of held frames. No simultaneous people request. Of 49492 ms held
over the interactive scene, people alone occupied 19220, parking credit
10804, parking worker 3522, other parking 2798, both 168 and other 12979 ms
(rounded independently). At step 2119 people occupied 2443 of 2468 ms.

Same R64 binary, SOP_INITIAL_STREETS=1, fixed57.mjs replay of init64long.
Exclude both fixed-input repeats. park65share with SOP_PARKING_DECODE=1
first differed in car position at common sample 1434 and stopped after
282 m. Zero parking beside decode events. park65solo without sharing
ceased driving by 2790 and returned "batched source presentation lost
ready support" after crowd update 2965. The last successful report
had no camera or presentation error. Retain the failure for investigation.
The old 40 m smoke assertion cannot qualify this route. road65.mjs uses
feedback steering and requires more than 940 m displacement, northing
above 3350 and the player still driving.

park65road reached 961.55 m but the new assertion read end[1] on the
car object instead of report.end[1]. Rechecking drive.json confirmed
arrival. One job remained before settling. Keep the failed harness result.
road65b.mjs corrected that assertion. high65.mjs added --graphics=high.
Both completed the feedback drive and settled without failed, missing or
pending tiles. Retain the same R64 binary, initial streets and decode
sharing enabled in both, DX12 immediate scripted 1920x1080 with sound off.

| Run | Metres | Steps | Drive s | All held s | People only s | Parking credit only s | Worst continuous hold s | CPU/GPU peak MiB |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| park65finish Auto | 961.50 | 4242 | 96.861 | 62.414 | 30.995 | 9.668 | 4.470 | 3600/1241 |
| park65high High | 957.79 | 4314 | 69.026 | 41.254 | 17.531 | 4.125 | 2.083 | 3629/1202 |

Interactive interval p50/p95/p99/worst ms 13/70/97/424 vs 16/83/91/200.
Parking beside decode logged 8 times on Auto and zero on High. Do not
attribute the difference to sharing. At step 2837 two separate groups
on Auto totaled 6443 ms of holds. Auto changed High to Low at frame 4063
(step 2814). The next sampled resident count went from 49 collision-ready
to 25. Also observed large drops near Auto transitions on nav63long,
init64long and park65road. No sampled single drop of 8 or more on fixed
High. One Auto drop also preceded the switch at step 1398. These are
correlations. The traffic, input counts, memory demand and cache policies
differ. Fixed High does not use Auto High expansion. Native Auto skips
intervals with pending cache or optional source jobs at frame start but
does not directly check held simulation. Check genuine game frames and
required Scene jobs before changing its behavior. Keep pressure safeguards.

R65 is a launcher comparison using the R64 executable and sibling R8/R11
assets. Try-High.cmd selects the High trial. play.cmd is ordinary startup.
Both share a fresh R65 profile. Copy the six SHA256SUMS entries to a
separate test directory. launch65 restored the station and ran 59 s with
audio but the test lost its port receipt on verbose log rotation. Verified
the owning PID, captured receipt.json and requested shutdown (exit 0).
Keep the harness error. launch65b with normal logging retained the port
confirmation. Real-time resume passed with High, audio running and output
online, ground ready, zero required missing, no presentation or device
fault and exit 0. Both tests used separate copies of the original save.

## R64 keep the constructor streets for first placement

Try-startup.cmd sets SOP_INITIAL_STREETS=1. Ordinary play.cmd leaves the
experiment off. Keep R8 and R11 beside R64. Verified all five SHA256SUMS
entries. The opt-in native path retains the constructor topology until
scatter completes, including empty completion. Reuse requires graph ownership,
live sorted edges and pointer identity for the spot. Outside spots take the
ordinary path. Later updates use the live graph. Core scatter tests passed
7 with 1 ignored. No browser runtime change.

Three station restores (init64a/b/c, drive62.mjs, separate profiles)
reached 1,266 steps and 217.59 m each. With revisions 29/30/30, initial64.cjs
found the same 1,818 ordered edges, 71 fallback draws, 2,401 scatter choices
and step-zero pose snapshot in all three. Two menu requests each. Earlier
nav63a/b had 3,320/3,188 edges and different initial poses. Live choices
diverged at step 1 between A and B, with poses different by step 30.
First live pedestrian request bounds were centred 795/823/823 m from
spawn. Held frame time overlapping pedestrian requests was 961/1425/1135 ms
out of 5275/9511/7623 ms total held. This overlap can include other work.
Interactive interval p50/p95/p99/worst in ms for A, B and C respectively
were 17/89/97/206, 15/84/91/163 and 16/84/93/157.

init64long (fixed57.mjs) matched the initial choices and pose hashes.
The full domain audit requires trace targets absent from this driver.
Wilsonova reached 959.13 m in 80.096 s, 4,278 steps, 49.492 s held,
19.387 s overlapping 31 pedestrian requests, 3.051 s longest hold at
step 3210. Frame intervals 13.82/78.64/92.65/165.69 ms. Peak sampled
stream CPU/GPU charges 3629/1233 MiB. No failed, stale, pending or missing
tiles at finish. The prior nav63long took 94.687 s but differed in step
count, trace settings and demand. No causal speedup established.

## R63 preserve navigation across a World replacement

Try-navigation.cmd sets SOP_KEEP_NAVIGATION=1. Use play.cmd for ordinary
local play with the R8 and R11 sibling assets. Neither enables R60 or R62.
No default gameplay optimisation is promoted from this trial.

After successful publication in both native R1 replacement paths, transfer
the old navigation receipt when the actual newer ticket is resident with
the same tile, Arc map, built-up receipt and ordered drive/walk fingerprint.
Refuse during a city hold, queued or failed ownership, invalid input, or
insufficient staging budget. Fall back to normal retirement and admission.
Keep the revision change so mutable measurements still invalidate.
Geometry, physics installation, parking and render ownership remain separate.

All 12 release navigation tests passed in r63-nav.log. The new test checks
edge identity, changed streets, foreign map, held topology, missing payload,
duplicate attempts and release under the replacement owner.

With only navigation retention enabled, nav63a and nav63b each transferred
13 receipts including 60_59. The latter preserved serials starting at
3189 across generation 72 to 120 without another insertion. The same
input digest as step62c/d gave 217.59 m in 1266 steps. The first 122
retry samples in nav63b matched step62c. At 590 the domains contained
5324 versus 5416 edges. The earlier order change is avoidable, but
asynchronous membership still differs. The two R63 starts themselves
had different initial graphs. audit61.cjs checked all 137 / 126 samples.

nav63long ran the longer R55 road-following controls, no graph trace.
48 transfers, 961.78 m in 4062 steps. Drive 94687 ms, held 66775 ms,
people 32633 ms, 87 accepted jobs across 59 distinct tiles. Seven stale
results. All three R63 runs settled with zero required missing, failed
or pending jobs. No repeatable improvement in total drive time.

Keep both broader test logs. r63-stream.log had 50 passes, five failures
and one ignored. The hardcoded local fixture directory lacked Prague
inputs. Added missing files from the index-matched R8 survey to ignored
r2-live/public/data/praha_now, preserving existing files. Five neighboring
JSON files differed (54_62, 54_63, 55_59, 55_60, 55_62). This partial
fixture is not the package survey. r63-survey.log has 51 passes including
the unchanged police test, four failures and one ignored. Two Ujezd
fixtures lack matching production sign art. The Prague border invoice
expected (1504,820,1) and got (1482,808,1). The six-tile tram test
expected (68,4,6) layers, furniture and fences and got (65,5,6).
These checks exercise source assets and geometry before the new transfer.
Do not relax their criteria. No browser or interactive audio run this stage.

## R61 retry replay and R62 restore timing

Enable sop_native::walk_domain=trace and sop_native::people_fallback=trace
together. The native trace records newly assigned serials with edge IDs,
lengths and the introducing tile in groups of at most 64. On a relocation
retry it records the held order as runs of consecutive serials, plus the
exact prefix length before the sampled edge. No additional RNG calls.
Local r2-check/audit61.cjs reconstructs the list and replays the original
sequential subtraction and station draws. A serial's introducing tile is
not necessarily its only owner. JS must preserve the u64 draw bits and
Rust's negative zero empty prefix.

R61 domain61off and domain61on replayed identical 4314-step controls.
All 270 and 204 retry pairs reproduced the logged edge and station.
The first 119 choices of fallback edge matched. At step 621 pass 21 slot
1058 generation 1, the common edge draw 0.9493532823162867 selected
ordinal 4826 in 5062 edges with a 124907.759 m prefix versus 5113 in
5294 with 129732.235 m. There were 250 IDs only in the first domain
from 64_59 and 64_60, and 482 only in the second from 65_63, 66_62
and 66_63. First changed pose at 630. Car positions differed from 1734.
The sole reuse hit followed crowd update 2143. Trial stopped short at
468.22 m versus 961.44 m. Treat this as a failed route despite a clean
script exit. Preserve the logs and do not compare drive times.

R62 tests SOP_STEP_HANDOFF=1 with reuse disabled. Release the extra
restore retention on the first demand update at or beyond R2 scene step
720, retaining the pressure gates. Without a scene counter the original wall
timer applies. All four short drives released it at step 726. All completed
1266 steps and 217.59 m with zero missing required or failed tiles.

| Run | Startup revision | Held ms | People ms | Retry pairs | CPU / GPU MiB |
| --- | --- | --- | --- | --- | --- |
| step62a | 30 | 9721 | 4608 | 128 | 3629 / 1198 |
| step62b | 29 | 10474 | 5715 | 133 | 3600 / 1197 |
| step62c | 28 | 9052 | 3796 | 128 | 3600 / 1198 |
| step62d | 28 | 11841 | 4507 | 126 | 3600 / 1199 |

A and B differed on the first retry with 62 extra edges from 63_63 in
A. C and D had identical inputs and all 99 common car positions. At
step 683 pass 23 slot 1133, draw 0.6384255120709658 selected a street
from 56_62 versus 57_64. All 5395 IDs present in both. Moving only
the contiguous 129 entries from 60_59 at ordinal 5266 in D back to
3188 reproduced C's entire ID order. Both initially added those streets
at serial 3189. D re-added them after step 653, C after 1097. Both had
just one accepted ordinary worker result for this tile. The fixed timer
did not prevent this reorder. Leave it disabled.

## R60 pedestrian retry costs and reuse eligibility

TypeScript people.ts place() retries a blocked indoor path using up
to four length-weighted anywhere() draws from the loaded walk graph.
Both implementations invalidate side measurements on reindex. Changing
graph membership changes the length prefix selected by a draw. Keep
the original order, side invalidation, and dynamic occupancy checks.

Local first60.cjs compared lead57off and reuse59on. At step 2092 the
same actor 1144 chose 12573659781>12573937056>0 with identical initial
draws and station. Graph revisions were 115 and 113. The last accepted
tile in the first recording was 61_59, in the second 60_59. The first
changed sampled pose was at 2100. Actor 1030 at 2588 likewise selected
2122011846>8415357404>0 at revisions 179 and 180 in the two R57 runs.
These logs show timing differences. They cannot reconstruct the exact
retry prefix. shadow60.cjs tested a segment rectangle approximation
on the survey using the original 2 m margin. Of 179 retry waits across
the four R57 and R59 recordings, only three lost every absent tile.
This estimate does not establish that any individual query may be skipped.

The second R59 request for 61_66 was outside the constructor cohort.
In R60, only paid CPU-only placement jobs seed the trial but compatible
ordinary jobs may consume them. Disallow altered tree occupancy and
animation, shelter, sign and fence revisions, nondefault ground spacing,
changed roof settings or failed producers. The pristine checks also
protect the separate opt-in startup return experiment. Keep both off.

drive60.mjs compares the first 120 completed updates and corresponding
choices and sampled poses before replaying a matching tape. Otherwise
it uses feedback steering. See score60.cjs, split60.cjs and trace55.cjs.
Same protocol as R57. Zero failed, required missing or pending jobs
after settling in each run. All four process exits were clean.

| Run | Steps | Drive ms | Held ms | People ms | Hits | CPU / GPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| reuse60off | 4062 | 89174 | 60937 | 27826 | 0 | 3655 / 1233 |
| reuse60on | 4062 | 82333 | 53225 | 23014 | 7 | 3600 / 1237 |
| reuse60bon | 4014 | 78366 | 51743 | 23536 | 1 | 3600 / 1235 |
| reuse60boff | 4302 | 88519 | 60126 | 31247 | 0 | 3629 / 1235 |

First pair matched reuse59off inputs, SHA256
417db1d994d7362f1166e2b33bca3f60d4c713a3522bb72e502c9ce4a5a40478.
61_66 had five full workers in the control (4468 ms combined), two
in the trial (1727 ms) and three reuse completions within a single
millisecond each. All seven hits were accepted. The first hit followed
crowd update 2244. Held intervals before tick 2244 already differed by
4005 ms. Poses differed at 1890, choices at 2121, car position at 2226.
Displacement was 959.72 and 973.50 m. The reverse-order runs had different
initial populations and input durations. No ordinary reuse hit in either
trial. Preserve the faster local worker evidence without claiming an
end-to-end gain. Outstanding gates include ordinary reuse, mutable
blocker replay, pressure, and capturing the selected retry graph
membership and prefix without changing the order of the population.

## R58 and R59 retired pedestrian tile trial

SOP_REUSE_PEOPLE_TILES=1 reuses the startup retirement ledger for
ordinary CPU-only placement jobs. The map must be fixed, the ticket
and profile must match their owner, and both a fresh loan and a normal
completion are required. No dynamic country, captures, collision IR,
failed optional producers, changed fence banks or deferred land.
Hold at most 12 preparations for 45 seconds within 384 MiB. Keep
two full worker reservations free and release under pressure.
Do not enable by default.

R58 initial fixed replay reuse58on diverged in crowd updates at step 1,
before the first reuse. The car deviated from the route at step 1434.
Preserve the rail failure below. Initial filters in matched58.mjs and
check58-before.mjs falsely included the next update in the reference
at step 120. Keep reuse58bon through reuse58gon. verify58.mjs uses the
first 120 updates, ignores graph revision and compares the final floor
sample for each completed positive snapshot step below 120. It accepts
reuse58bon retrospectively. reuse58hon did not match.

R59 fixed57.mjs with feedback steering, no TAPE, same setup as R57.
Both finished with zero missing required, failed or pending tiles.

| Run | Metres | Steps | Drive ms | Held ms | People ms | Accepts / unique | CPU / GPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- |
| reuse59on | 961.83 | 4302 | 94969 | 65976 | 30110 | 91 / 68 | 3629 / 1233 |
| reuse59off | 959.72 | 4062 | 89316 | 60310 | 28295 | 84 / 54 | 3629 / 1243 |

score58.cjs matched 11 reuses from 42 saved preparations to new accepted
tickets. Ten worker intervals measured 0 ms at millisecond resolution
and one measured 1 ms. Total reused charges were 285 MiB across the
drive. Tile 61_66 was saved after generation 141, then 15 other entries
arrived before generation 224. No hit. Its workers took 862 and 864 ms.
The control built it three times in 854, 850 and 867 ms.

The two R59 runs started at revisions 28 and 29 with different updates
at step 1. Only reuse59on matched the R57 input digest and all 421
common car positions of lead57off. Its first changed sampled pose was
step 2100 and first changed choices were at 2123. Its drive was slower
than both R57 controls and the R59 control. No demonstrated end-to-end
win. Timing comparisons still need matched population work. Check graph
membership during placement retries before increasing retention.
Private placement, driving floor reuse and parking overlap remained off.

## R59 December rail coverage, 21 December

The first off-route R58 drive found a real geometry limit. Keep
r2-check/reuse58on/result.json, last.json, trace.json and r58-rail.log.
At step 4086 the scripted check reported a failed rail projection.
The last snapshot has one pending rail worker. Of the unfinished
tiles, 59_56 had all its ground dependencies loaded. Rebuilding with
SOP_NATIVE_TRAM_ERROR pointing to that snapshot and SOP_ACTUAL_PRAHA
pointing to the December survey reproduced the convex cell point
failure at face 257 after 3,185,462 work units. The offline receipt
charged 5,187,812 bytes versus 5,187,804 live. The first test driver also
requested a nonexistent Trambed. The regression checks its absence and
the actual 724 Rail triangles before running sliced projection.

The shared Rust overlay now divides large convex fans across an existing
diagonal between clips. Both pieces retain the same winner, weights,
triangle order and coordinates. Keep the 16-corner scratch buffer,
512-cell queue, area safeguards and existing projection work and memory
budgets. A full queue rejects the split before either half is appended.
The additional work is charged. No change to physical or source geometry.

The December fixture passed with 4,185,175 work units and 147,290 bytes
reported for sliced Rail (r59-rail.log). Related release tests passed
92 with 28 ignored (r59-world.log). These include the fan equivalence
and queue limit check and CPU credit test on retired payloads.

R59 live59.mjs started at the footway near -2388.68,1064.12 on DX12,
scripted, muted, 960 by 640. rail59off/verified.json records 59_56
ready and uploaded with 59_57 and 60_56, zero rail errors, live R2
physics, 60 steps and zero required tiles missing. No browser replay
or visual comparison of this location yet. play.cmd is local and needs
the R8 and R11 sibling assets.

## R57 fixed-input control, 21 December

Two R56 runs with private placement, driving floor reuse and parking
overlap disabled. The R55 driver now records each control and its duration.
The follower verifies the boarding prefix and replays the remaining inputs
including braking. Local r2-check/fixed57.mjs takes 56 and a fresh run
name. Set TAPE=lead57off for replay. Use SOP_NATIVE_PARKING_TRACE=1.
Both inputs.json files have SHA256
06992a034b0f4c0a9e2f645d37c0d066c1618ec22bcd8544f40242f0f7da0e71.

| Recording | Drive ms | Held ms | People ms | Retry ms | Full accepts / unique | CPU / GPU MiB |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| lead57off | 85916 | 55874 | 27216 | 24687 | 80 / 56 | 3655 / 1235 |
| repeat57off | 88817 | 59276 | 29966 | 27478 | 87 / 58 | 3600 / 1235 |

Both completed 4302 steps and 961.83 m. All 425 common car position
samples matched exactly. Both settled with zero failed, missing required
or pending tiles. Eight and five stale results respectively. Same startup
revision 28. Compare trace55.cjs, diff57.cjs, audit57.cjs and timeline57.cjs
with the two recording names in order. Intersect held time with placement
windows as in R55. Other work can overlap.

First sampled pose difference at step 2610, actor 1030 generation 1.
Its step 2588 move selected 2122011846>8415357404>0 with identical
station and draws at graph revisions 179 and 180. First crowd update
difference excluding revision at 2962, first choice difference at 3053.
Earlier R55 and R56 controls could already diverge in the menu before
driving. The initial graph kept growing while the menu prepared actors.
Different random draws followed the same first 2221 choices in
decode56off and floor55off. Do not infer a speedup from small elapsed
differences or force a different RNG order to match recordings.

Every people wait included an absent tile. Retry accounted for 42/45
and 47/50 waits. Matching absent tile IDs to full accepts inside those
windows gave 56 accepts for 40 distinct tiles and 66 for 45. Both loaded
61_66 three times. The 60_67, 61_66, 61_67 group coincided with 1925
and 1981 ms windows. Use these tiles to measure reuse of immutable
preparation separately from live graph membership and mutable blockers.
No change to gameplay defaults.

## R56 optional tile decode and live parking, 21 December

The opt-in SOP_PARKING_DECODE=1 test lets live parking share a two-job
window with an already running optional tile decode for another home.
Require the exact current replacement, no capture, Scene or GPU publication,
no cancellation, no other worker, enough CPU target and two workers of
headroom. The recipe receives a separate loan. Normal priority, bootstrap
and constructor gates remain. Leave this option disabled.

Wilsonova, drive55e.mjs, R54 and R55 trials disabled. Same protocol as
R55 with SOP_NATIVE_PARKING_TRACE=1. See trace55.cjs, driveAudit55.cjs,
park55.cjs and the raw recording folders under r2-check.

| Run | Drive ms | Steps | Held ms | People ms | Parking gate ms | Full accepts / unique | CPU / GPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- |
| decode56on | 85525 | 4062 | 58349 | 26653 | 9846 | 78 / 54 | 3655 / 1246 |
| decode56off | 83875 | 4302 | 55612 | 26532 | 11055 | 80 / 56 | 3629 / 1235 |

Six independently funded overlaps. The parking gate total fell by 1209 ms
but the full drive took 1650 ms longer. Both boarded and settled without
missing or failed tiles. Choices diverged at step 1 before the first overlap.
Displacement differed (959.72 vs 961.83 m) and the feedback steering loop
ran a different number of steps. This cannot establish a causal gain.
A repeated control also needs reproducible population initialization and
a fixed input horizon before more worker timing comparisons.

The first release test invocation lacked SOP_SURVEY_DATA. Preserve
r56-worker.log (24 passes and a file-not-found failure). Pointing it at
R8/public/data/praha_now passed all 25 streaming::worker_pool:: tests in
r56-survey.log, including the unchanged December police restore and
the new pressure, priority and replacement cancellation test. No browser
or ordinary player defaults changed in R55 or R56.

## R55 Wilsonova driving and paid floor reuse

Measured a moving journey from the station save through the bend on
Wilsonova. The driver entered the original car, reversed with steering,
then followed the December drive polyline, braked beyond y=3360 and
waited for the queue to settle. R54's private cache is **not recommended
for general play**. The earlier stationary comparison did not predict
the outcome of this route.

Local records under r2-check. drive55e.mjs uses 1920×1080, DX12,
scripted immediate presentation, 60 Hz simulation, muted as required
by scripted mode, the same saved profile copied separately and the same
test clock. It verifies the executable digest, checks the game lock,
and sends controls in batches with a 12-step maximum. The held simulation,
test commands and status serialization affect elapsed time. These numbers
are specific to this scripted route. Do not compare FPS to interactive runs.

trace55.cjs counts accepted reserved_tile_result events from the first
interactive frame of epoch 2. Startup spans filled their 4096-row buffer
early, so counts from startup spans alone are incomplete. Drive time is
the pursuit loop through final braking. Held time sums the full epoch's
interactive fixed_step_held frame intervals. People time intersects those
intervals with outstanding people placement requests and can include other
simultaneous work. Peak CPU and GPU are sampled streaming ledger charges,
including external GPU bytes, in MiB. They do not measure total process
memory or physical VRAM.

| Recording | Drive ms | Held ms | People ms | People requests | Full accepts / unique | Private builds | CPU / GPU MiB |
| --- | ---: | ---: | ---: | ---: | --- | ---: | --- |
| wilson55eoff | 91289 | 62349 | 32656 | 52 | 90 / 62 | 0 | 3512 / 1235 |
| wilson55eon | 107681 | 71567 | 35147 | 53 | 93 / 59 | 19 | 3629 / 1259 |

Both runs completed 4302 physics steps with zero failed, missing required
or pending tiles after settling. Displacement was 961.83 and 961.08 m.
First changed sampled pose at step 90, first different crowd update
excluding revision at step 210, first changed edge at step 218. Five
private tiles later had a newer accepted full ticket (64_61, 58_66,
55_61, 55_60, 56_61). This confirms full admission, not collision or
pose parity on each promotion. The longest interval group at step 2713
totalled 10892 ms. The people request cleared after about 3.2 s, and
frame counters later reported actual_source_tile_parking. Eleven tiles
were omitted together with over 6 GB ledger headroom. Both runs had
six quick re-requests of previously omitted CPU-only tiles within 15 s.

Retain failed pilot receipts. wilson55on used an incompatible population
clock, wilson55bon lacked required mute, wilson55con hit the test log
bound after boarding and wilson55don moved only 0.66 m. drive55e streams
diagnostics to a bounded file and uses the revised parking manoeuvre.

R55 tests SOP_DRIVE_FLOORS=1 with private placement disabled. During a
driving scatter it can reuse paid CPU-only collision rows when normal
expansion is off, no mandatory consumer needs room, both targets have
spare capacity and two worker loans fit. Limit to 49, no extra requests.

| Recording | Drive ms | Held ms | People ms | People requests | Full accepts / unique | CPU / GPU MiB |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| floor55off | 92871 | 64067 | 31852 | 47 | 85 / 60 | 3629 / 1232 |
| floor55on | 98198 | 70554 | 29587 | 45 | 82 / 63 | 3600 / 1239 |
| floor55bon | 82075 | 54239 | 20817 | 32 | 60 / 51 | 3629 / 1237 |
| floor55boff | 82608 | 54775 | 24294 | 35 | 60 / 45 | 3629 / 1241 |

All settled with zero required or failed tiles. The first pair used 4302
steps, the second 4014. The first trial added 88 rows across 35 passes,
the second added zero across seven. No repeatable win. The first pair's
choices already differed before driving, as did the R54 and R55 controls.
Do not attribute the entire variance to the switch. Keep disabled.

Reverse-order runs used SOP_NATIVE_PARKING_TRACE=1. park55.cjs measured
10580 / 17771 ms in parking gates, including 5839 / 12389 ms in worker
credit waits. Consecutive parking_credit_transition records for the same
ticket attributed 4625 / 10560 ms to pool_busy. Neither trace hit its
cap. Seven of eight pool_busy refusals in the first, eight of nine in
the second, reported one active upgrade with no ordinary world job.

## R49–53 ordered private pedestrian workers, 21 December

SOP_PRIVATE_PLACEMENT remains opt-in. Test the same isolated station save
at 1920×1080 with sound, Rapier, full services and fixed population time.
Each run has its own profile. The interactive window ends on the first frame
at or beyond physics step 240. Sum interval_ms on fixed_step_held frames.
Memory columns use the maximum reported process peak working set, sampled
process private bytes and GPU allocator allocated bytes in MiB through that
frame. These are process and allocator measurements, not physical VRAM.
Worker spans can overlap. Private spans include fetch while ordinary tile
spans time the builder. Keep the end-to-end wait as the comparison.

R49 preserved request order by detaching only newly admitted CPU-only
misses after regular worker pairing, then publishing in ticket order.
All 24 shared streaming unit tests passed (r49-world.log), including
late completion after public re-request. The 64_62 / 64_63 and 64_61 /
65_63 pairs and graph install order matched. Step 32 still yielded on
a second request for a previously prepared region.

R50 reused ready regions during subsequent relocations. The first
remaining difference was the crowd update at step 32. Actor 1048
was held only in the trial, dropping a random draw and changing the
edge selected for slot 1032 at step 63. Keep the raw run.log records.
The first 2600 choices matched in both trials, with 2656 total trial
choices against 2646 control choices by step 240.

R51 lets the native crowd sample private floors during frame preparation
and pose refresh. Keep ordinary missing-tile holds, the nine support probes,
level tracking, raw grid and neighbouring roof ownership. Private data
cannot mark a tile renderable or supply a Rapier body. New actor admission
still requires ordinary support.

| Recording | Wall ms | Held ms | Frame p50 / p95 / p99 / max ms | >50 / >100 | Memory MiB |
| --- | ---: | ---: | --- | --- | --- |
| resume49off | 8915 | 4544 | 16.61 / 20.21 / 30.50 / 149.45 | 2 / 1 | 1442 / 2473 / 867 |
| resume49on | 9367 | 4896 | 16.66 / 26.96 / 31.77 / 81.59 | 1 / 0 | 1460 / 2469 / 867 |
| resume50off | 9067 | 4673 | 16.68 / 21.49 / 31.83 / 55.34 | 1 / 0 | 1437 / 2438 / 867 |
| resume50on | 9305 | 4915 | 16.68 / 27.58 / 30.44 / 94.36 | 1 / 0 | 1452 / 2480 / 867 |
| resume51on | 8830 | 4432 | 16.64 / 24.50 / 30.69 / 118.02 | 1 / 1 | 1462 / 2483 / 867 |
| resume51off | 8963 | 4609 | 16.63 / 26.84 / 33.40 / 61.87 | 4 / 0 | 1451 / 2474 / 867 |
| resume51boff | 8926 | 4544 | 16.65 / 21.45 / 31.18 / 43.24 | 0 / 0 | 1450 / 2471 / 867 |
| resume51bon | 8843 | 4392 | 16.61 / 19.97 / 31.31 / 138.12 | 1 / 1 | 1450 / 2479 / 867 |
| resume52off | 9027 | 4672 | 16.67 / 22.49 / 32.82 / 60.44 | 3 / 0 | 1457 / 2469 / 867 |
| resume52on | 9516 | 4976 | 16.68 / 27.47 / 33.22 / 148.43 | 2 / 1 | 1446 / 2476 / 867 |

R51 reduced held time in both orders but the internal controller could
invalidate and reacquire a floor. Slot 1048 was still held at step 32.
Both >100 ms intervals were at step zero. R52 routed the internal crowd
update through the same view. The first changed hold moved to step 36
and coincided with graph revision 45 versus 44. Tile 58_66 had a new
public ticket (generation 61), later retired without a completed build.
At step 60 nine sampled poses differed. Keep both rejected trials.

R53 retains the paid floor while an ordinary row is only queued or
loading. A full payload takes precedence on arrival. Hand off the
navigation receipt only once the full graph owner exists. Cancellation,
expiry, pressure and available slots still bound this private lifetime.

| Recording | Wall ms | Held ms | Frame p50 / p95 / p99 / max ms | >50 / >100 | Memory MiB |
| --- | ---: | ---: | --- | --- | --- |
| resume53on | 8796 | 4422 | 16.64 / 25.58 / 33.62 / 59.11 | 4 / 0 | 1456 / 2470 / 867 |
| resume53off | 8878 | 4511 | 16.65 / 25.74 / 30.85 / 43.41 | 0 / 0 | 1444 / 2472 / 867 |
| resume53boff | 8939 | 4523 | 16.64 / 20.43 / 33.06 / 44.42 | 0 / 0 | 1445 / 2469 / 867 |
| resume53bon | 8803 | 4401 | 16.67 / 22.27 / 31.48 / 139.93 | 1 / 1 | 1446 / 2478 / 867 |

Both pairs matched 2646 scatter choices including edge, station and
graph revision, 77106 exact random draw bit patterns, 241 crowd update
records and eight snapshots of 330 poses each (slot, generation, x, y,
height, level and held state, last refresh at each 30th step). Four
private pages charged 17,831,622 bytes in each trial. Held time fell
89 and 122 ms. Five intervals exceeded 50 ms across the two trials
versus none in either control. No full-trip speedup claim.

Keep r2-check/resume52.mjs, compare53.cjs, each named replay directory
and r49 through r53 build logs. Exclude long53off and long53on from A/B
timing because the label substring enabled the trial on both. Both built
four private pages. Rerun with anchored suffix and verify build counts.

Through step 960, expiry53off / expiry53on had zero / four private
builds. Held time was 4760 / 4609 ms and wall time was 21587 / 21612 ms.
Graph revision timing first differed at step 390. Even when ignoring
revision, 299769 draws and the edge choices matched but a sampled pose
for slot 1161 differed at step 780. The trial expired four graph owners
after 12 s with room to spare. The control retained 45 residents versus
41 in the trial. Reject a fixed expiry as a general solution.

## R54 spare capacity after restore

After the 12 s grace period private tiles can use only spare slots in
the ordinary 49-tile reuse window and only with a full worker's CPU
headroom and no rejected CPU requests. Pressure, cancellation and
promotion continue to take precedence. A retained page cannot make a
different constructor request ready. The table below covers 960 physics
steps with the same station save, CPU diagnostics and 30-step snapshots.

| Recording | Wall ms | Held ms | Frame p50 / p95 / p99 / max ms | >50 / >100 | Memory MiB |
| --- | ---: | ---: | --- | --- | --- |
| expiry54on | 21446 | 4599 | 16.63 / 20.21 / 31.11 / 43.16 | 0 / 0 | 1457 / 2470 / 867 |
| expiry54off | 21625 | 4739 | 16.62 / 17.92 / 29.91 / 145.65 | 1 / 1 | 1438 / 2457 / 867 |
| expiry54boff | 21527 | 4744 | 16.62 / 18.53 / 30.16 / 141.12 | 1 / 1 | 1448 / 2486 / 867 |
| expiry54bon | 21434 | 4632 | 16.62 / 19.83 / 29.83 / 104.85 | 1 / 1 | 1439 / 2466 / 867 |

Two pairs, trial first then control first. The four support pages cost
17,831,622 retained bytes. Held time fell 140 and 112 ms, 2.7% on average.
Wall time fell 179 and 93 ms. Frame p95 worsened in both pairs. Keep
Try-pedestrians.cmd optional. Ordinary play.cmd leaves the trial off.

With STEPS=960, compare53.cjs reported different graph revisions for
actor updates starting at step 391 and 415 respectively. Two controls
also differed at step 391. The first pair's revision on a scatter choice
differed at step 528. Graph install trace order after the restore matched.
compare53a.cjs removes only revision. All four runs then matched 2676
choices, 299769 random draw bit patterns, 961 crowd update records and
10560 sampled poses (32 snapshots). This does not verify every intermediate
pose, a moving journey, a later full tile promotion, boarding, memory
pressure during travel or a browser implementation. No default change.
Evidence is in r2-check under the recording names above with the two
comparators and resume53long.mjs. Use an explicit flag for each run.

## R48 private navigation ownership, 21 December

Keep SOP_PRIVATE_PLACEMENT off. R46 remains the Windows preview. The
isolated R48 trial keeps the existing street packet, pays for retained
navigation input, and installs it through the ordinary graph queue. Up
to eight private slots are eligible for reuse for 12 seconds. Reconcile
drops copies for pressure, slot limits and ordinary resident ownership.
Scene cancellation retires the private receipts.

Same station restore and launcher as R47. Trial then control, both exit 0.
The final walker coordinates matched. Compare choices through step 180.
The frame statistics cover the entire capture, including restore. Polling
stopped at 4.08 s and 4.28 s of simulated play respectively.

| Recording | Held intervals | Held ms | Pass 1 ms | p95 / max ms | Choices |
| --- | ---: | ---: | ---: | ---: | ---: |
| resume48on | 320 | 5360 | 2611 | 25.10 / 81.84 | 2650 |
| resume48off | 269 | 4555 | 2437 | 24.32 / 55.83 | 2643 |

Six distinct private builds, no repeat. First 2600 choice events matched
including graph revisions. At step 63, pass 3, slot 1032 chose a different
edge with revision 44 on both sides. The control paired 64_62 with 64_63,
then 64_61 with 65_63. The trial ran 64_62 alone, paired 64_63 with
65_63 and later ran 64_61. It also serialized 58_66 and 59_66 before
58_65. Equal revision counts cannot prove equal graph ordering. Preserve
ordinary request and publication order in a future test before attributing
this divergence to geometry. Evidence in r2-check/resume48on and
r2-check/resume48off, plus r48-build.log. No browser runtime change tested.

## R47 private placement experiment, 21 December

Default off. Only an outstanding relocation cursor can query a private remote
page under SOP_PRIVATE_PLACEMENT=1. The source worker loan follows the page.
No renderer, collision body or ordinary actor gets private terrain.

Station restore, resume47off / resume47on, 4 simulated seconds, same saved
walker endpoint. Cumulative held intervals rose from 4782 to 6195 ms
(282 to 371 frames), first pass 2651 to 2820 ms. Frame p95 fell from
22.01 to 19.10 ms but worst rose from 58.01 to 94.84 ms. Seven builds,
including repeat work for 64_62 and 60_58. Navigation revision was 40
instead of 44 by step 32. Even ignoring revision, the first changed edge
appeared at step 94, pass 4, slot 1048. Through step 180 there were
2646 versus 2643 choice events. Reject for normal play. Keep original
trace.json and run.log under r2-check for both runs.

## R46 mutable pedestrian blockers, 21 December

The Windows host now restores fallen sections on both accepted tile
completion paths before the cache can serve subsequent crowd queries.
The picture refresh still updates the renderer after later physical hits.
The private support helper checks the scene epoch, map owner, home,
existing falls and, for an installed chunk, the digest and exact section
order before applying scene history. Reloaded sections use the positive
direction, matching fences.ts. It does not publish a page or collider.

Run sop-physics release library tests with sop-world/landmark-assets,
SOP_SURVEY_DATA on R8/public/data/praha_now and the filters
placement_replays_actual_break and placement_keeps_kicked_container
with --ignored --nocapture --test-threads=1. Both passed on 52_61
(r46-replace.log). These are isolated Rapier tests with genuine map
geometry and controlled inputs.

* A physical probe broke section 0. The fence collider went from 780
  to 776 triangles. The opening persisted in private support, through
  retirement without an installed chunk and on a new full install.
  A stale epoch, wrong home, changed digest and mismatched ordinal
  with equal fall count were rejected before changing the private copy.
* A walker kick detached container 16793. The live and private furniture
  cells changed from 255 to 0. After an actual staged cache and scene
  replacement the same body stayed detached and the cell stayed open.
  A private receipt could not publish live furniture. The first attempt
  (r46-mutable.log) omitted the coarse acknowledgement. The final test
  asserts refusal then models that acknowledgement with zero GPU bytes.

Keep r46-base.log. Three older Ujezd contact cases failed before solving
because the December 19 Ujezd traffic-sign catalogue has no matching
production art bank. The isolated test map is a hash-checked copy of
the primary local Ujezd input. No sign check or legacy test was relaxed.

The packaged Windows executable ran at 960 x 640 with an isolated
profile, DX12, scripted input and muted audio. The R2 test loaded
262,851 GroundBase corners and reached step 60 without missing ground
or errors. survey46native/survey.json matched R44 byte for byte.
Exit code 0. No in-game collision or save restore in this launch.

The native crowd still uses full tiles. Dispatch of private placement,
renderer promotion, live mutation replay during a journey, identity
and random stream comparisons and end-to-end wait measurements remain
open. The new helper is exercised in the physics tests. Only the early
restore of ordinary joined pages is enabled in the Windows preview.

## R45 placement to full tile, 21 December

The shared placement builder skips the second chimney decode, wire
preparation, land and static tram draw data and lamp rail queries. These
are discarded when the private worker returns its World. Keep sign
inputs when present. Omitting them from the support side changed the
base cell at (-4202.59, 2284.42) on 52_61 from 255 to 0. Keep
r45-upgrade.log for this failed experiment. Requested signs must now
produce a receipt or the private build fails. Browser pages and donors
both still omit native sign placement. Cross-host blocker parity is open.

Run the release placement_support example with landmark-assets on the
R8 survey and --landmarks R11/public --furniture --upgrade --live
QUERIES followed by the unique i_j keys in the recording. The example
uses a one-job 512 MiB cache. Inputs shared with the host and the
reference copy are outside this simulated budget. The private preparation
cannot claim a resident or upload. Retain the support loan while testing
a one-byte shortfall, cancellation and retry, a late result after
retirement and a fresh R1 rebuild. Verify the source digest, roof state,
fence sections, physics input, nonempty chunks, recorded answers and
full return of CPU credit after retirement.

On probe17f, 187,459 recorded queries across 33 tiles matched both
before and after removing display work. No fallback. In r45-live.log
and r45-nodisplay.log the rounded support totals are 6.290 and 6.202 s.
One pair is insufficient to claim a speedup. The candidate's median
support build took 161 ms versus 323 ms for ordinary preparation,
excluding input fetches. The fresh R1 rebuild including fetch took 428 ms
median, 1,091 ms p95 and 1,165 ms worst. Summed full retained charges
were 1,023,819,674 B across the 33 promotions. Maximum simultaneous
support and worker reservations were 426,191,065 B. These are cache
charges and CPU preparation times, not RSS or frame stalls.

The load17a recording passed all 65,449 queries across 33 tiles without
fallback (r45-load.log). Median support and ordinary preparation took
152 and 313 ms. Full rebuilds took 428 ms median, 1,080 ms p95 and
1,142 ms worst. Peak reservation reached 434,864,830 B on 58_64.
Across these two captures all 252,908 recorded queries matched.

R45-Chrome passed both packaged launcher checks at frame 32. The separate
dense-traffic45 walk reached frame 1300, 1313 physics steps and 10
colliders with nine donors, 308 active pedestrians and no final holds.
First observed frames at 22.309 s. Peak sampled WASM linear memory
511,246,336 B. One visible page. Distant gaps remain.

This test rebuilds fresh physics inputs. It does not install a live
Rapier scene, publish a renderer page or transfer fallen shapes. Require
the physics owner to restore live mutations before changing worlds.
Keep native gameplay on the ordinary path until a private placement
query can exclude shared consumers, then verify the entire route with
the actual random stream and later visible demand. R44 was the
Windows preview for that comparison.

## R44 shared resource management and December browser checks

Windows uses the existing RAM and adapter sampling at binding and refresh.
SOP_CITY_CPU_MIB and SOP_CITY_GPU_MIB cap the full-city plan before
renderer charges. The browser has separate ceilings for its one-job cache.
cityCpuMiB and cityGpuMiB lower them. Positive whole MiB only. Invalid
or overflowing values retain the platform ceiling. The limits govern the
city ledger, not whole-process RSS or the driver's private allocations.

The shared cache reserves optional work together with protected room,
then immediately returns the protected part. A native companion leaves
two physics allowances. Optional web pages and weather leave a frame
allowance. Existing worker identity, repayment, cancellation, weather
reclamation, duplicate ground release and stale-completion checks still
apply. There is no new background pool.

For clipped display components the structural preflight can shrink a
lookup from 8192 triangles to 4096, 2048 or 1024. Count extra headers,
all vertices and indices, existing chunks, reallocations, source mesh,
grouping and caller-owned data before choosing. A fitting default
retains its original order and sizes. The smaller batches can increase
draw count. They do not reduce collision or cut the triangle list.
A failed or cancelled batch publishes no chunks. Native direct tunnel
and final mesh paths retain their original bounds. Shared components
above 262,144 corners must fit the 16 MiB display allocation, measured
owners and full structural quote in the actual worker. Keep the 192 MiB
child and 64 MiB retained caps and the independent work limits.

The support-only path keeps the physical ground pass, shells, roofs,
kerbs and navigation without constructing a disposable display terrain.
The browser uses it for crowd donors. Native gameplay retains its
full-world promotion path while live promotion parity is outstanding.
Native deferred land remains experimental. Browser reduced workers may
omit an unsuccessful all-or-nothing decorative area overlay, keeping
its error receipt. Collision and the main pavement pass still have to
succeed. A missing overlay can persist until the tile reloads.

The browser now reads the edition-specific traffic sign and bus catalogues
under their own decoder limits. Timed bus lines retain their calls and
same-cache charges. The stop bank funds tram and bus images. The 12-class
vehicle bank, measured formed-car decode peak and authenticated 5120-pixel
shop atlas all keep device and credit checks.

Reproduce from r2-live with scripts/rust-browser-build.ps1 and
scripts/rust-browser-dense.mjs PUBLIC STOP_BANK NEW_OUTPUT MODE. Use
R11/public, R8/assets/native/stop-bank-v2 and SOP_MAP_DATA=R8/public/data.
Modes are low, road and traffic. SOP_DENSE_SETTLE=1 adds 20 one-second
samples after walking. The profile is disposable. Local Chrome launcher
uses a separate profile. No browser save import or mission restore.

Chrome 159 WebGPU, 960 × 640, December 19 Praha, exact tile from R43.
Local receipts under r2-check/dense-*. low10 refused 300 MiB before
fetching the tile (368 MiB needed). road10 observed frames at 7.529 s.
traffic10 observed frames at 22.653 s, 65 physics steps, ten static
colliders, no tile errors, peak sampled WASM linear memory 499,580,928 B.
Peak sampled CPU charges were 813,213,030 of 817,889,268 B, including
worker reservations. These are sampled figures, not allocator peaks.
traffic11 then found a 52_62 optional paving rejection during a longer
police request. Keep that failure and all earlier Chrome startup evidence.

traffic12 requested another page and advanced to frame 1258 with no
failed pages, but the early key press did not move the walker. Keep that
failed check. The repeat waits for 60 frames and requires observed movement.
The HTTP host mounts R8/public/data separately from R11 public models. Missing
landmark inputs still refuse support publication.

The final R44b-Chrome build passed low13, road13 and traffic13. Low
reported the missing startup credit in 555 ms. Road showed frames at
7.594 s, moved and loaded all nine tiles. Full traffic observed a frame
at 22.388 s. Over 20 more one-second samples it reached frame 1313 with
1319 physics steps, ten static colliders, 308 active ambient pedestrians,
nine support donors, zero failed pages and zero crowd holds at the end.
The largest sampled WASM memory was 510,132,224 B. Only the home tile
was requested in the settled samples, so distant gaps remain and the
repeat does not prove a specific police route crossed 52_62. Verify that
neighbour explicitly. Both packaged launchers separately reached frame
32 with ten static colliders in fresh headless Chrome contexts.

Windows R44 loaded 52_61 from the packaged path with real R2 Rapier.
The native log records 262,851 GroundBase corners, 11,584,140 input
bytes and 38,213,730 caller bytes. Ground was present with zero missing
pages and zero errors through step 60. The start and end summaries in
survey44native/survey.json match R43 byte for byte. This launch used
an isolated profile. It did not replay a player's saved mission.

All 37 selected Windows tests passed with SOP_SURVEY_DATA on R8,
including the unchanged police restore search and cook test, worker
retirement and memory recovery. See r44-tests.log and the earlier
r43-tests-survey.log for the original failure.

All 11 targeted shared tests passed, including dense peak admission,
batch cancellation, recovery of CPU and GPU credit and December bus
lines (r44-final-geometry.log). Offline placement_support compared
160,000 grid samples across 16 tiles using R11 landmarks with no fallback.
On 52_61 a single full build took 511.74 ms and support took 164.11 ms.
Reported world bytes increased slightly there (4,677,871 to 4,686,432).
The support path used more world bytes on 14 of 16 tiles. See
r44-support.log. This is a construction comparison only. Live native
promotion and end-to-end stall measurements remain open.

## Rebuilding the city inputs

* Use the original survey with scripts/rust-generate-stations.mjs. Its output
  is compiled into the native build. Preserve the matching railGrades.json.
* Run node scripts/rust-survey-lanes.mjs ORIGINAL --stage STAGE against an
  unused directory. Run node scripts/rust-december-crossings.mjs STAGE once
  on that copy before running node scripts/rust-prepare-passages.mjs --all
  --data STAGE --out STAGE. Check for 685 successful passage records.
* Regenerate the city service and stop banks against that same survey.
  The Windows packager checks the new bank hashes, counts and sign catalogue.
  Keep the original RGBA street-setts.webp for the joint mask.

### A map edition from start to finish, 23 December

The game knows each edition by its checksums, so a rebuilt map needs its own
files and entries. ORIGINAL is the pipeline's output, HOME a new folder that
will hold `praha_now` (STAGE below) and its banks. Order matters:

1. The pipeline ends with the ground meshes and then `road_grades.py`. The
   mesh for 69_52 needs `repair-sychrovem-tin.mjs` first; it accepts only
   meshes it knows, so inspect a new one and add its checksum and count.
   The meshes can be made on another machine if every mesh input matches.
2. `check-rails.mjs praha --data DIR --rail-only --write-grades FILE`. The rail
   heights read the road grades, so never run the two at once. Then run it
   again with `--heads --strict`.
3. `rust-generate-stations.mjs ORIGINAL`, after adding the edition to its table.
4. `rust-survey-lanes.mjs ORIGINAL --stage STAGE --part 1/6`, the other parts a
   few seconds later side by side, and once more without `--part`.
5. `rust-december-crossings.mjs STAGE`, once. Copy the `*.json` sign pictures
   from the previous edition's `native-frontage-art`. Then
   `rust-prepare-passages.mjs --all --data STAGE --out STAGE` (685 squares) and
   `rust-thin-passages.mjs --data STAGE --tile 76_39 --out STAGE`.
6. From STAGE: river boats, funicular (`--bank-only`, or it rewrites a source
   file), memorial lawn, Charles Bridge lamps. Bus and tram banks come from the
   new `buses.json` and `lines.json`; `rust-restamp-stop-bank.mjs` carries the
   stop signs over when their pictures have not changed.
7. Enter the new checksums: `models.rs`, `models/{boats,funicular,bus_service,
   stop_bank,road_signs}.rs`, `bus_service.rs`, `stations.rs`, `passages.rs`,
   `street_lamps/rails.rs`, `tile_sources/memorial.rs`.
8. Compare the extras (ferries, lines, shops, stops) with the edition people play,
   not only with the one it was built from: a winter timetable once dropped three
   ferries. New curves and lines can also pass a size limit in the game; watch the
   log for `exceeds` and `no job places`.
9. Check: the ignored tests `every_square_builds` and
   `every_square_keeps_its_street_rails` with SOP_TEST_PRAHA_DATA and
   SOP_ACTUAL_PRAHA set to STAGE, then
   `rust-look.mjs --sets old,new%HOME` for pictures of both maps.

## R43 native geometry admission, 20 December

The police restore fixture calls build_r1 with the default Shared profile.
It uses a 768 MiB cache and a historical scene. The Windows launcher selects
NativeFullCityCache49 through source_work_for_mode when Rapier R2 is enabled.
The browser and legacy R1 still use Shared.

The original 29-test worker run lacked an explicit map in the isolated
checkout. With SOP_SURVEY_DATA set to the December 17 map all 29 passed.
With R8's December 19 map 28 passed and the police restore case failed on
GroundBase at 262851 corners vs 262144. Keep r43-tests.log,
r43-tests-dec17.log and r43-tests-survey.log in r2-check. No relaxation
of the fixture or its memory assertions. The unchanged R42 Windows preview
already handled the larger survey at this location.

### Limits and accounting

* Native display growth now reserves space for the actual triangle and
  witness growth before choosing spare capacity. The old array, its
  replacement, other mesh arrays, kernel scratch and witness coexist
  within the assigned phase. Shared retains its prior growth request.
* Native staged and final ordinary components no longer inherit the
  append path's two-buffer corner cap. A moved raw component must fit
  the smaller of 64 MiB or remaining worker space after retained chunks.
  Preflight still charges mesh capacities, prior output, additional chunk
  headers, partition groups, index storage, lookup and replacement growth.
  Staging deducts the caller's live World, input, stairs, buildings, bores,
  sibling meshes and capture data, capped at 192 MiB for its child phase.
* Actual appends still pay for both arrays plus growth within 64 MiB.
  The retained partition cap remains 64 MiB. The 32 MiB capture budget,
  262144 unique indexed positions, one million native capture triangles,
  fine mesh cap of three million corners, polygon and TIN input checks,
  per-chunk splits and cancellation checks remain. Those limits bound
  separate work, lookup, indexing or untrusted input costs.
* The worker ceiling is still 384 MiB. Each active worker must acquire
  independent credit from the same cache, including simultaneous jobs.
  The second tile also needs the existing two-worker headroom reserve.
  No per-tile check assumes access to all physical RAM.

The six focused geometry tests in r43-geometry.log include exact chunk
comparisons, cancellation, constrained growth, the Shared refusal and a
780000-corner native partition. The latter succeeded at its quoted budget,
failed one byte below and failed when earlier output occupied the same space.

Ten additional tests in r43-extra.log check worker overlap, capture
limits, signed-zero preservation, cancellation and decompression bounds.

### Packaged police location check

Both survey42original and survey43native used survey43.mjs with
SOP_SOURCE_GROUND_WORK=1 at (-4191.708683119387, 2248.0276864637276),
fresh profiles, R2, DX12 960×640 and the December 19 survey. This exercises
the location and real physics, not a save/load or police mission replay.
Tile 52_61 metadata SHA-256 was
b5d050af2ce278c6f5a079bee23190363b388e340ea9044277133dd13060f87a.

All 73 GroundBase partition records matched as multisets. The 262851-corner
component had 11584140 B of input, 38213730 B of caller data and 46992108 B
of estimated partition storage. There were no prior chunks at that stage.
Total estimated phase overlap was 96789978 B (92.31 MiB). This is a
conservative allocation estimate, not the process working set. Both runs
finished 60 solves with six chunks, 141385288 B of reserved shape storage,
20880124 B of owned Scene storage and no missing or failed ground.
The start and end survey.json summaries were byte-identical.

## R44 traffic comparison with origin/main dc5366c3c

133615c89 applies to the shared Rust controller. Both use the sampled lane
path. Rust now merges joined pieces within 3 cm only in the scratch lane
for standing obstacles. Raw Route output, collision paths and limits stay
intact. Inputs above 64 pieces skip the quadratic pass. Narrow runs delay
cloning the Arc until keeping an edge. Rust already avoided string IDs.

Six paired release runs per version, 100,000 calls each on one sedan with
12 obstacle circles (three repeated four times), dt 1e-8 to hold the scene
nearly fixed. Medians in ns per Traffic::update, including setup inside
the controller, excluding graph and actor creation.

| Scene | Pieces at 28 m | Before | After |
| --- | --- | ---: | ---: |
| Synthetic sampled street | 11 → 2 | 1406.5 | 1001 |
| Poděbradská approach | 7 → 5 | 1296 | 1166 |
| Same approach, sharp exit | 7 → 5 | 1294.5 | 1167 |
| Petřínská from 52_61 | 11 → 1 | 1350.5 | 919.5 |

The query count is a separate probe. These microbenchmarks do not predict
frame time, gameplay stalls or typical city traffic costs. Local evidence
in r2-check/traffic44, r44-fresh-timings.log and r44-timing.json. Discarded
the first comparison because Cargo reused the same executable. Rebuilt and
checked different executable hashes before timing. Baseline and candidate
both fail heavy construction (Empty) and two-wheel courier colour on the
December survey. One surveyed minibus test ignored. Candidate passed 52
including the temporary timing case and two new lane tests, baseline 50.

## R43 driving admission trials

One Na Louži pass per setting, 960 × 640 DX12. Control, share, retention,
retention plus gap took 12.125, 10.589, 12.046 and 11.704 seconds.
Parking holds were 2522, 1845, 1657 and 991 ms. The share case never
granted a shared slot. Gap fired once but crowd holds returned (618 ms)
and total holds grew from 2276 to 2372 ms versus retention alone.
Same actor IDs and random state, different poses and some differing
parked counts. No reliable speedup. Leave SOP_PARKING_SHARE and
SOP_PARKING_GAP off. Local evidence in r2-check/compare43.jsonl.

## R42 startup tile retention while driving, 20 December

Launch play.cmd for ordinary play or Try-driving.cmd to set SOP_DRIVE_DONORS=1
for this process. Both use the R42 profile, the R40 station workaround,
the R8 map and service banks and the R11 models and audio. Leave R41
queue prediction off. This is a local Windows preview only.

At the first eight-second Auto cache trim, if the car is already moving
at 6 m/s or more, project its velocity for up to 12 seconds or one tile.
If this crosses a boundary, prefer the newly exposed two-tile view strip,
then adjacent ground for parking. Keep the existing shared-neighbour order
within each group. This only reorders completed private startup jobs before
the normal 384 MiB limit. It never schedules work, extends the 45-second
expiry, issues tickets or changes the live admission or pressure checks.
A turn after eviction can make the prediction wrong. There is no benefit
if the player waits until after the trim to drive.

### Evidence

Local r2-check runs used drive41settle.mjs 42 with fresh muted scripted
DX12 960×640 profiles, real Rapier, clear weather, seed 11 and
SOP_NATIVE_PARKING_TRACE=1. The control explicitly disables both trials.
Each run drove 189.28 m net on Na Louži, applied the handbrake, settled
with ground and physics ready, zero failed, missing or pending tiles and
exited cleanly. The endpoint, peak speed of 10.08 m/s, 1308 steps, 86
pedestrian IDs and final session RNG state after 183783 draws matched.

| Run | Driving wall s | Parking hold s | Crowd hold s | All held s | Tile build union s | Peak working set MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| drive42off | 12.202 | 2.395 | 0.597 | 3.836 | 3.623 | 3636 |
| drive42on | 10.402 | 1.411 | 0 | 2.112 | 2.220 | 3593 |
| drive42onB | 10.311 | 1.305 | 0 | 2.014 | 2.200 | 3591 |
| drive42offB | 10.478 | 1.615 | 0 | 2.495 | 2.932 | 3574 |

Both controls rebuilt 69_51 and 64_51. Both trials reused them. The
first control also rebuilt 63_55 for a different pedestrian placement.
The credit trace shows parking waiting on the 69_51 worker in both
controls. Two occupied workers still delayed parking in both trials.
Peak sampled GPU allocation was 2320 MiB in all four. Measurements do
not establish steady FPS, GPU execution time or improvements on other roads.

The trial runs matched each other on final pedestrian positions and
headings. One position differed from the first control by 1546 m.
The controls themselves differed in 19 positions. Only the first control
added parked home 64_54, with 3850 accepted vehicles vs 3728 elsewhere.
Keep this experimental pending consistent publication and actor replay.
Check braking, changes of direction, longer drives and memory pressure.

Run node scripts/rust-driving-holds.mjs TRACE... for individual worker
overlap and sampled fixed-step holds from step 60 through the trace end,
including the settling period. Driving wall time begins after boarding
and excludes settling. Each held frame labels the preceding sample interval.
Overlap does not prove a specific job blocked the car. The trace lacks
queue timestamps and worker generation IDs. Ambiguous matches remain
unassigned. GPU timings were unavailable. See compare42.jsonl, the drive
folders, r42-retention.log and r42-report-tests.log in r2-check.

## R41 driving queue trial, 20 December

Use play.cmd for ordinary play. Try-road.cmd sets SOP_ROAD_AHEAD=1 for
the same R41 profile. Both use R8 and R11 sibling assets and include the
R40 temporary rail workaround. No TypeScript or survey changes here.

The candidate ranks optional queue ties by projected lane travel, including
junction branches. It looks up to six seconds or 150 m ahead at 6 m/s or
more, with at most twelve edge visits. It holds no persistent graph pins,
adds no requests and leaves required work, admission, budgets and retirement
in place. Prediction is skipped under pressure, for destination loading,
and for queues with a protected render ticket. Reversal and braking discard
the old ranking on the next dispatch. Existing admitted jobs keep their
ordinary lifecycle.

Three release tests passed including all 51 sampled same-edge crossings in
tiles 68–70 by 51–53. This measures whether the destination was among the
candidates, without measuring false positives or a frame-time benefit.

Local evidence under r2-check includes r41-test.log, r41-build.log, drive41on,
drive41off and drive41settled. In the packaged DX12 scripted runs at 960×640,
the driver boarded on Na Louži, drove 189.28 m net at up to 10.08 m/s and
braked. All three reached identical coordinates and exited cleanly. The first
enabled run ended with three required tiles pending. The matched repeats
sampled until ground was ready and required and pending counts were zero.

| Trial | Drive wall time | Ground unavailable in step replies | Last input to settled sample |
| --- | ---: | ---: | ---: |
| Off | 12.059 s | 6 of 144 | 671 ms |
| On | 12.202 s | 6 of 146 | 33 ms |

Status polling is coarse and step replies are batched. Neither is a frame
timing. Both runs had zero tile or presentation errors. None of the 16
logged dispatches across the two enabled drives had a direct road match.
Nearby road tiles were already resident while the queue was filling the
outer view. No evidence of improved driving performance. Keep this disabled.
Next compare the predicted camera footprint against queued work and measure
actual changes to dispatch order before attempting a longer benchmark.

## R40 temporary station workaround, 20 December

Launch R40 with play.cmd. Keep the R8 and R11 sibling folders and their
asset inventories. The trial land cache and parking override are off.
R40 uses its own profile. No changes to the TypeScript or browser builds.

Native train and metro exits still require actual safe walker placement,
tracked finite pavement height, traffic and service reset and camera reset.
Skip the mass destination pedestrian relocation. Leave existing people
with their owners. Use the normal supported poses and city-life passes.
For 1800 simulation steps after each exit, drop an unfinished ambient
placement if its cursor yields for missing ground before committing.
The old person stays in place. A later update can choose another spot.
An explicit full scatter clears this grace period. Hospital and arrest
arrivals keep their regular path. The population may be sparse and RNG
and later actor identities can change. No guarantee of identical replay.
A blocked floor, real services or subsequent ordinary updates can still
cause waits. This temporary workaround supersedes the R38 trial for play.

Preserve the train39 failure. Skipping the initial pass alone left
an ordinary retry pending at tick 425. The next metro interaction
returned "city Source phase is preparing" and the process exited 0.
The R40 check used full38.mjs 40 train40 and verify40.cjs train40.
A single locked scripted DX12 run, 960x640 High, real Rapier, clear,
muted and fresh profile, reached Praha hlavní nádraží and Muzeum.
Fare 46, traffic released 39 at each exit, tracked walker heights
30.02 and 31.86 m, 170 and 495 unheld pedestrian poses respectively.
Walked 6.90 m and exited 0. Only recorded arrival hold was pavement.
First presented tick 330 to first presented 342 took 6.092 s versus
27.693 and 26.801 s in the earlier full38offA and full38off2 controls.
The scripted route through tick 1214 took 35.175 s including captures.
No long recovery, 1080p, audio or bridge-view qualification here.
Defer additional transfer experiments. Continue Plan 043 outside rail.

## R38 parking and pedestrian handoff, 20 December

Archived trial. R39 supersedes this work for play. The environment
switches were tested directly with the isolated package. All three use a separate R38 profile.

In 30 earlier train recordings, the first sample after placement at
tick 330 always had a 384 MiB reservation in the shared optional worker.
25 samples met or exceeded the soft CPU target. The two recordings
with sampled pressure in that gap, full31on2 and short37on, were also
the two that dropped to 34 residents at 342. A missed pressure sample
cannot rule out a shorter excursion. See history38.cjs.

The new parking loan trace connects the exact CPU charge at handoff to
the live parking job. With SOP_PARKING_TARGET=1 in Auto High, keep the
measured initial requirement when the full speculative parking loan
would reach or cross the soft target. Charge the real request and let
the existing worker request further credit for later phases. No change
to the maximum, parking recipe, required work, memory targets or graph.
The check runs on the currently charged bytes, including any idle loan.
Keep the full required request even when larger than available soft room.

Use full38.mjs with version 38. Same DX12 high 960x640 fixed-step rail
test as R37. Fresh muted profiles, real Rapier, clear weather, independent
game locks. The first full38off recorder stopped at tick 330 due to
undeclared lastNav. Keep failed38nav.mjs and its evidence. Remove the
unused assignment and repeat as full38offA. full38seed is an untimed
recording. Exclude 59_61 and compare every packet with R35 using
pins38.cjs. All 34 matched, totaling 133715277 bytes.

Each group runs parking control, trial, trial, control. Only the second
group enables land records. Intervals include scripted polling and
captures. Worker time is summed across jobs during the first hold.
Process and GPU peaks are MiB. The route covers ticks 330 through 1214.

| Run | Hits | First parking MiB | Hold s | Worker s | Route s | Total s | Process / GPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| full38offA | 0 | 384 | 22.924 | 21.778 | 68.435 | 113.405 | 4176 / 2320 |
| full38on | 0 | 384 | 24.261 | 23.037 | 58.548 | 103.297 | 4105 / 2320 |
| full38on2 | 0 | 76 | 23.272 | 21.943 | 66.617 | 111.608 | 4089 / 2320 |
| full38off2 | 0 | 384 | 22.027 | 21.767 | 68.171 | 113.248 | 4151 / 2320 |
| both38off | 42 | 384 | 19.49 | 18.895 | 64.588 | 109.622 | 4145 / 2320 |
| both38on | 42 | 384 | 21.852 | 19.846 | 63.974 | 108.891 | 4104 / 2319 |
| both38on2 | 39 | 76 | 22.288 | 21.128 | 61.422 | 106.262 | 4110 / 2320 |
| both38off2 | 40 | 384 | 20.505 | 18.841 | 62.266 | 107.008 | 4149 / 2321 |

| Run | p50 ms | p95 ms | p99 ms | Worst ms | Over 50 / 100 ms | Sim s per real s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| full38offA | 13.06 | 32.75 | 98.64 | 1317.96 | 87 / 28 | 0.215 |
| full38on | 13.97 | 35.77 | 98.22 | 2325.82 | 84 / 21 | 0.252 |
| full38on2 | 13.15 | 35.06 | 101.97 | 1336.39 | 87 / 39 | 0.221 |
| full38off2 | 13.14 | 34.34 | 107.70 | 1357.98 | 87 / 47 | 0.216 |
| both38off | 12.98 | 33.55 | 100.49 | 1351.48 | 89 / 34 | 0.228 |
| both38on | 13.19 | 35.13 | 98.37 | 1310.61 | 87 / 25 | 0.230 |
| both38on2 | 13.03 | 34.78 | 99.73 | 1274.26 | 86 / 30 | 0.240 |
| both38off2 | 13.03 | 34.10 | 106.91 | 1506.72 | 83 / 50 | 0.237 |

All eight reached both stations and exited cleanly. The smaller loan
was used twice each in full38on2 and both38on2. At handoff this saved
308 MiB of reserved capacity. Both38off2 reproduced the pressure signal
and 34 collision tiles. All other runs had 48 at tick 342. Full38on
had 2858 unpresented redraws in its worst interval during scripted
stepping. It never used the smaller loan. Pedestrian replay still
differs and the runs do not establish a reliable transfer speedup.
Keep parking and land trials disabled. See loans38.cjs and table38.cjs.

## R37 extended land trial, 20 December

Try-land.cmd enables the verified bank and SOP_LAND_EXTENDED for this
local preview. Keep R8 and R11 next to R37. play.cmd uses ordinary
generation. Both launchers use one R37 profile, separate from R36.

During a pedestrian wait the trial can serve CPU-required ground jobs,
including jobs that also prepare optional collision lookahead. The worker
still builds its own World, collision inputs and render chunks. Only the
final land family can be decoded. Separate physics and ordinary inputs
in the receipt hash. Exclude mandatory captures, initial model installation,
GPU demand, pressure, retry permits, donors, parking priority and dynamic
country. Use the existing worker reservation and retained-room check.
CPU-only describes demand at dispatch. Subsequent consumers can change.

The seed run wrote 35 records. Of these, 34 matched the independent R35
offline packets byte for byte (133715277 bytes total). Quarantine 59_61
under full37seed/unverified, outside the package. Its 2793337-byte packet
had identical source digest and length but six different bytes, all in
the last part, layer 65535 (tunnel depth). At two vertices the live
heights were 0.192 and 0.242 m lower. See delta37.cjs. Investigate the
depth_boxes inputs and ground samples before attempting any reuse there.
Keep the whole tile on ordinary generation. No survey edits in this trial.

Run full36.mjs with version 37 and a fresh directory per run. Use the
launcher scope and pins for on runs, unset SOP_LAND_BANK for off runs.
All measured runs use the same release executable, Rapier, DX12, muted
isolated profiles, fixed steps, clear weather and the game lock. Confirm
fare with Enter. Exclude full37seed and launcher preflight from timing.
The route includes probes and captures and uses ticks 330 through 1214.

| Run | Hits | Builds in hold | Hold s | Worker s | Route s | Total s | Peak process / GPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| full37off | 0 | 47 | 24.810 | 23.771 | 67.282 | 112.442 | 4101 / 2320 |
| full37on | 39 | 47 | 19.955 | 20.648 | 63.479 | 108.903 | 4092 / 2320 |
| full37on2 | 41 | 43 | 20.941 | 18.231 | 65.795 | 110.720 | 4132 / 2320 |
| full37off2 | 0 | 46 | 20.826 | 21.986 | 57.930 | 102.747 | 4150 / 2319 |

All four reached both stations, paid 46, walked over 6.8 m and exited
normally. All 195 reserved results in the hold were accepted. All 50
lookahead traces returned collision data. Hits include repeat reads
throughout the route. Read and decode took 144 and 152 ms in total.
Mean hold fell from 22.818 to 20.448 s. Mean route rose from 62.606 to
64.637 s. The second control beat both trials. No reliable journey gain.

Compare accepted single-build tiles with a single hit in each enabled
run and a consistent job type across all four runs. For 16 ordinary
jobs mean summed work fell from 6.402 to 5.246 s. For eight lookahead
jobs it fell from 4.453 to 3.772 s. All 24 improved on average. The
eight lookahead IR byte counts matched across runs. This checks sizes,
not collider geometry. Intervals without a tile build totaled 4.085 to
5.494 s. Reads accounted for about 0.8 s of this. The remaining gaps
include decoding and the handoff between choices.

The first pair shared IDs at 72/72 snapshots, with different poses on
69 from tick 359. The reverse pair differed on IDs at 17/63 from 834.
Even the two controls differed on poses at all 63 aligned samples.
All runs ended the first hold at 78290 draws. At tick 330 the controls
gave slot 1135 different streets from the same draw and 5978 edges.
Their first navigation installation difference was at position 24,
66_53 vs 65_57, before this worker trial became eligible.

Two additional short runs used short36.mjs and recorded navigation
snapshots to tick 366. origin-nav37.cjs checks the middle of the
starting graph using the revision from the relocation trace. Both
runs lost 66_52 before the boarding draw. Reconstruct the surviving
order after the first 2338 edges and before 3483. All five choices
in that interval out of 40 recorded samples per run matched the
survey street and ordinal. This excludes the unordered metadata
prefix and later destination additions. The full runs lack matching
navigation snapshots. Applying the same retirement assumption there
reproduces slot 1135 in both controls, but remains an inference.

Both short runs reached 69 collision-ready tiles while still on tick
330. With scatter ending, short37off retained 49. short37on dropped
to 34 wanted and ready, then wanted 49 with only 34 ready at tick 342.
One sample at 67.204 s shows memory pressure in short37on, between
pressure-free samples at 66.990 and 67.340. At 66.990 CPU charges
were 3424 MiB against a 3392 MiB target. The control also briefly
exceeded target. Do not infer the cache caused pressure or relax the cap.
At 342 there were 45 held actors vs 25. At 354 the graphs had 3927
vs 5025 edges. scripts/rust-transfer-order.mjs verified the individual
suffix choices but failed the equal-membership assertion. Preserve
order37-failed.log. By 366 both had 48 navigation tiles but 130 poses
differed. Check demand ranking and exact pressure transition before
reusing paid support across the handoff. No change to graph order here.

See report37.cjs, verify37.cjs, segments37.cjs, actors31.cjs, poses37.cjs,
prefix37.cjs and the run directories under r2-check. Cargo release
land_worker_record passed both tests for exact retained room, cancellation,
stale input, truncation, invalid vertices and indices. The placement_support
example built after codec extraction. Live cancellation and stable replay
remain open. Keep the trial opt-in.

## R36 live land trial, 20 December

Keep R8 and R11 alongside this local Windows package. Try-land.cmd
checks the executable and survey then enables the 18-tile bank for the
child process. play.cmd keeps ordinary generation. Both use the same
isolated R36 profile. No citywide coverage or general release claim.

Only a CPU-only pedestrian constructor can try a hit. Exclude active
capture, warm and donated jobs, dynamic country, pressure, parking,
retry and land deferral. Construct the actual World and chunks as usual.
Before land generation check the build and map scope, tile input digest,
prior work, profile and ordered cooked chunks. The scope covers the
executable, asset inventories, index and available survey tile files
in the 44-tile test set with one ring of neighbors (644 inputs total).
A changed scope disables the whole trial. This is a conservative local
check. Incremental neighbor invalidation and independent distribution
are still open. Trust the packaged script and pin list as local files.

A hit verifies the pinned receipt, file length and SHA-256, bounds,
indices, work and preparation limits. Charge packet plus decoded output
and 128 KiB scratch to the current worker. Attach the decoded parts to
the new World with the current source digest and actual retained bytes.
Keep the existing cancellation, publication and GPU flow. A miss drops
the trial buffers before ordinary generation. No changes to walk order.

The full36capture control missed the fare click again and stopped before
boarding. Preserve it. full36.mjs and short36.mjs use keyboard confirmation
for the 46 fare and station instead. Full36seed recorded eligible inputs
in an isolated directory using SOP_LAND_CAPTURE=1 and explicit .allow
files. All 18 packets (86213780 bytes) matched R35 offline bytes exactly.
The seed is excluded from timings. All four measured locked DX12 and
Rapier runs used the same executable, disabled R31 window, clear weather,
fixed steps and independent muted profiles. They reached both stations,
paid 46, walked more than 6.8 m and exited normally. Timings exclude
launcher preflight and include route probes. Hits include repeat reads.

| Run | Hits | Builds in hold | Hold s | Worker s | Route s | Total s | Peak process / GPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| full36off | 0 | 46 | 22.569 | 22.832 | 58.914 | 104.249 | 4124 / 2320 |
| full36on | 18 | 43 | 20.592 | 19.434 | 62.313 | 107.220 | 4117 / 2320 |
| full36on2 | 23 | 45 | 21.068 | 19.861 | 61.120 | 106.084 | 4139 / 2319 |
| full36off2 | 0 | 43 | 22.893 | 21.206 | 63.190 | 105.848 | 4162 / 2320 |

Mean first wait fell 22.731 to 20.830 s (8.36%). The eight comparable
single-build tiles all improved on average, from 3.863 to 3.154 s
combined. Mean route increased from 61.052 to 61.717 s. No end-to-end
win established. First pair agreed on IDs at 61/61 aligned snapshots
but poses differed throughout. Reverse pair differed on IDs at 17/65.
Even unchanged controls diverged on poses at 61/64. Keep opt-in.

short36miss supplied wrong pins only for 62_52 and 66_54. Neither hit.
Both workers completed successfully and 21 other hits were observed.
The test reached 366 and exited 0. Check r2-check/report36.cjs,
matched36.cjs, actors31.cjs, pins36.cjs and the individual run folders.
Test low-memory rejection, cancellation and longer play separately.

## R34 and R35 offline land meshes, 20 December

The optimized placement_support example can replay trusted same-build
static land meshes. It is an offline experiment. The game still uses
ordinary generation. No change to graph order, collision or GPU readiness.

Use the December R8 data and R11 public assets. Build sop-world with
landmark-assets and the placement_support example. Insert one of the
following after DATA --land --record and before --landmarks PUBLIC and
the tile IDs. An unused directory is required for the first command.

* --write-bank DIR writes one SOPLAND1 file per tile after fresh generation.
* --index-bank --read-bank DIR verifies against independently generated
  meshes and creates a new 88-byte lookup record per tile.
* --replay-bank DIR --promote tries the indexed file after deferred World
  construction. On miss, use the normal ticketed land promotion. Compare
  against --land --record alone for ordinary eager preparation.

The decoder checks tile, source digest, expected file digest, exact length,
indices, finite attributes, bounds, visibility bits, a 32 MiB record cap
and separate allocation limit. Writes and reads use little-endian data.
Round trips verified raw vertices, index order and all part attributes.
Checked cancellation, undersized budgets, truncation and stale identities.
r35bad verified missing, wrong-tile and byte-damaged inputs all fell back
and reproduced the original hashes. Keep r34records, r34promote, r34write,
r34read, r34read2, r35index, r35play and r35bad output and error logs.

For 50 December tiles, generating the deferred land family took 3.236 s.
In-memory decoding took 0.054 s. File reads and decoding took 0.114 and
0.111 s excluding index lookup. Disk cache was not flushed. Peak recorded
file plus array bytes for one tile were 19023732. This excludes the base
World and builder. The full indexed files total 135983536 bytes.

R35 ran reference, replay, replay, reference. Times in seconds cover the
entire tile build after source fetching, including replay lookup, hashing
and reading. Validation against reference and printing are outside timing.
Use node r2-check/check35.cjs to verify. r11ids.txt covers 50 tiles.
r35railids.txt is the union of 44 distinct tile IDs built during the first
pedestrian wait in the four completed R31 runs. It includes other consumers
and excludes repeat builds. Rail bank size was 164829560 bytes.

| Set | Reference s | Replay s | Mean saving | Faster tiles |
| --- | --- | --- | --- | --- |
| December | 16.656, 16.668 | 13.563, 13.643 | 3.059 s (18.36%) | 50/50 |
| Transfer | 18.883, 19.321 | 15.420, 15.533 | 3.625 s (18.98%) | 44/44 |

All geometry hashes matched, including ordered parts, materials by layer,
visibility and bounds. The original hashes include spare allocation capacity.
They differed on 38 and 30 tiles respectively. Keep both checks. Decoded
arrays reserve exact lengths. Replay prints base plus decoded array bytes,
not a complete live cache charge. Work and authored polygon counts on hits
are stored producer values. Hits never mint a publication receipt.

Before live use, authenticate a manifest covering all neighbor revisions,
settings, generator version and scope. Require full fallback for dynamic
or incompatible inputs. Charge key scratch, input, retained allocations
and original pins to the existing worker. Verify stale job cancellation,
memory pressure and promotion before live transfer and save replays.
These offline savings do not prove a shorter interactive pause.

## R33 offline walking paths, 20 December

TypeScript network.ts WalkGraph.add appends unseen edges in input order.
people.ts anywhere subtracts lengths in that order. Keep Rust insertion
order too. The R32 ID sort would change the selected edge.

The release walk_geometry example now accepts MAP EDGES --bench.
For the 47 World tiles in short32a at navigation revision 115, collect
unique walk records by ID, excluding trunk, primary, motorway and their
links. Use id, width and pts. r2-check/r33set0.json and r33set1.json
split these 5025 records at 2513 to respect the example input limit.
Each run verified ownership, source coordinates, width and dependency
revisions against the R8 survey. A decoded Polyline matched fresh length,
retained size and all 49497 sampled positions and headings bit for bit.
The release invalidation test passed including repeated vertices, stale
neighbors, corruption, truncation and changed width.

Both batches used 50 passes in each direction per mode. Time is ns per
edge, including allocation and drop, excluding file reads and validation
against the independent builder. The pair of banks took 1031122 bytes.

| Batch | Fresh | Decode with key ready | Build key and decode |
| --- | --- | --- | --- |
| 0 | 118.8 / 115.7 | 280.0 / 277.7 | 803.4 / 797.4 |
| 1 | 119.7 / 121.2 | 297.2 / 292.0 | 541.2 / 529.2 |

A fresh build of every path costs about 0.60 ms vs 1.44 ms with preloaded
keyed records and 3.36 ms including keys. No runtime bank enabled. The
large cost remains World preparation. See r33bench0.log and r33bench1.log.

## R32 transfer graph reconstruction, 20 December

Diagnostic build only. Use R31 for play. R32 adds a debug event on the
sop_native::residency target for paid payloads absent from the incoming
demand, even after scatter ends. An omission is measured before reconcile.
It is not proof of eviction or of memory pressure.

R31 reanalysis (report32.cjs) found all four completed routes used 5978
walking edges at tick 330 and reached 78290 session draws at scatter end.
At 342 the fastest run full31on2 had 34/49 collision tiles and 45 held
actors vs 48/49 and 25 held in each other run. The smaller graph observed
at 354 therefore follows an already divergent movement step. The earlier
logs do not identify the cause of the 34-tile state.

Two locked short32.mjs runs used version 32, clear weather, separate
profiles and SOP_SCATTER_WINDOW=1. Both reached 366 and exited cleanly.
First holds were 22.320 and 21.967 seconds. After scatter both requested
49 rows and reported no pressure. A omitted 16 paid worlds at revision
97 and B omitted 22 at revision 90. Neither reproduced the 34-tile case.
At tick 342 both had 48 ready tiles and 25 held actors. Poses matched at
342 and 354. By 366 sixteen poses differed despite 88486 draws each.

Run node scripts/rust-transfer-order.mjs DATA RUN_A RUN_B with the R8
survey and r2-check/short32a and short32b. Also checked short24a and
short24b, and all four cross-pairs. The fixture requires navigation.jsonl,
trace.json and native.log. Use the held revision from relocation samples.
Sampling the last snapshot for a tick can include later retirements.
An initial replay using tick alone found only 4403 of 5025 edges in R24.

At tick 354 these four captures share 47 tiles and 5025 walking edges.
The replay keeps the surviving 3548-edge prefix as a weight only. It
reconstructs the 1477 later edges from survey paths, continuous ownership
and observed installation order. All 61 draws into that suffix selected
the recorded street at the recorded index. First R32 difference was slot
1035 at the same draw, indices 4099 and 4086. Both streets are in 63_56.
The earlier part of the graph is outside this replay's verification.

In R32, 14/14 shared actor and draw pairs in this suffix picked different
streets. R24 differed on 2/16. Sorting the suffix by edge ID eliminated
those differences offline, including across all four cross-pairs. It
changes the original mapping for some draws. Do not enable it in live
play without checking actor outcomes, saves and Source ordering. No
frame-time or stall improvement is claimed for this diagnostic build.

## R31 pedestrian handoff, 20 December

Local Windows experiment. Keep R8 and R11 next to R31. play.cmd uses
ordinary settings. Try-window.cmd sets SOP_SCATTER_WINDOW=1 for its child.
Both use the same local R31 profile. Avoid switching during a session.

At a pending-to-ready transition, give the next pedestrian choice up to
150 ms to claim a worker. No sleep. Redraw and process existing work.
Keep active constructor requests and physics captures eligible. Stop on
physics CPU demand, scatter exit or a new pending request. Never refresh
the timer on an unchanged ready frame. Default behavior retains the
original one-dispatch handoff. No change to memory limits. Both standalone
timer tests passed (check31.log).

In R30, 7 and 6 CPU-only priority 1900 ground jobs fell outside recorded
choice tiles during the first hold. These jobs accounted for 2.238 and
1.905 s of worker time. Keep their demand intact. They can provide ground
for other consumers. Timings can overlap. A rough diagonal path replay
identified just one candidate build (62_62) across the available paths.
Four choices per run had no matching path in the older fixture. Keep
the existing coverage checks.

Run r2-check/full26.mjs with version 31 and separate test profiles.
report31r.cjs checks the completed runs. The first control full31off
failed before boarding. Click 7 at (103,81) left ticket selection open,
money unchanged. Destination was null at input 9. Process exited 0.
Keep the failed capture and assertion. Retried with unchanged inputs.
All four completed runs reached both stations, paid 46, walked over
6.8 m and exited cleanly. GPU peak 2320 MiB. Same locked clear-weather
DX12 route, fixed steps and real Rapier as R26. Times in seconds.

| Run | Builds | Overlay jobs | Hold | Worker | Route | Total | Peak process MiB | Walk edges at 354 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| full31on | 43 | 5 | 22.521 | 21.115 | 62.391 | 118.944 | 4263 | 5095 |
| full31off2 | 47 | 6 | 24.258 | 23.447 | 66.111 | 109.058 | 4143 | 5025 |
| full31off3 | 45 | 6 | 22.575 | 22.470 | 56.743 | 102.136 | 4123 | 5095 |
| full31on2 | 39 | 4 | 21.656 | 19.915 | 56.074 | 101.251 | 4103 | 3927 |

Mean first wait was 22.09 s enabled vs 23.42 s disabled. Mean route
was 59.23 vs 61.43 s but total including startup was 110.10 vs 105.60 s.
The two runs with 5095 edges differed by only 54 ms in first wait.
Do not infer a scheduling win. Investigate the 3927-edge cohort first.

actors31.cjs aligns by tick, arrival count and occurrence within tick.
At tick 425 repeated observations can differ even with equal arrivals.
All shared ID snapshots agreed. First pair differed in poses and random
state on 60/63 samples, reversed pair on 53/53 from tick 342. Controls
differed on 61/64 from tick 363. Keep this trial disabled by default.

## R30 ground mesh seams, 20 December

Local Windows trial. Use play.cmd with R8 and R11 alongside it. Keep
the optional donor cache and land deferral disabled. First transfer
stalls and pedestrian replay differences remain open.

Before comparing opposite half-edges, skip endpoints beyond the edge's
z interval plus one micrometre. A split needs a projection inside the
edge and a perpendicular distance at most 10 nanometres. Keep the exact
predicate, order, cancellation and full interval charge. No new allocation.

Same 50 December tiles and landmark inputs as R27. Each row brackets two
trial runs with reference builds. Times in seconds cover tile preparation
only. Digests, counts, CPU charges and reported work matched throughout.
The chunk digest includes positions, indices, materials and bounds.

| Replay | Reference s | Trial s | Mean reduction | Tiles faster |
| --- | --- | --- | ---: | ---: |
| Land | 17.286, 17.406 | 16.767, 17.127 | 2.30% | 28 |
| Render chunks | 17.270, 17.044 | 16.966, 16.634 | 2.08% | 34 |

Some tiles slowed down. In the chunk replay 62_64 took 56 ms longer on
average while 69_51 saved 38 ms. See r2-check/r30*.txt for individual
measurements. These totals do not predict the delay at a station.

Five release seam tests passed including near-collinear endpoints.
Two locked DX12 and Rapier trials used full26.mjs with version 30,
clear weather and separate muted profiles. Both completed the train,
metro, fare and walk checks and exited normally. See report30.cjs.

| Run | Builds | Hold s | Work s | Route s | Total s | Peak process / GPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| full30a | 44 | 23.940 | 21.899 | 70.864 | 127.277 | 4270 / 2318 |
| full30b | 44 | 24.508 | 22.155 | 58.775 | 103.169 | 4128 / 2320 |

Compared with the two earlier R26 runs with donor reuse off, mean first
hold rose from 24.04 to 24.22 s and mean route from 62.37 to 64.82 s.
Worker time fell from 22.98 to 22.03 s with one fewer build each time.
These historical controls cannot separate scheduling variance from a
regression. No demonstrated live speedup. Keep R30 experimental.

Pairing by walk count, full26off2 and full30a share 69 sampled ticks.
IDs differ on four, poses on 66 and random state on 59. For full26off
and full30b IDs match on all 69 but poses differ on 52 and random state
on 39. Arrivals match on all shared ticks. The two R26 controls also
differ on 17 of 62 ID snapshots. Resolve publication order and replay
before treating remote support as safe for normal play.

## R27 through R29 ground preparation, 20 December

Offline release replay of r2-check/r11ids.txt, 50 December tiles with
R11 landmark assets. The placement_support --land timer covers full
preparation. Land digests alone cannot certify rendered road geometry.
The order was reference, trial, trial, reference.

| Experiment | Reference s | Trial s | Tiles faster | Decision |
| --- | --- | --- | ---: | --- |
| R27 single-plane clipping | 17.130, 17.029 | 17.110, 17.083 | 24 | Reject |
| R29 x-sorted lowered ramps | 17.097, 16.963 | 17.194, 17.440 | 3 | Reject |

R27 passed 11 stair ground tests. Counts, land hashes, charges and work
matched. R29 matched except for eight extra bytes per tile and took 1.69%
longer. Neither patch is in the preview. Keep r27-rejected.patch and
r29-rejected.patch with their raw timings under r2-check.

R28 temporary timers located 7.359 s inside ground generation, including
3.359 s in the road loop, 2.518 s finishing terrain and 1.136 s clipping
terrain. A separate nested pass measured 2.252 s in refinement and 1.157 s
in emission across terrain and other batches. Both passes matched the
reference land records excluding time. See r28profile.err and r28finish.err.
The timers were removed. These are worker costs, not measured frame stalls.

## R26 startup tile reuse, 20 December

Experimental local preview. Leave SOP_REUSE_STARTUP_DONORS unset for
ordinary play. Set it to 1 only for measurement. Keep R8 and R11 next
to R26. The paired train route still pauses for more than 20 seconds.

Track only unmodified tickets from existing cold donors. On retirement,
the optional cache moves a CPU payload into a fresh temporary reservation
on the same ledger. The old ticket, GPU fence, physics and navigation
owners follow normal retirement. Exclude captured or deferred products,
dynamic country, replacement generations and pressure. Reuse once for a
fresh scatter request with a matching map, ground work profile and funded
worker. Never create demand. Cap at 12 tiles, 192 MiB and 45 seconds.
22 streaming tests passed including new credit and GPU retirement checks.

Run r2-check/full26.mjs with version 26 and an unused label. Four locked
clear DX12 runs with isolated profiles, real Rapier and fixed steps reached
both stations, paid 46 and walked 6.90 m. GPU peak 2320 MiB throughout.
report26.cjs checks the recorded trials. First hold and summed worker
time use native timestamps. Route covers tick 330 through 1214 including
probes and captures. Total also includes startup and shutdown.

| Run | Reuse MiB | Builds | Hold s | Work s | Route s | Total s | Peak working set MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| full26on | 131 | 44 | 24.273 | 23.239 | 67.218 | 123.996 | 4210 |
| full26off | 0 | 45 | 24.987 | 23.589 | 59.614 | 102.330 | 4136 |
| full26off2 | 0 | 45 | 23.090 | 22.380 | 65.123 | 110.654 | 4147 |
| full26on2 | 159 | 41 | 21.686 | 22.055 | 57.285 | 102.218 | 4115 |

Five and six reuse hits respectively. Mean first hold fell 1.06 s, but
mean route time was 62.25 vs 62.37 s. No reliable end-to-end benefit.
All four first holds ended at 78,290 draws. Poses matched through tick
354. After that, even the unchanged control runs diverged. Two IDs
differed at Muzeum between controls and in the second pair. Equal graph
sizes across trials still gave different fallback edges for slot 1035.
Keep reuse disabled pending repeatable publication order, exact population
checks, pressure, cancellation and longer gameplay tests.

## R24 and R25 pedestrian graph order, 20 December

R24 adds opt-in sop_native::people_fallback=trace. For a relocation
the only random calls inside the cursor are length-weighted fallback
and station pairs. Replay the reference subtraction on the same captured
edge slice. Record separately the actual published edge on completion
or the held candidate. No extra draws or retained graph snapshots.

Two R24 clear-weather replays used the same executable through tick 366
with common boundaries every 12 steps after boarding. In r2-check see
short24.mjs and short24a/b. Their 81 fallback draw pairs matched including
step, pass and actor slot. Ready results checked against the final sampled
edge in all 60 / 59 immediately completed chunks. The remaining 19 / 20
chunks yielded. Navigation revision 117 had the same 47 World tile IDs,
metadata IDs, 5,025 walk edges and total 132,644.62339924256 m in each run.

At tick 354, slot 1055 chose 29745838>309144268>0 in 62_56 in A and
1446059125>1446059127>0 in 59_59 in B with the same draw. Slot 1288
also exchanged those tiles. At revision 64 run A had installed 62_56
and one other ticket was queued. Run B installed 59_59 first. Both
had 5,595 walk edges by revision 66. Poses at 342 and 354 agreed exactly. Only slots 1055 and 1288
differed at 366 despite 88,509 session draws each. Slot 1099 used one
fallback in both. The earlier R23 extra retry was not reproduced here.

R25 tried request generation order only for pairs already queued outside
a city hold. short25a/b swapped two and four pairs respectively. The
first pause was 24.972 / 21.685 s against 23.601 / 24.391 s in R24.
At tick 354 the domains contained 5,025 / 5,133 edges. By 366 the
two R25 runs differed in 42 poses and ended at 88,509 / 88,486 draws.
Reject this policy. r25-rejected.patch holds the exact experiment.
Keep R23 for playable comparisons. R24 and R25 are diagnostic binaries.

Both R24 runs rebuilt 13 of the same previously built tiles for 7.818 /
7.875 s summed worker time. Seven were still resident at boarding. None
remained at the first civilian wait. Investigate private CPU reuse with
new admission and full accounting. Do not retain old navigation receipts,
physics state, or renderer resources. See r2-check/compare24.cjs for the
paired draw and pose checks.

## R23 pedestrian traces and visibility measurements, 20 December

Local Windows trial built from e02174bbc. Keep R8 and R11 siblings.
Land deferral remains off. The paired scripted routes used real Rapier,
960 by 640 DX12, muted test profiles and the game lock. Keep R20 available.

Both aligned23full and aligned23direct reached Praha hlavní nádraží and
Muzeum, paid the expected fare and walked over 6.8 m. The first hold took
22.938 / 23.957 seconds with 44 / 43 tile builds. Each observed 39 CPU-only
loads. Tile work was 22.005 / 21.837 seconds. Peak process working set
4114 / 4155 MiB, GPU 2320 MiB both. Elapsed with captures 113.448 / 110.042 s.
IDs at the saved arrival snapshots matched, poses and draw counts diverged.
The startup weather differed, so do not use this pair to claim a speedup.

The detailed aligned23a run hit the harness 4 MiB log bound at tick 420
and was terminated. Keep the partial log. short23b exited cleanly at 366.
Comparing their shared prefix, navigation revisions first differ at 342.
At 354 the cursor for slot 1055 yielded for support in one run only. Both
then used the same placement draws through the choice for slot 1099 on
2092351511>3223962345>0. Its cursor used two draws versus four. Slot 1100
then picked a different edge. All 271 update admission flags match through
365. Inspect indoor retries, weighted fallback edges and graph membership
before changing placement semantics. A support yield alone does not prove
a change of outcome. Do not infer bit-identical replay from arrival counts.

The vis23on/off pause-menu captures retained prior precipitation because
simulation time was frozen. Use street23on/off instead. Both started clear
at Ukrajinská with matching cameras, primary counts and triangle totals.
Each held view covers 180–209 frames. Values below are shortcut / direct
in milliseconds. Direct used SOP_DIRECT_WORLD_CHUNKS=1.

| View | Tests saved per sample frame | Median world encode | Median CPU | Frame interval p50 | p95 | p99 |
| --- | ---: | --- | --- | --- | --- | --- |
| Overhead | 4005 | 0.349 / 0.403 | 3.18 / 3.21 | 17.03 / 17.07 | 17.29 / 17.35 | 17.44 / 19.10 |
| Eye | 168 | 0.765 / 0.755 | 6.31 / 6.03 | 17.11 / 17.09 | 24.52 / 24.19 | 25.54 / 24.56 |
| Third | 168 | 0.769 / 0.774 | 6.54 / 6.27 | 17.16 / 17.12 | 24.85 / 24.31 | 25.51 / 24.64 |

Overhead pixels match exactly. Eye and third differed at 5 and 14 of
614,400 pixels respectively by at most one RGB level. Shadow and car
probe schedules differed. One pair suggests an overhead benefit and
possible street CPU regression. Repeat and check dense city, river and
flight before rollout. Keep the trial separate from the recommended game.

## Plan 043 first specialist integration, 20 December

The three isolated branches started from 062531850. Main integrated them
in order after R22. Source through 6f8fe3a8c is under test. Keep playing
R20 until matched live measurements are available.

* 97f9f4c27 reuses edge bounds within one pedestrian advance and adds
  optional sop_native::people_choices=trace diagnostics. All 38 ordinary
  crowd tests passed. All three native population tests passed with Rapier
  and landmark assets after setting SOP_TEST_UJEZD_DATA to the primary
  checkout's public/data/ujezd_now. Retain the missing-fixture failure in
  r2-check/r23-native.log alongside r23-native2.log.
* The separately run optimized survey test (r23-edge.log) used 925 edges
  and 2,400 draws. Shared topology took 226 microseconds to prepare.
  Indexed selection took 83–95 microseconds versus 1.565–1.616 ms scanning
  over six passes. This tests the existing index. It does not isolate the
  new bounds reuse or explain seconds of support waits.
* ac460dd2c adds offline walk records. The invalidation test passed.
  The December replay verified 117 requests on 70 edges across 91 tiles,
  20,685 bytes total. Cold built 70, warm reused 70 (r23-bank1/2.log).
  Runtime consumption and end-to-end timings remain open.
* 6f8fe3a8c skips individual visibility tests on fully offscreen primary
  pages. Both ordered visibility and uncertain fallback tests passed
  (r23-render.log). Compare against SOP_DIRECT_WORLD_CHUNKS=1 at matched
  cameras and inspect draw counts, frame tails and world encode time.

Next run the same locked route twice to separate the first pedestrian
draw divergence from streaming. Keep optional land deferral disabled.

## R22 remote pedestrian land, 20 December

R20 remains the playable recommendation. R22 is local and defaults to
eager construction. SOP_DEFER_PEDESTRIAN_LAND=1 postpones final land mesh
generation on eligible distant CPU-only scatter requests. Keep the terrain,
collision and placement inputs. Require ticketed promotion before upload.

In 50 offline December cases the retained land cost was 139,622,184 bytes.
Eager preparation took 17.250 s, deferred 14.076 s plus 3.210 s to promote
all. Digests matched, with 40 additional bytes per prepared tile and a
conservative 16 additional bytes after promotion. Checked refusal under
pressure and three stale cancellations before retry.

One locked train/metro pair in r2-check (aligned22a and aligned22off)
showed 20.951 vs 22.952 s first hold, 44 vs 43 builds, 4192 vs 4164 MiB
peak working set and 2320 MiB GPU each. Total elapsed including captures
was worse at 119.158 vs 104.049 s. The enabled run deferred 23 meshes and
never promoted one. Actor IDs, arrivals and fare matched, but poses and
draw offsets diverged after the hold. These runs differ in workload and
cannot establish an end-to-end gain. Test live promotion before rollout.

Plan 043 specialists started from 062531850. Integrate edge sampling and
choice traces, offline walk records and conservative render page bounds
separately from this trial. Keep builds and locked live checks serial.

## R21 train and metro placement, 20 December

Keep R20 for play. R21 was an eviction experiment only. Its isolated
patch, binaries, r21test-build.log and r21test-b-build.log remain in
r2-check. The first new test expected a renewal on zero overage. That
is a no-op. After correcting that expectation all 17 residency tests
passed. Reverted the trial because the following runs do not establish
gameplay equivalence or a reduction in duplicate work.

### Route

rail21.mjs used the R1222 railowners inputs with the December R20
launcher banks, fresh profiles, DX12 scripted 960 × 640, muted, fixed
clock 1796731200000, real Rapier and the shared game lock. rail20a took
24.020 s from the first blocked pedestrian choice at step 330 to clear.
45 tile builds covered 42 IDs. Rebuilding 58_64, 65_52 and 68_55 cost
1.287 s of worker time. The first had become an optional camera page.
The latter two were idle CPU worlds dropped during pressure relief.
The trial released the largest idle rows first within each existing
priority group, preserving funded demand and the same memory limits.

The original input replay spent unequal numbers of simulation ticks
waiting at each transfer. Only use aligned21.mjs for the paired route.
It replaces the long idle batches with waits through tick 425 and 1020.
Use that script as the record of actual waits. The numbered input files
show the original actions before substitution. Both versions ran S9
from Praha-Vršovice to Praha hlavní nádraží and C to Muzeum. All fixed
runs reached both stations, then walked 6.90 m through tick 1214 with
9954 left. The old beta station endpoint differs from this survey.

| Run | Tick 330 hold s | Tile builds | Retried builds | Prior prepared hits | Process peak MiB | Full run s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| aligned20a | 23.757 | 46 | 2 | 2 | 4218 | 114.837 |
| aligned21a | 21.742 | 42 | 2 | 6 | 4156 | 99.660 |
| aligned20b | 24.594 | 44 | 3 | 6 | 4160 | 111.829 |

GPU allocator peak 2320 MiB for all three. No dropped frames in the
trace recorder. railreport3.mjs uses the native clock and first people
request after reaching step 330. Do not mix wall and native clock origins.
The 4096 startup spans cover the first hold only. The table counts jobs
starting in that interval with 20 ms lead time. Full run includes probes,
captures and shutdown. Timing is not a promotion or qualification gate.

See rail21-results.txt, rail21-actors.txt and rail21-control.txt.
The 144 poses, IDs and random streams matched at boarding. All three
finished the hold at 78,290 draws. R21 and the first control agreed at
342, 343 and 354, then differed at 363. At draw 84,735 the recorded
retry edge differed with navigation revision 117 vs 118. The unchanged
controls already differed at 342. At both arrivals all runs agreed on
271 and 495 identities respectively but poses and draws differed.
Tile completion order, donor availability and held choices varied.
Do not attribute the timing difference to eviction policy.

### Support work and promotion

Run scripts/rust-placement-paths.mjs --transfer MAP with the three
aligned trace.json files in control A, control B, trial order. Pass
rail21paths.json to placement_support after --landmarks PUBLIC
--furniture --paths, followed by the unique missing IDs. All 117 live
owned edges reconstructed, including indoor and new actor requests.
13 retired or unowned choices were explicitly excluded. Legacy output
remained byte identical across the previous nine captures.

rail21compare.txt counted 152 requested path/tile pairs on 65 tiles.
142 contained a probe. 188,614 sampled positions included 629 fence hits.
All 65 compared without fallback, including 7,779 removal cases. The
full and support builds totaled 26.974 and 19.672 seconds before input
and digest costs. rail21extra.txt checks the four remaining worker tiles
separately. This is offline probe coverage, not exact live call replay.

rail21-candidates.cjs joins CPU-only loading samples to actual constructor
dispatches by generation, excluding warm jobs and physics captures.
Six of 21 distinct candidates in control A and seven of 20 in B later
showed coarse or fine imagery. For a first trial restrict to tiles outside
the three-tile camera ring around destination 60_62 in both axes combined
(Chebyshev distance greater than three). Of those with actual builds,
15 dispatches in A and 14 in B had no later sampled image demand. Their
offline build sums were 8.203 vs 5.792 s and 7.248 vs 5.098 s respectively.
This screen cannot authorize publication. Check other claimants at
dispatch and completion, retain support separately and require full
promotion for any new visual or physics demand. Verify later loads,
stale jobs and cancellation before enabling the shortcut.

## R20 land-use meshes, 20 December

The land family now emits upward normals directly, avoiding a normalized
cross product that was immediately discarded. Vertex compaction uses one
entry lookup. The key, authored order, original map and budgets stay intact.

Run placement_support DATA --land --landmarks PUBLIC with r11ids.txt.
The paired order was r20after1, r20before1, r20before2, r20after2.
Preparation totals excluding input gathering and digest calculation were
17.164, 17.314, 17.305 and 17.207 s. All 50 ordered digests, work counts
and retained sizes matched. The 37 faster tiles gave a small overall
reduction of 0.72%. The five Wilsonova tiles in this set averaged 1.538 s
before and 1.540 s after. Do not extrapolate to the train route.

### Interference before the first pedestrian request

The priority 2008 job was optional camera demand. The resume13c camera
eye maps to 60_62 with the survey origin and 250 m grid. Coverage::demand
uses tier 2 with radius 2 for the eye. Offset (-2,+2) gives 58_64 and
2000 + 4 + 4. The priority 1900 CPU overlay is confirmed in probe17f.
Neither is a placement request. Both later appeared in the navigation install queue.
The 134 install spans for 62_59 in resume13c took 0.60 ms total.
An attempt during city hold returns immediately. These are not 134
rebuilds. The queue order alone does not establish a causal link.

### Packaged Wilsonova trials

actors13.mjs used a separate copy of the station save for each launch,
High at 1920 × 1080 with the same population clock and normal audio.
All four exited 0 after passing step 180. No compiler or other game ran.
Times below are milliseconds from the CPU trace through step 180.

| Run | Crowd wait | Seven tile jobs summed | Step 180 | Frame p95 | Worst | Peak working set MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| resume13c | 2535 | 2303 | 24026 | 17.79 | 54.55 | 1434 |
| resume20a | 2502 | 2286 | 24028 | 18.24 | 41.82 | 1466 |
| resume20b | 2485 | 2285 | 23858 | 17.89 | 125.55 | 1456 |
| resume13d | 2502 | 2293 | 23838 | 18.43 | 53.82 | 1452 |

43 tile jobs, 11 held choices with matching random counts, 867 MiB
GPU allocator peak. All 330 poses and identities plus boarding state
and random streams matched at 23 common ticks in the four comparisons.
Crowd wait averaged 2.519 vs 2.494 seconds. Total time to step 180
averaged 23.932 vs 23.943 seconds. Two launches each cannot distinguish
a small speedup from noise. R20 retains a 126 ms outlier before simulation starts. The frame reports
6.19 ms of CPU work at step zero. With physics advancing, the worst
intervals through step 180 were 34.59, 31.83, 31.67 and 33.00 ms in
table order. The cause of the initial gap remains open. Compare the
working set on a longer trip. No change to memory limits. This is a local
preview, with R13 retained. The light support builder remains offline.

## R18 and R19 rejected trials, 20 December

R18 split long relocation edges into eight distance ranges on a miss.
All 38 selected crowd tests passed. One survey benchmark was ignored.
Every sampled position and normal fit the diagonal test envelope. The
live test failed gameplay equivalence. Keep rejected18.patch, resume18a
and the rejected binary as evidence only.

Wilsonova skipped 64_61, still requested 58_66 and added 59_57 later.
Navigation installation order changed. The first three common post-load
ticks with resume13a were 258, 298 and 311. At 258 the actor IDs matched
but the poses differed and session draws rose from 112,987 to 113,015.
The graph is captured again when a new scatter batch begins. The missing
tile may affect selection even when no placement point is on it. The
cause of the first divergent draw still needs isolation. An immediate
repeat of R13 matched both previous controls across nine shared ticks.
The R18 wait of 2.485 s versus 2.535 s in resume13c is ineligible.

R19 tested a compact first-use index for land mesh output. All 50
digests matched. Full preparation in r19before1, r19after1, r19after2
and r19before2 took 17.321, 17.198, 17.223 and 17.142 seconds. Across
the five overlapping Wilsonova tiles the original averaged 1.536 s
and the trial 1.565 s. Dropped the index. See rejected19.patch.

## R17 live placement queries, 20 December

In r2-check, probe17a and probe17f resumed Wilsonova directly. load17a
loaded it through the in-game menu from Pod Sychrovem II. All exited 0.
These are intrusive diagnostics. Keep R13 for play. At sequence 258 the
330 poses, IDs and random streams in probe17a matched resume13a and
resume12c. Both direct runs retained the same 43 jobs and 11 choices.

Run scripts/rust-placement-live.mjs on a JSON log with
RUST_LOG=sop_native=info,sop_native::scatter=debug,sop_native::placement=trace.
Feed its output to placement_support DATA --landmarks PUBLIC --furniture
--live QUERIES followed by each unique i_j. Use a short isolated run.
The two early logs lack shared fence calls. probe17f includes them.

* r17f.txt matched 187,459 calls in 119 productive retries across 33 tiles.
  There were 92,210 cells, 6,772 road calls and 88,477 fence checks with
  76 hits. 73,160 cells had published furniture and 96 nonzero contributions.
  The live indexed fence answers agreed with both local banks on this path.
  Neither a market hit nor an occupied doorstep occurred. This does not
  test stale publication, other owners blocking a query or fallen fixtures.
* r17load.txt matched 65,449 cell and road queries across 33 tiles.
* r17live.err and r17live-b.txt retain the model mismatch and seven
  MissingLandmark rejections. Compare the observed cold full tile first.
  Rebuild incomplete roofs with real landmark assets for the full and
  support comparison. Never admit a cold support tile on that basis.
* The interest trace in probe17f shows 62_59 was a CPU ground overlay
  addition, priority 1900, before scatter. Keep it. The origin of 58_64
  is unresolved. The second and third diagonal choices requested 64_61
  and 58_66 without a local cell, fence centre or road probe there.
  Verify narrower coverage against actual actors before relying on this.

## Pedestrian support with native furniture, 20 December

The earlier offline runs supplied no bin catalogue. That also omitted
the furniture site pass which can exclude building rows. The new
build_source_support_with_catalogue path runs the same producers as the
full tile with a shared catalogue. The old entry point stays catalogue-free.
A requested receipt must match its World, catalogue, source digest and
tile. The support worker retains and charges the standing-cell receipt,
including bin and fixed occupancy, and drops the other transient outputs.
This creates no render or physics readiness.

Run the placement_support example on R8 data with --landmarks R11_PUBLIC
--furniture --paths r11paths.json followed by the tiles in r11ids.txt.
The final r16detail run used Catalogue::from_map like the native game.
It checked half-metre cell centres across 50 tiles and matched standing
contributors and instance rows, transforms and locations. Of 5,809
occupied cells, 5,619 had no permanent contributor and 186 had overlap.
Removing individual contributors cleared 5,434 of 5,810 cases in the
furniture layer. The two Worlds agreed on the resulting raw and projected
grid values. Existing solid and nonzero-level checks also passed.
The 51 paths, 77,574 tile-local probes and 104 off-owner fence checks
still matched. All 50 tiles passed without fallback. Full builds took a
summed 17.495 s and support builds 12.686 s. The separate first trial
r16furn used direct decoding and sampled only the first removable row.

Three Wilsonova replays (r16wilson-a/b/c) used r15wilson-paths.json
and the seven recorded missing tiles. The four paths and 10,135 probes
matched each time. The grid covered 915 furniture cells and 946 removal
cases per run. Summed full/support milliseconds were 2267.89/1653.58,
2277.59/1647.54 and 2276.34/1642.68. A catalogue-free control also
matched the earlier path and fence counts. These are offline builder
times with the full builder first, not a measured live improvement.

NativeCrowd's placement query uses Ground::grid_at. Streaming checks
landmark readiness, active market occupancy and the current published
bench ticket before applying detached rows. A candidate receipt alone
is insufficient. The close facade doorstep overlay is separate in
overlay_cell_at and doorstep_at. Live checks for ticket replacement,
markets, doorsteps, fence indexing, moving obstacles, low-memory refusal
and promotion remain open. R13 is still the playable preview.

## Pedestrian support memory and roof detail, 20 December

The offline comparison now completes the original 50 tiles with no
fallback. R13 remains the live build. A support World cannot be promoted
by copying its readiness. Rendering must prepare a new complete page.

### Old Town 56_64

TileBytes includes the landmark outcome in the caller's byte count,
then moves it into World. The support worker now charges this once in
building preparation, together with the separate raw IPR buffer. Raster
admission counts the detached meshes and other live buffers using the
same accounting as the detail grid. Support with no bin catalogue skips
the 64 MiB reservation for a call that cannot occur. The input allowance
and final retained-size check stay in force. Shell preparation also
counts the prepaid input once.

The intermediate runs r15alias, r15bins and r15shell moved the failure
through bins to the shell. Even with corrected accounting, 132,296,427
live bytes plus 78,582,868 preparation bytes exceeded the 184,549,376
byte limit. The limit has not changed. The first atlas trial failed to
compile because the replacement itself is shared. Only after successful
validation and exclusive ownership of both replacement and model can
the support worker retire its decoded RGB pixels. It keeps the original
JPEGs, geometry, identity and roof queries. The draw path still requires
complete atlases. The next run (r15owned) reached the roof decoration
budget. The support shell now omits those draw chunks and retains the
ordinary surface and roof lookup producers.

### Results

With R8 data and R11_PUBLIC models, the r15roof replay matched source
digests, model geometry and JPEGs, ground, roof, levels, roads,
occupancy and 8,352 fence sections. All 51 recorded paths covered their
61 requested entries, with 77,574 tile-local probes and 215 fence hits.
All 104 off-owner fall tests agreed. The grid also compared 10,000
points per tile. The Old Town tile took 423.27 ms full and 368.52 ms
support. Reported retained World sizes were 116,716,207 and 47,514,351
bytes respectively. Support includes the fence bank separately. These
are partial payload measures, not process peaks.

Across the 50 tiles, support retired 102,236,160 bytes of decoded pixels
in aggregate. Full preparation totaled 17.202 s and support 12.357 s.
Across the 49 previously successful tiles the corresponding support
total fell from 12.897 s to 11.988 s. These single sweeps time the
builder only, full first. They cannot establish a live load improvement.

### Wilsonova subset

The earlier 50-tile list omitted two of the seven missing tiles in
resume13a. Reconstruct the four held retries with rust-placement-requests.mjs
and rust-placement-paths.mjs. Use their missing IDs as the example inputs.
Local r15wilson-a/b/c used the recorded order, reverse, recorded order.

| Run | Full ms | Support ms |
| --- | ---: | ---: |
| a | 2212.24 | 1590.39 |
| b | 2199.24 | 1594.43 |
| c | 2196.12 | 1613.72 |

Every run accepted all seven and matched 10,135 path probes across five
point-owning tiles. The grid exercised all seven. All 253 fence sections
matched. The path samples had zero fence hits, the grid had 115. Mean
summed preparation dropped from 2202.53 to 1599.51 ms (27.4%). Live
workers overlap, and a shared or visible consumer still needs the full
builder. Pending checks include moving furniture, door overlays, changing
resident fence banks, stale support and later full promotion.

All five focused release tests passed (r15support-tests.log), including
model accounting, one-byte refusal, cancellation, retained worker credit
and support fence offsets. The broader 51_64 input failure is separate.

## Pedestrian support fence replay, 20 December

The playable build remains R13. The offline SourceSupport path now
surveys mapped fences without allocating draw vertices or close hedge
meshes. It preserves per-material offsets, ordinals, vertex validation,
work limits and cancellation. A requested fence failure rejects support.
The World keeps its own standing bank. SupportWorld::retained_bytes
counts that bank after the transient packet drops. The worker also
charges the bank before allowing further preparation.

Run placement_support with the R8 data directory, --landmarks R11_PUBLIC,
--paths r11paths.json and the 50 tiles in r11ids.txt. Local r14route.txt
records 49 full comparisons and the existing 56_64 fallback. The latter
still hits OSM same paid worker remaining, a byte limit. The earlier
partial-raster work fix is independent. Check the shared model charge
and live raw IPR storage together before changing any admission logic.

Across 8,305 sections the complete native bank and lightweight standing
sections were byte-identical in ordinal order. On disposable Worlds,
104 sections blocked an endpoint outside their owning tile. Excluding
that owner removed its contribution. Publishing a fall by ordinal agreed
in both copies and a second hit could not reverse it. Of 104 points,
103 cleared and one remained blocked. This tests each owner separately.
Live indexed lookup across a changing cache and promotion after a fall
still need coverage. The 51 held paths covered all 61 requested entries
and 77,574 tile-local probes with 215 fence hits.

Across 49 comparable builds the full path took 16.922 s and support
12.897 s. Earlier R12 totals were 16.869 and 12.774 s. These single
sweeps give no evidence of a speedup from the fence change. The new
bank charge added 446,122 bytes to the old sum of retained World sizes.
This is a reporting correction, not a simultaneous peak or extra bank.

Twelve focused release tests passed, including support offsets,
cancellation and short memory. The isolated checkout lacks ujezd_now.
The actual Ujezd guard rail test was filtered out and the facade cache
fixture test was ignored by its existing annotation.

## R13 pedestrian worker handoff, 20 December

The first pair of unrelated jobs (62_59 at priority 1900 and 58_64
at 2008) was admitted without active constructor bounds. The diagnostic
run probe13a found CPU and optional GPU demand respectively, neither
a physics capture. This build leaves that interval unchanged.

A second gap had a different cause. Svatý Prokop occupies 64_63 and
65_63 in landmark-sites-e0af0444.json. After the first choice's tile
64_63 finished, 65_63 started as a CPU-only priority 100 job with the
old request bounds. The next request for 64_61 arrived on the following
redraw. A source build cannot take a second worker while another batch
is already running. The priority-zero choice had to wait.

On the transition from pending to satisfied during active scatter,
delay unrelated admissions for that one dispatch only. The next
redraw can pair the next choice and the landmark through the existing
two-loan rule. Physics CPU demand disables the delay and captures stay
eligible. No ticket, worker budget, geometry or residency rule changes.
The probe13b debug log confirmed the two dispatches in the same batch.
The temporary owner instrumentation was removed before building R13.

### Wilsonova direct resume

Same conditions and clock as R12. Fresh processes in the order below,
no compiler running, no scatter debug. actors13.mjs started extra status
sampling after three seconds of simulation, outside the step 180 timing
window. See summary12.mjs and compare13.cjs beside the trace folders.

| Trial | Step 60 s | Step 180 s | Crowd wait s | Frame p95 / max ms | Peak working set MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| resume12c | 22.085 | 24.237 | 2.902 | 18.11 / 53.76 | 1448 |
| resume13a | 21.752 | 23.870 | 2.519 | 18.75 / 65.95 | 1451 |
| resume13b | 21.705 | 23.856 | 2.518 | 21.71 / 82.64 | 1446 |
| resume12d | 22.236 | 24.404 | 2.886 | 17.99 / 130.05 | 1425 |

The 64_61 build started 513 and 514 ms into the second hold in R12,
30 ms both times in R13. The next pair started about 100 ms later
relative to its own request. Overall, mean crowd wait fell from
2.894 to 2.518 s (13.0%). Mean step 60 was 432 ms earlier and step 180
was 458 ms earlier. All four GPU allocator peaks were 867 MiB. Both
R13 frame p95s were worse. Treat this as a station load improvement
only. The first pair still occupies about 330 ms and full CPU world
builds still account for most of the wait.

All four runs accepted the same 43 tiles with zero reported failures or
stale results. All 11 recorded choices matched including request bounds,
residency, serials and draw counts. Across 20 distinct matching crowd
sequences after step 180, the 330 pose records (including IDs, appearance
and coordinates), random streams and idle boarding state matched exactly.
This did not exercise boarding a train, memory pressure or cancellation.
The pedestrian-only builder remains offline.

The packaged play.cmd launched with audio, captured four views at the
repaired road in verify13 and exited normally. Overhead and eye-level
views still show continuous pavement and wall. The bicycle angle and
street label issue remain. Two 315–316 ms frame warnings occurred during
this capture run, which is excluded from timed results. Native validation
here covered actual release runs. The full unit suite was not repeated.

## R12 terrain and land-use preparation, 20 December

### What blocks relocation

In the R11 Wilsonova capture a 767 ms relocation hold included a 704 ms
build of 65_50. The 651 ms request for three tiles ran two jobs together
before starting the third. Cutting dispatch time alone will not solve this.

In eight cold tile profiles, land-use meshes took 992 ms across all full
builds. Remote builds still need the same collision and walking queries.
The full path now queries the ground index before constructing the polygon
mask. The first ground chunk still validates all authored polygons. Subsequent
chunks skip mask construction when there are zero ground candidates.
The index and its cancellation and work checks remain active.

Run the placement_support example with --land or --chunks, followed by
--landmarks R11_PUBLIC and the 50 tiles in r11ids.txt. Each comparison
used the R8 map and R11 models, original, new, new, original. Times exclude
fetch, neighbour asset input gathering and digest calculation.

The four land trials took 17.581, 17.358, 17.352 and 17.564 seconds.
Land-use preparation alone averaged 3.505 seconds before and 3.284 after.
All 50 digests matched across 5,548 polygons, 6,212,130 triangles and
5,296 output parts, including order, visibility, bounds, vertex and index
bytes and retained sizes. The work counter dropped from 1,470,421,462 to
1,356,944,591. Temporary phase timers were removed from the game build.

### Rejected terrain trial

The row filter rejected terrace outlines outside the horizontal query
row. All 50 mesh digests matched, but with the land change already
included, total time was 17.367 and 17.341 seconds versus 17.575 and
17.476 before both. There was no clear gain over land alone. The extra
index is omitted. The first compile missed the raised kerb constructor.
It was corrected before measurement. See the rowtrial12 files locally.


### Packed terrain edges

The terrain seam builder now sorts 64-bit keys containing two vertex
indices and the original corner. It keeps the old comparator for small
meshes, large indices and constrained scratch space. Temporary keys
are dropped before gathering the open edge endpoints.

The paired 50-tile chunk trials took 17.579, 17.266, 17.340 and 17.557 s
in the same order as above. Combined mean preparation fell from 17.568 to
17.303 s (1.5%). The reference included temporary phase timers. Treat
this as an offline estimate. Forty tile means fell, ten rose. The largest
increase was 14.62 ms at 69_50. The 69_52 and 65_50 means fell 18.78
and 8.74 ms. All chunk digests matched across 16,503,222 corners,
4,562,296 vertices and 11,689 chunks. The sum of CPU sizes was
1,302,634,443 bytes, not a simultaneous memory measurement.

### Release checks

The packaged launcher ran with audio and exited with code zero. Captures
in verify12 show the repaired road from above and beside the wall.
The nearby bicycle still sits at an odd angle and the street label
shows a question mark. This smoke run overlapped compilation and is
excluded from timing.

All 23 focused release tests passed with landmark-assets (seam edges,
land use, ground subdivision, stairs and landmark cuts). This was a
filtered test run. The wider survey and fixture failures recorded in
R11 are still open.

### Wilsonova direct resume

Four fresh processes used the R12 launch arguments, R8 data and banks,
R11 models, a private copy of hand:1797726927829, 1920×1080 High,
audio, CPU diagnostics and population time 1797726927829. The game lock
serialized these trials after compilation. All exited normally. This
uses --resume, unlike the earlier in-game load. Times in seconds are
on the game trace clock through physics step 180 in scene 2. Crowd
wait sums intervals ending with actual_source_crowd_place.

| Trial | Step 60 | Step 180 | Crowd wait | Frame p95 / max ms | Peak working set MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| resume11a | 22.799 | 24.968 | 2.986 | 18.83 / 83.81 | 1435 |
| resume12a | 22.483 | 24.651 | 2.936 | 23.49 / 84.55 | 1450 |
| resume12b | 22.063 | 24.214 | 2.869 | 17.82 / 43.02 | 1457 |
| resume11b | 22.491 | 24.642 | 3.003 | 17.63 / 135.61 | 1459 |

The same 43 tile builds and 11 recorded choices matched in all four
traces, including serials, stations, bounds, phases, residency and
draw counts. The GPU allocator peaked at 867 MiB in every sample set.
The seven missing in-game pedestrian tiles took a summed 2.354 s vs
2.305 s of job time, including parallel work. Mean sampled crowd
wait fell 92 ms (3.1%) and mean step 60 was 372 ms earlier. With two
trials each, overlapping step 180 times and a worse p95 on resume12a,
there is no reliable general frame-time win. R8 remains available.

In every run 62_59 and 58_64 started during the first people hold
before 64_62 and 64_63. During the second, 65_63 started 29–39 ms
in and the requested 64_61 started 499–552 ms in. Trace the demand
owner and capture priority before changing scheduling. Timing alone
cannot establish that any of these jobs is optional. See resume12.mjs,
summary12.mjs, dispatch12.cjs and the four local trace.json files in r2-check.

The final release example reproduced all 50 land digests, 49 grid
comparisons and one fallback. On 51 recorded paths it prepared 61
requests with 77,574 tile-local probes and 215 fence hits. The first
invocation passed --paths before --landmarks and failed parsing a
tile ID (r12paths.err). The corrected run is r12route.txt. These
offline checks do not cover the full live roster or train transfers.

## R11 pedestrian queries and landmark geometry, 20 December

### Inputs and remaining refusals

The Rust placement table rust/assets/landmark-sites-e0af0444.json
lists 122 distinct model files. R8 included nine. R11 keeps those
nine and adds the 113 missing files (123,939,196 bytes). All 122
were checked against the TypeScript eea9ee1 source preview. Eight of
the original nine differ from the Rust checkout. LANDMARKS.sha256
describes the actual package. The existing runtime-assets.json lists
the base inventory. R11 uses the R8 city and service banks in place
and has a separate profile. No prior preview files were replaced.

The offline comparison now fetches authored landmarks with neighbours
and requests standing trees on both sides when --landmarks is set.
With only the R8 assets, seven of 50 support builds refused. The full
builder also reported missing landmark roofs on those seven tiles.
Supplying the missing models cleared six, including 62_59 and 71_55.

The original full build of 56_64 with the Rust models exceeded the
16,777,216 partial raster work limit. R11 tests each polygon edge once
per block of up to 64 cells, using the same crossing direction and
strict comparison. Holes subtract from their own footprint and existing
solids survive a cut. The limit is unchanged. Charges cover row cells,
polygon and ring visits, edges and up to seven comparisons per crossing.
Two focused release tests passed, including overlaps, holes, vertex ties,
block boundaries and refusal under exhausted work. The full build now
reports ready roofs. The lightweight build still refuses 56_64 at the
OSM worker budget. No fabricated readiness or larger memory loan.

Additional failures are preserved. The two older actual_square_five
and actual_tyn_whole tests stopped at missing fixture files in the
isolated checkout. The survey test surveyed_square_passages_and_five_landmarks_share_three_donors
with SOP_SURVEY_DATA pointing to the R8 map refused tile 51_64 at
57,921,656 bytes against 50,331,648 for terrain and level inputs.
That test uses Rust checkout models and stopped before the square.
See r11mask-tests.log and r11survey.log in the local r2-check folder.

### Measured walking paths

Reproduce from nine reports made by rust-placement-requests.mjs.
Use diag9d, diag9b, diag9c, local9a through local9c and load10a
through load10c. The tile list r11ids.txt includes controls.

    node scripts/rust-placement-paths.mjs MAP_DIRECTORY REPORTS... > paths.json
    cargo run --release -p sop-world --features landmark-assets --example placement_support -- MAP_DIRECTORY --landmarks R11_PUBLIC --paths paths.json TILE_IDS...

The standalone 50-tile run with package assets compared 490,000 grid
points on the 49 accepted tiles. Timed preparation was 17.43 seconds
full versus 13.20 seconds support. This single fixed-order replay
excludes fetching, model input preparation, checks and any later
promotion. It does not measure player wait.

The path replay checked 51 held relocation choices. It reconstructed
each live edge and verified its length and chosen point, then sampled
both sides at 25 cm intervals out to the full measurement reach, even
beyond early exits. All 61 missing tile instances built successfully.
53 contained sample centres. For these, 77,574 tile-local comparisons
matched, including 215 positive 10 cm fence probes. Eight requested
tiles had no such centres. This is insufficient to remove them.
The comparison omits cross-home fences, thin obstacle offsets, live
furniture and doors, final lane choice and actor identity. The runtime
still uses the full builder. Promotion, cancellation, stale jobs, low
memory, random sequence equivalence and the train journey remain open.

### Windows verification

The packaged launcher with a temporary local control port reached
Pod Sychrovem II with audio and exited with code zero. The separate
Old Town start reached the square at (-3218, 3130) and exited normally.
Four views were captured per start. Check verify11 and hus11 in r2-check.
The road remains continuous. The bike angle and street label remain
incorrect at the first start. Capture frames triggered slow-frame logs.

One R11 Wilsonova manual save check (load11a) at High 1280 × 800
reached display at 11.25 seconds, step one at 16.52 seconds and
step 60 at 20.79 seconds. The 575 valid destination frames through
step 60 had median 16.65 ms, p95 17.73 ms and worst 111.45 ms.
There were 44 builds, one repeat and a sampled peak working set of
3,215 MiB. Step 90 took 10.60 seconds from display, with 2.64 seconds
of population waits at steps 1 and 63, five held choices, seven missing
tiles and zero reservation failures. One sample cannot establish a live
speedup. Keep R8 as the default during further testing.

## R10 tile preparation and sun shadows, 20 December

### What the pedestrian requests cost

Across the six R9 captures, even a hypothetical path centreline with a
two metre margin still crossed 25 of the 30 missing tile requests.
Only three of 26 holds had no missing tiles under that approximation.
The actual walking queries can reach farther. Keep their support checks.
These counts include repeated tiles and are not estimates of saved time.

R10 speeds up the existing full builder. During exact mesh indexing a
four-byte scratch slot holds a fingerprint and a reference to the output
vertex. Each match checks all 44 bytes. After 32 probes the table falls
back to the original map. The normalized public path is unchanged.

Run the placement_support example below with --chunks after the map
directory and before the tile list. Compare identical release builds with
and without the lookup change. The 32 tiles include all distinct misses
from the six recordings and controls. Four runs in original, new, new,
original order took 10.906, 10.676, 10.668 and 10.823 seconds of full
preparation excluding fetch and hashing. That's about 1.8% faster in
this replay. All 32 per-tile digests and charges matched on every pass,
covering 10,133,001 corners, 2,891,668 indexed vertices and 7,452 chunks.
The aggregate charge of 686,515,054 bytes is a sum, not peak memory.
Ten focused chunk and render preparation tests passed.

### Sun shadows

R10 keeps the packed vertex and index buffers bound across compatible
world casters within one page. Other geometry starts with its own
bindings. Set SOP_DIRECT_SUN_STREAMS=1 before launching to compare
the original path. CPU diagnostics report sun_shadow_encode_ms and
sun_shadow_stream_reuses. The timing measures CPU encoding only.

The DX12 test dx12_shared_chunk_streams_match_local_slices passed.
It compares the complete 64 × 64 depth readbacks including culling,
a pipeline change and a second run of packed geometry.

At Pod Sychrovem II, stationary eye view at 1920 × 1080 with a clear
June afternoon, take the last seven seconds of each recording. Include
only frames with one sun pass. Reuse counts and draws are medians.

| Run | Samples | Draws | Reuses | Encode median ms | Encode p95 ms | CPU work median ms | Interval median ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sun10direct1 | 211 | 92 | 0 | 0.178 | 0.245 | 7.063 | 16.420 |
| sun10shared1 | 211 | 92 | 86 | 0.177 | 0.267 | 7.015 | 16.485 |
| sun10shared2 | 210 | 92 | 86 | 0.176 | 0.235 | 6.927 | 16.414 |
| sun10direct2 | 210 | 92 | 0 | 0.179 | 0.213 | 7.017 | 16.404 |

This saves repeated binding calls. The timings do not establish a
reliable frame rate improvement.

### Wilsonova save loads

Three ordinary audio launches per version from Pod Sychrovem II with
the same station save, CPU diagnostics and 1280 × 800 High. R10 used
its package directory and sibling R8 assets. Civil time and random
choices varied. The first table measures through step 60. The second
reports valid destination frame intervals from display to step 60.
Peak working set is sampled across the recording.

| Run | Scene ms | Step 1 ms | Step 60 ms | Crowd ms | Build overlap ms | Parking ms | Physics input ms | Builds | Repeat | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| local9a | 13603 | 16738 | 22593 | 968 | 813 | 1793 | 2909 | 41 | 1 | 3217 |
| local9b | 13210 | 16823 | 20323 | 2285 | 1995 | 1201 | 1784 | 45 | 0 | 3159 |
| local9c | 13201 | 15457 | 18456 | 1801 | 1543 | 1152 | 410 | 46 | 0 | 3109 |
| R9 median | 13210 | 16738 | 20323 | 1801 | 1543 | 1201 | 1784 | 45 | 0 | 3159 |
| load10a | 13757 | 19906 | 24473 | 1885 | 1483 | 833 | 4587 | 45 | 1 | 3387 |
| load10b | 9540 | 13101 | 22059 | 5904 | 5057 | 1817 | 2669 | 48 | 1 | 3127 |
| load10c | 12348 | 16940 | 22024 | 3603 | 3097 | 1084 | 2969 | 44 | 1 | 3239 |
| R10 median | 12348 | 16940 | 22059 | 3603 | 3097 | 1084 | 2969 | 45 | 1 | 3239 |

| Run | Frames | p50 ms | p95 ms | p99 ms | Worst ms | Over 50 ms | Over 100 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| local9a | 540 | 16.6 | 18.1 | 35.2 | 104.2 | 1 | 1 |
| local9b | 429 | 16.7 | 18.2 | 34.5 | 110.5 | 1 | 1 |
| local9c | 317 | 16.6 | 18.5 | 36.6 | 101.1 | 1 | 1 |
| load10a | 645 | 16.6 | 17.9 | 36.2 | 140.3 | 1 | 1 |
| load10b | 753 | 16.7 | 18.0 | 34.4 | 107.1 | 1 | 1 |
| load10c | 582 | 16.6 | 17.8 | 36.3 | 101.0 | 1 | 1 |

Step 63 can hold again. The first R10 trace stopped at step 79.
For a common checkpoint after that hold, compare all six at step 70.

| Trial | Step 70 after display ms | Population wait ms | Held steps | Requests | Live graph choices | Missing tiles | Failed reservations |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| local9a | 9707 | 1452 | 1,63 | 3 | 3 | 3 | 0 |
| local9b | 8148 | 3102 | 1,32,63 | 5 | 5 | 5 | 0 |
| local9c | 6339 | 2669 | 1,63 | 4 | 4 | 6 | 0 |
| load10a | 12755 | 3703 | 1,63 | 7 | 7 | 8 | 0 |
| load10b | 12685 | 5904 | 1,32 | 10 | 10 | 15 | 0 |
| load10c | 10393 | 4019 | 1,32,63 | 7 | 7 | 7 | 0 |

Step 90 after display took 13,018 and 10,727 ms in the two complete
R10 recordings. Population waits were 5,904 and 4,019 ms. Keep the
short trace in the step 60 and 70 comparisons.

This is a worse live result. Median time to step 60 increased from
20.32 to 22.06 seconds and the median population wait through step
70 went from 2.67 to 4.02 seconds. The R10 runs requested 30 missing
tiles versus 14 through step 70. All 24 R10 held choices in that
window were relocation retries on the live graph. Each missing tile
had an overlapping job and an accepted result. Those jobs reported
about 755 MiB in total across R10 versus 333 MiB across R9. These
are summed job sizes, not resident memory. Physics input waits also
grew. These
are different workloads, so this cannot isolate the cause. The small
mesh preparation gain is insufficient. Next, replay identical cold
queries with matching actor and draw sequences before comparing any
new support path. Keep the train transfer as a separate gate.

### Launcher check

Keep R10 beside R8. Its play.cmd uses R8's repaired map and prepared
banks with an independent profile. The launcher smoke with a local
test port reached play with audio and exited with code zero after
four captures. The road looked continuous overhead and at eye height.
The bicycle angle and incorrect street label remain. The log recorded
slow frames around capture. Exclude that launch from performance results.
Keep R8 as the default. R10 is an experiment.

## R9 pedestrian placement, 20 December

### What was holding the simulation

The existing actual_source_crowd_place label includes the population
continuation for pedestrians, traffic and several other services. R9
records placement_request events when the active owner or bounds change.
These include scene, session and startup draw counts, edge ID and serial,
path station, retry phase, integrated graph membership, map bounds, tile
residency, generation and landmark readiness. The trace is opt-in and
bounded to 512 changes within the existing 4,096 event cap. Same-owner
changes at identical bounds can coalesce. It does not record every draw.

Replay with node scripts/rust-placement-requests.mjs TRACE.json.
The report splits frame intervals at ownership changes. It joins tile
jobs and completion tickets by tile and time, without treating concurrent
activity as proof of exclusive use. Three Node tests cover ownership
changes, stale scenes, partial overlaps and incomplete histories.

Across three diagnostic Wilsonova loads, 13 holds overlapped retries
relocating existing pedestrians. All 13 edges were still present in the
integrated walking graph. Ten chosen positions were already in loaded
tiles. The full path checks asked for 15 missing tiles, including three
requests for tiles built earlier in those sessions. All 15 had an
overlapping build and accepted result. This accounted for 6.45 of 6.61
seconds of population waits in those captures. Step 63 matters here.
In diag9b it added 867 ms beyond the old step 60 window.

### Change under test

For a relocation retry on a path longer than 20 m with fresh pavement
measurements, check the selected station and the same twenty alternate
stations as the actual placement loop. Include the lateral reach and
two-metre margin at every point. Keep the original selection, attempts,
lane logic and random stream. Recheck freshness on resume. An expired
measurement still needs the entire path. This changes neither the
pedestrian count nor the collision and rendering readiness requirements.

A geometric replay of the original 13 choices found that 5 of 15 missing
tiles would still be needed if every measurement were fresh. This is
an upper bound on the opportunity. The diagnostic build did not record
freshness. Do not infer ten avoided loads from that replay.

37 crowd unit tests and five integration tests passed. The new test
crosses a bend with a repeated vertex, forces all twenty alternatives,
checks actor identity and verifies a held choice takes no more draws.
The separately invoked 925-edge benchmark passed for 2,400 draws.

### Lightweight world comparison

The offline placement_support example compares the original world and
the Source support builder on a 100 × 100 grid per tile. The input list
in support9ids.txt includes every missing tile from the three diagnostic
runs and five controls. Reproduce in the Rust workspace with

    cargo run --release -p sop-world --features landmark-assets --example placement_support -- MAP_DIRECTORY 58_65 62_61 69_52

The two builders agreed at 140,000 points across 14 tiles on terrain,
roof height, road presence, level heights, standing fence queries, walker
cells and crowd cells with two injected furniture states. There were
24,019 positive road samples, 34,748 roofs above ground, 171 nonzero
level height differences from ground and 1,253 positive fence probes.
Five more tiles refused the lightweight path due to missing landmark roof
inputs. The 14 timed builds took 4.54 s full and 3.20 s lightweight in
one fixed-order run excluding fetch. The World objects retained nearly
the same memory. These results do not cover every doorway, live furniture
change, neighbouring fence, landmark or renderer promotion. The runtime
continues to use full builds.

### Live trials

Same prepared R8 map and Wilsonova slot, High 1280 × 800, audio and
Rapier enabled. The first cold diagnostic run reached graphics readiness
after 24.4 s and timed out before the first gameplay frame. Kept diag9a
and extended the harness startup timeout for both groups. The successful
runs used automatic timing rather than a fixed simulation tick to open
the menu. Even with seed 11, different choices and tile sets are possible.
All diagnostic controls ran before the local retry group. Use the same
step 60 analysis as R8 and a second window through step 90 for later
placement holds. Peak memory is the whole-process high-water mark.

| Run | Scene ms | Step 1 ms | Step 60 ms | Crowd ms | Build overlap ms | Parking ms | Physics input ms | Builds | Repeat | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| diag9d | 11667 | 14154 | 21992 | 2636 | 2187 | 1867 | 3752 | 44 | 0 | 3146 |
| diag9b | 12423 | 15520 | 19074 | 217 | 148 | 2045 | 2592 | 41 | 0 | 3220 |
| diag9c | 13301 | 15237 | 19757 | 2853 | 2393 | 1234 | 34 | 47 | 1 | 3102 |
| Diagnostics median | 12423 | 15237 | 19757 | 2636 | 2187 | 1867 | 2592 | 44 | 0 | 3146 |
| local9a | 13603 | 16738 | 22593 | 968 | 813 | 1793 | 2909 | 41 | 1 | 3217 |
| local9b | 13210 | 16823 | 20323 | 2285 | 1995 | 1201 | 1784 | 45 | 0 | 3159 |
| local9c | 13201 | 15457 | 18456 | 1801 | 1543 | 1152 | 410 | 46 | 0 | 3109 |
| Local retry median | 13210 | 16738 | 20323 | 1801 | 1543 | 1201 | 1784 | 45 | 0 | 3159 |

| Run | Frames | p50 ms | p95 ms | p99 ms | Worst ms | Over 50 ms | Over 100 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| diag9d | 621 | 16.7 | 17.8 | 34.5 | 102.4 | 1 | 1 |
| diag9b | 402 | 16.6 | 17.9 | 35.9 | 139.7 | 2 | 1 |
| diag9c | 390 | 16.6 | 18.1 | 36.5 | 134.4 | 1 | 1 |
| local9a | 540 | 16.6 | 18.1 | 35.2 | 104.2 | 1 | 1 |
| local9b | 429 | 16.7 | 18.2 | 34.5 | 110.5 | 1 | 1 |
| local9c | 317 | 16.6 | 18.5 | 36.6 | 101.1 | 1 | 1 |

| Trial | Step 90 after display ms | Population wait ms | Held steps | Requests | Live graph choices | Missing tiles | Failed reservations |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| diag9d | 10975 | 2636 | 1,32 | 6 | 6 | 8 | 0 |
| diag9b | 8086 | 1118 | 32,63 | 2 | 2 | 2 | 0 |
| diag9c | 7056 | 2853 | 1,32 | 5 | 5 | 5 | 0 |
| local9a | 10073 | 1452 | 1,63 | 3 | 3 | 3 | 0 |
| local9b | 8598 | 3102 | 1,32,63 | 5 | 5 | 5 | 0 |
| local9c | 6673 | 2669 | 1,63 | 4 | 4 | 6 | 0 |

The shorter window produced a lower median reported population wait
(2,636 to 1,801 ms) alongside a slower transition to step 60 (19,757
to 20,323 ms). Through step 90 the population wait was 2,636 versus
2,669 ms. Step 90 after display took 8,086 versus 8,598 ms. This is
inconclusive. Keep R8 as the default. Do not extrapolate the early
window or geometric replay to a general speed improvement.

All 13 observed R9 placement holds across the complete captures were
still in the retry phase on long paths. The shortened Position request
did not account for any recorded waits. This cannot count how many
fresh requests succeeded without a hold. The next target is a cold
measurement requiring a distant tile. The additional offline run
support9local.txt compared 130,000 points on 13 tiles and refused
71_55 for missing landmark roofs. The same 72_53 tile occurred in both
offline sets. Further work needs a matched replay of the actual walk
queries, including mutable objects, cancellation, promotion, admission
limits, and the original train journey.

### Local launcher

R9 is experimental. Keep its folder next to R8. Its play.cmd reads
the R8 map and assets and creates a separate profile. The six timed
runs used that same map from the R8 working directory with isolated
profiles, with the respective executables selected directly. An extra
smoke through the R9 launcher and monitor, using a local test port,
reached normal play at Pod Sychrovem II, captured four views and exited
with code zero. The monitor recorded backtraces enabled and slow frames
during the screenshot sequence. No forced crash test was performed.
The test-only profile and captures are in verify9. The original profiles
and the R8 package were not changed.

## R8 Windows and local web previews, 20 December

### Pod Sychrovem II

Use the new isolated map copies. The original survey and earlier previews
are unchanged. Both clients read the same repaired 69_52.tin.bin.gz.
This is a local correction for the 19 December survey. It is not a general
terrain generator fix and will need review if the original mesh changes.

At the end of the wall the triangulation recorded high ground intruding
onto the low road and repeated alternating heights on the bank. Fit a low
street grade, retain the raised terrace, and ease the bank into the lawn.
The repair changed 110 heights, preserving every horizontal position, side
ID and breakline. It introduces no per-frame processing. The road test
samples four parallel lines across 12 m at 10 cm intervals. The largest
jump on the worst line fell from 89.1 cm to 5.0 cm. These are terrain
reads, not vehicle suspension measurements.

Reproduce with Node 24, an original input and a new output file. After
checking, install the output as tiles/69_52.tin.bin.gz in a separate
praha_now directory. Both scripts check the input or measured defect.
The repair refuses a different source digest or an existing output.

    node scripts/repair-sychrovem-tin.mjs ORIGINAL OUTPUT
    node scripts/check-sychrovem-tin.mjs ORIGINAL OUTPUT

The local web reference is main-eea9ee1 at 2a9d01620, based on eea9ee1b1.
It runs with the copied survey and no scene overrides. Open the separate
Play-TypeScript-R8.cmd in r2-check to serve the web preview locally.
The launcher depends on the surrounding project and its Node dependencies.
The Windows preview starts with play.cmd, with a separate profile.

The Rust performance changes are on codex/rust-placement-trial at 298e18a2f.
The local Compare-R8.html beside the preview folders switches between
original and repaired images. Inspect the base of the wall and the road.
Props, HUD, time of day and weather vary between captures. The Rust
bicycle still stands at an unlikely angle and the street label shows a
question mark. The two versions differ in the upper wall detail.

### Engine work

- Terrain assembly now uses the constrained triangulation's existing
  opposite half-edges to propagate side labels. This removes a temporary
  tree of directed edges and its duplicate inserts. FIFO propagation,
  work accounting and cancellation points are preserved.
- Integrated the scoped Plan 043 walking-network index, indoor rejection
  shortcut and tests from the local rust-main-7a00574 experiment. It
  retains the scan around floating-point boundaries and at work limits.
  A stale measurement still needs support. Actual placement still checks
  readiness. Other worktree changes are not included.
- 120 survey tiles and 1,152,368 triangles gave identical per-tile hashes
  of vertex indices, side labels and kept/lost constraint counts. One
  release comparison took 1,577 ms before and 792 ms after for terrain
  assembly alone. Five terrain tests passed, including bitwise sampling.
- Side and placement requests use each path segment's normal and both
  endpoints. Keep the two-metre margin, thin-wall allowance and the old
  outer limit. A six-tile survey of 948 distinct raw walking IDs found
  35 smaller tile sets, 1,295 to 1,256 tile intersections before caching.
  This estimate in bounds8.mjs uses the raw paths before graph filtering.
- 36 crowd unit tests and five integration tests passed. The first run
  lacked the local index fixture. After tightening the request the old
  rectangle assertion failed. Kept its outer limit, checked the exact
  new rectangle and retained all recorded probe and actor assertions.
  The separate 925-edge, 2,400-draw test matched the scan. Across six
  passes the indexed path took 85–95 microseconds versus 1.57–1.75 ms.
  Building the shared topology took 220 microseconds. The additional
  cumulative lengths occupied 7,400 bytes.
- A failed 56_64 build in the first trial led to a missing prepared
  memorial bank for the December survey. Regenerated it with
  scripts/rust-prepare-memorial-lawn.mjs. The older source digests remain
  supported. Both memorial tests passed and the full builder now loads it.

### Pedestrian support experiment

The smaller CPU builder matched 2,500 ground reads per tile on seven
tiles. Across two builds per tile the timed portion took 4.72 seconds
versus 6.87 for the full builder. File reads and initial preparation are
outside these timings. Four other tiles refused the lightweight path due
to missing landmark roof inputs, including 56_64. The full builder remains
active. Check roofs, barriers, actor changes, admission and later promotion
before substituting any reduced world. Local evidence includes support8c.txt,
support8d.txt, tin8pre.txt, tin8post.txt and crowd8finalbench.log in r2-check.

### Wilsonova save loads

The first six runs alternated order by pair, R7 then intermediate R8,
intermediate then R7, R7 then intermediate. Both used the R8 directory
with the same repaired survey, real Rapier, audio, services, isolated saves
and the same saved slot. Runs last8a through last8c use the new bounds and
memorial bank, before the Charles Bridge data correction. Windows cache state was uncontrolled. The start menu was
driven by elapsed time, so arrival choices and work vary. Medians are
descriptive. The train trip and 1080p qualification remain open. All runs used High at 1280 by 800.

Run node scripts/rust-placement-waits.mjs with the trace.json paths
to reproduce waits8.json. Times start at the transition redraw gap and
end at the first displayed destination frame at or beyond step 60.
Attribute intervals to the reported wait at their end, excluding the
first destination redraw and the step 60 frame. Count successful tile
builds started in that window. Overlap is the union of build spans during
pedestrian waits. A matching tile result gives a possible generation
only for an unambiguous single build. Queue entry time, exact blocking
edge, time needed by other consumers and GPU completion are unresolved.
Peak process working set covers the whole run. Frame intervals include
the first destination redraw and end before step 60.

| Run | Scene ms | Step 1 ms | Step 60 ms | Crowd ms | Build overlap ms | Parking ms | Physics input ms | Builds | Repeat | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| p7a | 13116 | 15307 | 21123 | 2902 | 2436 | 1530 | 1639 | 43 | 1 | 3180 |
| p7b | 12659 | 18556 | 25178 | 3787 | 3109 | 1450 | 3896 | 46 | 1 | 3321 |
| p7c | 10134 | 15427 | 19322 | 2735 | 2334 | 1185 | 3478 | 41 | 0 | 3117 |
| R7 median | 12659 | 15427 | 21123 | 2902 | 2436 | 1450 | 3478 | 43 | 1 | 3180 |
| p8a | 13293 | 16221 | 23109 | 3787 | 3002 | 1084 | 1535 | 51 | 0 | 3284 |
| p8b | 13272 | 16873 | 23243 | 5045 | 4266 | 1200 | 1801 | 51 | 0 | 3261 |
| p8c | 14468 | 19243 | 22826 | 2402 | 2082 | 717 | 3369 | 46 | 0 | 3271 |
| Intermediate median | 13293 | 16873 | 23109 | 3787 | 3002 | 1084 | 1801 | 51 | 0 | 3271 |
| last8a | 10921 | 14674 | 21140 | 2485 | 2272 | 500 | 5171 | 41 | 0 | 3209 |
| last8b | 12414 | 16285 | 18922 | 784 | 641 | 1049 | 2937 | 41 | 0 | 3200 |
| last8c | 11588 | 15590 | 17865 | 751 | 658 | 983 | 2719 | 40 | 0 | 3090 |
| R8 median | 11588 | 15590 | 18922 | 784 | 658 | 983 | 2937 | 41 | 0 | 3200 |

| Run | Frames | p50 ms | p95 ms | p99 ms | Worst ms | Over 50 ms | Over 100 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| p7a | 476 | 16.6 | 18.3 | 35.1 | 181.4 | 2 | 2 |
| p7b | 754 | 16.6 | 17.9 | 35.4 | 110.6 | 1 | 1 |
| p7c | 554 | 16.6 | 18.2 | 35.0 | 101.8 | 1 | 1 |
| p8a | 592 | 16.6 | 17.9 | 35.9 | 140.8 | 1 | 1 |
| p8b | 601 | 16.7 | 17.9 | 34.7 | 139.2 | 1 | 1 |
| p8c | 504 | 16.6 | 18.4 | 36.3 | 100.5 | 1 | 1 |
| last8a | 616 | 16.6 | 18.0 | 34.1 | 107.2 | 1 | 1 |
| last8b | 393 | 16.7 | 18.1 | 34.9 | 131.0 | 1 | 1 |
| last8c | 379 | 16.7 | 17.7 | 35.2 | 141.1 | 1 | 1 |

The intermediate build regressed. Its three trials had a median 51 tile
builds versus 43 with R7. One build of 56_64 failed on p8a. A zero-byte
62_64 span on p7b had no recorded failed reservation. Both traces remain
in the comparison. The tighter request group had zero failed reservations
and zero repeated builds. Its pedestrian waits ranged from 0.75 to 2.49 s.
Median time to step 60 improved by 2.20 s, while step 1 took 0.16 s longer.
Each tighter run still had one frame over 100 ms. Peak working set varied
from 3,090 to 3,209 MiB. No claim of a steady FPS or memory improvement.

During the three tighter runs, worker builds overlapped 3.57 s out of
4.02 s of pedestrian waits in total. Installation on the sampled frames
accounted for about 99 ms. Confirm the triggering path and ownership of
each distant tile before changing cache policy. The paired trials use
different sets of edges and cannot establish how much each change saved.

### Old Town startup

The first additional start at (-3188.84, 3055.67) stopped before frame
one on a Charles Bridge parking furniture digest check. See hus8/run.log
and trace.json. The required deck outlines changed on 53_64 and 54_64
since the previous deployed survey. Exported the three bridge tiles from
the prepared R8 directory using the original TypeScript clipper. All three
metadata hashes were checked against the packaged files. Earlier surveys
retain their original boundaries and the runtime still checks exact bytes.

    node scripts/rust-source-charles-lamps.mjs --dec19 PREPARED_MAP --write
    node scripts/rust-source-charles-lamps.mjs --dec19 PREPARED_MAP --check

The packaged executable adds the bridge input fix at 82cbde3f5 to
298e18a2f. The Old Town retry rendered four views and exited normally.
Tile 54_64 built successfully. The game snapped to a walking start near
(-3218, 3130). Pod Sychrovem II passed again in snow. Compare-R8.html
uses the earlier rain captures for a clearer view of the grass. See
road8bridge and hus8b in r2-check for the last captures. The tests ran
the packaged game with play.cmd flags, CPU diagnostics and temporary
save directories. They exercised the native executable directly and
did not retest the monitor or simulate a crash.

A final Wilsonova smoke on this exact binary (bridge8a) reached first
display in 11.07 s, step 1 in 14.65 s and step 60 in 17.22 s. Pedestrian
wait totalled 1.15 s, parking 1.00 s and physics inputs 2.22 s. There were
37 successful builds and no repeats. The worst frame was 133.5 ms.
This is one additional sample outside the three-run comparison.
All three final launches ended with zero missing required tiles and no
recorded failed reservations. These are short local checks only.

## R7 Windows preview, 20 December

### Display controls

Pause, open Settings and choose Graphics. Graphics level now opens the
preset controls with a click. The first activation from Auto selects the
current tier manually. Further clicks cycle the levels. Left and Right
stop at the ends. Shadows and Surfaces have separate entries. Smooth
edges (MSAA) is accessible directly on the graphics page.

The old menu hid the levels page behind Left on a row called Graphics.
Enter opened shadows and Right opened surfaces. Those keyboard shortcuts
remain. The preset row now shows the requested tier while it is being
prepared. Wait for the change to finish before choosing another level.
Some switches on R6 took about 15 seconds. Texture changes can still need
a restart. The capture path reads the resolved game picture. A screenshot
cannot by itself establish the physical sample count.

### Pod Sychrovem II

Reproduced at 50.05956 N, 14.46568 E in tile 69_52. The browser test used
main eea9ee1b1 with the original survey, winter, High and a 1280 by 800
canvas. Walk to local (5.80806, -10.15493), face 247.084 degrees and look
down 20.05 degrees. Rust uses -2.74163 and -0.35 radians. Compare
tsdegrees/eye.png and road7/road1.png in the local r2-check evidence.
Time of day and lighting differ. Both have a torn bank and broken wall.
Rust also exposes a large opening across the road. Check the step wall
and road heights against the corresponding terrain cuts before editing
the survey. The top-down view alone does not expose the failure clearly.

All 14,595 original JSON tiles matched their nativeSurveyInput SHA-256
receipts in the R6 city used for R7. The parsed indexes matched too.
The native package adds lane, terrain, paint and other derived data.
No regeneration of the copied survey was indicated.

### Quick verification and limitations

40 focused settings tests passed, including disabled input, requested
preset feedback and the direct MSAA control. A scripted pause mid-step
during police air surface preparation kept edits blocked for over 30 s
(gclick7m). The test was stopped. Resume play briefly before trying
again. The final hint explains this in English and Czech. No physics or
graphics safety gate was bypassed.

A scripted pointer run after a completed step opened Graphics level,
selected High from Auto, then Medium. Arrows selected Low, Medium and
High. Physical samples were 4 on High and 1 on Medium and Low. Ultra
failed on a missing facade number in that run (gready7). R7 includes
the prepared native-frontage-art directory from the local menu preview.
The shop catalogues matched by SHA-256. All 28,728 artwork files passed
label key and font/source profile checks or decompressed print digest
checks. FRONTAGE-SHA256.txt covers that directory, including its index.
Use the same bank only with matching shop ordinals and artwork profiles.
Coverage outside this route is unqualified.

The final build switched from High to Ultra at 4 samples (gultra7).
Toggling AA there exceeded the 20 s control timeout. Do not treat
graphics changes as instant. A busy transaction can reject captures.
The scripted pointer tests require muted audio. Ordinary launch and
station runs use the normal audio path with isolated test saves.
The timing batches preceded the final hint text and frontage addition.

From manual High the AA button changed 4 to 1 to 4 physical samples
without restarting, taking 337 and 339 ms (gaa7). The Surfaces button
opened Materials. The final ordinary game run (road7) reached gameplay,
captured four views and exited normally. The road opening remains.

### Station save trials

The first experiment (hand1–3) held already paid CPU tiles through the
first placement handoff for at most three seconds. Later requests rebuilt
tiles 6–8 seconds after display. The final build (warm1–3) permits reuse
for up to 12 seconds after the private restore ends, including gaps
between placement passes. It requires Auto expansion, spare worker
capacity and memory below targets. It starts no speculative builds.

Seconds from the same Wilsonova save load except for the last two columns.
Waits sum frame intervals classified by consumer_wait after the destination
appears and before physics step 60. The first display interval is excluded.

| Run | Scene | Step 1 | Step 60 | Pedestrian wait | Parking wait |
| --- | ---: | ---: | ---: | ---: | ---: |
| hand1 | 14.25 | 19.00 | 23.54 | 2.95 | 0.87 |
| hand2 | 11.02 | 15.79 | 18.49 | 1.44 | 0.63 |
| hand3 | 12.66 | 15.47 | 23.98 | 5.25 | 1.80 |
| warm1 | 15.16 | 18.26 | 23.59 | 2.67 | 0.57 |
| warm2 | 15.48 | 20.10 | 24.14 | 2.69 | 1.10 |
| warm3 | 13.66 | 16.32 | 20.56 | 2.32 | 1.15 |

R6 stone1–3 had five repeat builds through step 60, all after display.
R7 warm1–3 had one, before display. Median pedestrian wait fell from
3.35 to 2.67 s. Median physics source/bin wait rose from 1.79 to 2.84 s.
Median step 60 rose from 21.76 to 23.59 s. These separate batches had
different tile counts and timing. They do not prove an overall speedup.
Keep R6 available and repeat in alternating order before wider rollout.
Local evidence is under .codex-attachments/r2-check, including
compare-load.mjs, r7times.mjs, the logs and individual traces.

### Engine priorities

The primary checkout's Plan 043 is dated 20 December. Apply it alongside
Plan 042 and docs/rust-engine-architecture.md. Keep the existing wgpu,
Rapier and fixed-step simulation. In priority order,

The plan's walk-edge index experiment saved about 1.5 ms over 2,400
selections. That result cannot account for multi-second waits. R7 does
not include that separate experiment.

1. Attribute time between destination display and step 60 to separate
   consumer waits. Repeat on the real Vršovice train transfer. A station
   save does not reproduce the train's exact actor stream. Compare actor
   identity, placement and random draws before changing query semantics.
2. Measure the remote pedestrian-only ground queries against the smaller
   support builder. Exclude visible, physics and parking owners. Verify
   levels, steps, movable objects and fallback before precomputing samples.
3. Separate collision readiness from detail uploads and instrument the
   slow graphics transactions. Measure time to reach an editable state,
   pressure, cancellations and full-tile promotion cost.
4. Test route lookahead, street visibility and flight transitions after
   the stall work. Measure shadows and fine foliage separately. Browser
   shipping decisions and full release qualification remain open.

## R6 Windows preview, 20 December

Run play.cmd from this folder. R6 keeps its own profile. F5 saves manually.
Keep the folder together and exit normally to finish autosave.

The only upstream commit since 7a00574d9 changes ground.ts and adds
scripts/check-paint-laying.mjs. Both files match eea9ee1b1. Rust now
groups connected paint within each render chunk or tram part. Pieces up
to 15 m across take a single angle. Vertex and centre samples share the
same lookup pass. Chunk boundaries can differ from the browser mesh.

The upstream test passed in 23 ms for 600 pieces over 80,000 triangles.
All three focused Rust release tests passed. The native fixture took
4.76 ms for 605 pieces, including seam and long stripe cases. These are
individual checks of different implementations. The Rust version already
batched corner checks before R6.

The first funded collision build for a destination now includes eligible
independently placed models. The same three Wilsonova runs as R5 had no
failed streaming tiles. The station model digest, bounds, vertex and
triangle counts, solid rows and house rows matched R5 in all three loads.
The second building geometry fetch for 60_62 disappeared. Other tiles
can still request the station model.

| Trial | Scene appeared (s) | First physics step (s) | Step 60 (s) |
| --- | ---: | ---: | ---: |
| stone1 | 13.17 | 15.20 | 21.49 |
| stone2 | 13.52 | 19.36 | 21.76 |
| stone3 | 12.24 | 15.30 | 22.11 |

Median first step fell from 17.89 s to 15.30 s. Median step 60 was 21.76 s
versus 21.57 s on R5. No consistent overall speedup established. Parking
and crowd waits remain open. The separate scripted walking check matched
the R5 endpoint after 2.043 m in 0.4 simulated seconds. Local evidence
under .codex-attachments/r2-check includes stone1 to stone3, stoneWalk,
stoneView, check-station.mjs and paint-check.log. The existing preview
asset set still lacks city-landmarks/jindrisska-vez.glb.

Crossing checks at Pod Soutratim include stoneView/overhead.png,
stoneView/third.png and side6/eye0.png. A diagnostic Place command during
scene preparation was deferred. Retrying it led to a cycle pose error and
exit 1 in zebra6b/run.log. Ordinary launches at the crossing succeeded.

## R5 Windows preview, 20 December

Double-click play.cmd in this folder. This preview gets a separate profile.
F5 saves manually. Exit normally for autosave. The earlier previews remain
separate. R5 includes R4 and lets Auto High keep already prepared street
data while the game places people at the destination. Existing memory
checks, worker reserves and demand priorities still apply.

Quick check with interactive audio and Rapier. Loaded the same Wilsonova
hand save from the pause menu at 0,0. Times start at the last scene frame
before loading. Repeats count additional successful tile_build jobs for
the same coordinates before the first destination frame, then cumulatively
through the first frame reporting at least 60 physics steps.

| Trace | Destination appeared (s) | Step 1 (s) | Step 60 (s) | Repeats before scene | Through step 60 |
| --- | ---: | ---: | ---: | ---: | ---: |
| R4 place1 | 13.06 | 17.01 | 23.06 | 3 | 4 |
| R4 place2 | 18.02 | 22.17 | 24.51 | 6 | 6 |
| R5 stock1 | 13.42 | 17.82 | 21.53 | 0 | 1 |
| R5 stock2 | 12.40 | 18.13 | 24.79 | 0 | 0 |
| R5 stock3 | 13.47 | 17.89 | 21.57 | 0 | 1 |

All three R5 loads resumed and exited normally. The population varies by
run. These results show less repeated work on this route. Overall timings
overlap. Parking, collision preparation and pedestrian placement can still
hold movement. The earlier 60_62 second fetch occurred during a separate
scene replacement job in watch1. This change leaves that job intact.

Walking smoke with scripted forward and run input, muted, direct save
resume. R3 refWalk and R5 stockWalk both moved 2.043 m in 0.4 simulated
seconds and ended at the same coordinates. This checks movement only.
Time to physical keyboard response remains unmeasured.

Local evidence under .codex-attachments/r2-check includes compare-load.mjs,
across.mjs and resume-walk.mjs. Retained failed trials reuse1 through reuse3
kept checking for a save request after it was consumed. walk5a used a
one-time control command that live input polling overwrote.

## R4 experimental Windows preview, 20 December

Run play.cmd in the R4 folder for a separate local profile. Keep R3 as
the reference build. R4 prepares collision data during existing tile builds
within the placement radius, capped by the active view and existing worker
credit. It also retains the live player lookahead. Cold startup is unchanged.

Repeated the R3 Wilsonova test with the same hand save and launch flags.
Times in seconds from the last scene frame before the loading page. The last
column measures only the delay from the first new scene frame to physics.
Each row uses the first displayed frame reporting that physics sequence.
No player input was injected to measure control response.

| Trace | Scene 2 | Step 1 | Step 60 | Scene to step 1 |
| --- | ---: | ---: | ---: | ---: |
| R3 progress1 | 13.62 | 20.77 | 24.33 | 7.15 |
| R3 progress2 | 10.87 | 15.33 | 21.84 | 4.46 |
| Wider trial dest1 | 15.15 | 20.99 | 24.24 | 5.84 |
| Wider trial dest2 | 11.11 | 16.06 | 22.46 | 4.95 |
| R4 place1 | 13.06 | 17.01 | 23.06 | 3.94 |
| R4 place2 | 18.02 | 22.17 | 24.51 | 4.15 |

The wider trial missed the first two requests. R4 warmed all four nearby
tiles in both trials. The repeat IPR fetch for 60_61 disappeared, while
60_62 was fetched again. Both saves resumed and exited normally. The two
R4 runs had shorter waits after scene change but longer overall times to
step 60 on average. No overall speedup established. Keep investigating
the scene change delay and the crowd placement wait after step 1.
Local evidence lives in .codex-attachments/r2-check under each trace name.

## R3 cross-town save loading, 20 December

Run play.cmd from the R3 folder. This preview starts with a separate profile.
When a destination takes more than 150 ms to prepare without a scene frame,
the loading screen shows available map tiles and elapsed time. The bar tracks
the map only. The game may still need time to populate the street.

Quick Windows check with full city services, audio and Rapier. Started at
0,0 and loaded the same isolated Wilsonova manual save from the pause menu.
Local traces and logs are in .codex-attachments/r2-check under each run name.

| Run | Scene frame gap | Loading updates | Longest loading update gap |
| --- | ---: | ---: | ---: |
| R2 across2 | 5839 ms | 0 | - |
| R2 across3 | 5332 ms | 0 | - |
| R3 progress1 | 5798 ms | 54 | 191 ms |
| R3 progress2 | 5458 ms | 51 | 232 ms |

Loading updates do not advance simulation or count as gameplay frames.
The update gap measures CPU presentation times including entry and return to
scene rendering. Both R3 runs restored scene 2, advanced beyond one simulated
second and exited normally. No load speed improvement established. The
simulation still waits several seconds after the scene changes while rendering
continues. Check worker dependencies before attributing this to parking.
Long play, recovery during device loss and broader release checks remain open.

## Still open

* Check station navigation and passenger height on raised platforms. The
  rendered platform surface does not provide a separate collision surface.
* Compare joined rails, tunnel entrances and approaches at Vinohrady and the
  main station. Rail grades and station meshes cover part of the upstream work.
* Reproduce the reported stutter separately. The fixed-step catch-up change
  follows main and has not been shown to fix stalls.

## Full-service Windows preview, 20 December

Run play.cmd for ordinary play with sound. Police, scheduled buses and trams,
funiculars, ferries, boats, emergency vehicles, refuse collection and stop
queues are enabled alongside traffic, pedestrians, bicycles and Rapier R2.

The new timetable adds R45 and reorders lines. The old rail print catalogue
failed to load. Police initialization waited for metro preparation and the
first simulation step never finished. The new build selects a matching print
bank by route and station identity. It keeps both previous banks. It also
accepts the verified December passage producer for all 685 passage files.

Rebuild signs from the matching public/data/praha_now metro.json and
trains.json with node scripts/rust-generate-metro-markers.mjs --dec19.
Set SOP_NATIVE_DATA to the staged city and run
node --test scripts/rust-rail-catalogue.test.mjs before launching.

### Checks

* Both regression checks passed. The older timetable triggered the expected
  mismatch against the new bank. The new bank has 71 stations and 182 textures.
* All 52,366 required tile files were present. All 166 asset hashes and six
  service and sign checks passed.
* Both starts (0,0) and (-2220,2450) initialized police and metro. The live
  checks reached 173 and 182 physics steps respectively, wrote manual and
  automatic saves, and exited normally. A separate scripted movement check
  changed the player position by about two metres over 122 fixed steps.
* Ordinary play.cmd startup, the start menu, F5 and autosave on exit passed.
  Test saves are stored separately from this preview.
* A diagnostic run with a deliberate 220 ms delay logged 221.3 ms. Local
  gameplay logs include wall intervals over 100 ms and previous-frame timings
  when available. Queue acknowledgement is optional and is not GPU render time.
  The once-per-second log includes simulation time and pending work.

### Limits

The station start still waited briefly for parking and pedestrian placement.
Long driving, train journeys and sustained performance remain unverified.
The earlier renderer allocation test mismatch, street-name glyph and terrain
seam remain open. No clean-machine or portable release certification.

## Earlier reduced-service preview, superseded on 20 December

Run play.cmd. Traffic, pedestrians, bicycles, player helicopters, Rapier R2,
weather, audio and stop data are enabled. The full service set stalled the
simulation on its first step and blocked saves at two starts. The local
launcher omits police and the services that depend on it, including scheduled
transit, boats, emergency vehicles, refuse collection and stop queues. Keep
the full-service packaging configuration for reproducing the issue.

The real Windows test at Pod Sychrovem reached all three camera modes.
The clock advanced, four manual saves and an autosave were written, and
the process exited normally. Short movement taps did not change saved
coordinates. Walking and driving need a sustained input check. A visible
terrain seam and a missing street-name glyph remain at this start.

The map check found all 52,366 required tile files. All 166 public asset
digests matched and the six transit and sign checks passed. SHA256SUMS.txt
covers the launcher, executables, runtime catalogue, map index, paving
texture and native banks. This local build has no portable release audit.

The seven focused test suites had 18 passes, one ignored test and one
failure. The shared atmosphere allocation test expects 34,617,488 bytes
and the renderer reports 120,922,424. Keep the original assertion pending
review of shadow and lamp allocations. No long performance run was done.

All 304 station packets independently passed offset, triangle count, worker limit and decompression checks.
