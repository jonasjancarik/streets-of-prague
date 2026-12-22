# 046 · Streets of Prague on Windows

## Persistent goal

Deliver a smooth, dependable Windows game at 1920 × 1080 High on the development
PC. Aim for consistent 60 FPS with real Rapier, complete services and a busy,
convincing city. Protect save compatibility, support under moving actors and
the player's ability to finish journeys and missions. Judge work by real
journeys, including the moment a player arrives and takes control again.

This is the single active Windows queue and dashboard from 21 December 2026.
Keep [042](042-rust-engine-port.md) for the original parity and release gates,
[043](043-rust-city-performance.md) for the performance and resource design,
[044](044-train-pedestrians.md) for rail crowds and
[045](045-rust-simulation-waits.md) for the wait investigations.
Earlier experiments and open release requirements remain on record. Browser,
other operating systems, external distribution and cutover are outside this phase.

## Dashboard

| Item | Current state |
| --- | --- |
| Milestone | B · ordinary frame pacing and simulation stalls, before further qualification |
| Recommended | [R108](../.codex-attachments/r2-check/Streets-of-Prague-eea9ee1-R108/play.cmd) · 409548c5f |
| Development | [R121 High](../.codex-attachments/r2-check/Streets-of-Prague-eea9ee1-R121/Play-1080p-High.cmd) · 022e18da executable · five checksums verified |
| Latest matched drives | Wilsonova 960 m, High, DX12 Immediate with light input. R113 control 118.1 FPS, p95 11.94 ms. R121 188.5 FPS, p95 8.57 ms. |
| Main problems | Longer trips still wait for collision geometry. Measure worker contention, desktop cadence and one unexplained Old Town startup failure. |
| Next | Keep p95 below 16.67 ms and verify the tail on live drives and on foot. |

## Verified inheritance and limits

- The [handover](../.codex-attachments/r2-check/HANDOVER-R113/HANDOVER.md)
  supersedes the [earlier integration notes](../.codex-attachments/r2-live/docs/rust-dec19-integration.md).
  Work in `.codex-attachments/r2-live`. Keep the shared checkout's changes,
  isolated profiles, logs, older packages and sibling R8/R11 banks. R108 and
  R113 each passed four local checksum checks. R113 matched the inherited release output.
  December 19 Prague index starts `0e376a0c2d5b423c`, catalogue `636c6609f63933d3`.
- Physical driving, traffic, lights during holds, delayed parking with ticket
  and occupancy checks, patient protection, conservative police sight, patrol
  retries and collision lookahead are present. Ambient placement skips missing
  ground and retries. The two ordinary R113 drives ended at 387/387 with no
  pedestrian holds or sampled lamp loss. Keep those changes. Actor order and
  random consumption can differ when availability changes.
- The [later Windows handover](codex://threads/01a2992e-fd85-7e80-9082-fd4570cb0816)
  confirms the R113 funicular ride, device recovery, arrival, save, menu reload
  and cold restart. Keep delayed uploads, a live parking overlap and incident
  retirement separate from those completed checks.
- Temporary exception from 044 remains in force. Ordinary street crowds can
  disappear aboard trains. Preserve passengers, safe platforms and gradual
  return. Two old Újezd fixtures disagree with current sign art. Keep the
  isolated 59_61 tunnel mismatch quarantined.
- Rejected or parked work includes the R111 single-job capture experiment,
  expensive pedestrian caches and offline walk/land trials without a journey
  win. R109 cold retention and R110 concurrent cooking remain provisional.
  Reassess them separately against completed drives and constrained memory.

## A · Establish the playable baseline

1. [ ] Walk the obstructed route with ordinary controls. Board at Újezd,
   pay once, destroy and recreate the device with the rider, preserve Auto,
   car attachment, scene and money. Alight at Petřín, save, reload from menu
   and cold start. Check delayed uploads, a scene change, High MSAA and
   device loss without a rider. Require correct hazard visibility on return.
2. [ ] Repeat Wilsonova and the extended Pobřežní exit with full services.
   Record collision and pursuit outcomes including failures. Exercise sight
   across missing pages, patrol recovery, contact, shots and arrest. Keep
   unknown sight blocked. Check car publication against current occupancy,
   replaced tickets, moved cars and ownership before allocating identities.
3. [ ] Follow a medical incident through dispatch, patient retention, treatment
   and release or cancellation across page retirement. Audit other ambient
   dependencies against TypeScript. Keep required support for players, live
   vehicles, imminent contacts, missions, passengers and responders. Defer
   optional placement or graphics only when a valid picture remains safe.
4. [ ] Explain which workers and requests cause holds at normal and 3072 MiB
   CPU budgets. Reduce duplicate builds and priority inversions. Verify fast
   tile crossings, braking and nearby hazards. Confirm walking, dense Old Town,
   train and metro arrivals and logs. Promote one preview after repeatable
   completed drives, successful save/recovery and focused regressions.

Baseline checks target zero background placement stalls, no ordinary continuous
hold of one second or more, and matched median ordinary holds no worse than
R108. Improve constrained holds and bound memory without reducing detail.
Record exceptions and incomplete routes. Preview qualification is separate
from the full release audit.

## B · Spend frame time on visible changes

Use R113 as the provisional baseline. Split unheld consecutive same-step and advanced frames. Keep
whole-journey holds visible. For each item record work counts, costs, decision
and correctness before moving to the next. Recheck the combined build against R113.

R113 baseline, 962 m Wilsonova, RTX 5060 Ti, DX12 Immediate, High 1080p,
Rapier and all services. In `slots113c` and `confirm113`, p95 was 24.62 and
24.13 ms and p99 was 27.90 and 28.52 ms. Full inspection commands refresh
presentation and serialize the city between frames. On `confirm113`, 998
gaps over 6 ms beyond the preceding redraw coincided with command responses.
Outside command frames p95 was 15.06 and 15.03 ms. Report both distributions
and benchmark with light input feedback separately. Never subtract an estimated
command cost. In the additional GPU run `gpu046a`, ordinary GPU execution
averaged 3.79 ms and sun refreshes 1.05 ms. CPU submission is separate.

R116 (executable SHA-256 prefix e299a037) uses the same 962 m station route,
DX12 Immediate, High 1080p and full city. The GPU traces are `gpu046a`,
`gpuB6` and `gpuB10` in `.codex-attachments/r2-check`.

| Matched drive | R113 | R115 | R116 |
| --- | ---: | ---: | ---: |
| FPS with full inspection commands | 76.8 | 88.4 | 116.0 |
| p95 / p99 / worst, ms | 25.08 / 29.79 / 54.33 | 23.73 / 26.84 / 41.30 | 20.69 / 23.21 / 34.72 |
| p95 / p99 outside inspection frames, ms | 15.70 / 18.90 | 13.48 / 16.96 | 10.61 / 13.83 |
| Frames over 33 / 50 ms | 13 / 1 | 5 / 0 | 3 / 0 |
| Same-step pauses ≥50 ms, count / total / worst | 35 / 3.66 s / 916 ms | 14 / 0.98 s / 125 ms | 8 / 0.51 s / 82 ms |
| Ordinary redraw CPU time including picture, ms | 10.03 | 8.65 | 6.53 |
| GPU execution / sun refresh, ms | 3.79 / 1.05 | 2.62 / 0.30 | 2.56 / 0.29 |
| Peak process working set / allocated GPU MiB | 3,915 / 2,468 | 3,991 / 2,422 | 3,966 / 2,160 |

The private R113 control is 8c4706079 plus the same light input telemetry
as R116. Use the same station save, High, 1080p, DX12 Immediate, live
Rapier, all services and GPU timings. Each run has its own traffic timing.

| 960 m light feedback | R113 control | R116 | R113 control 3 GiB | R116 3 GiB |
| --- | ---: | ---: | ---: | ---: |
| Trace | `live113ctrl` | `liveB10` | `liveLow113ctrl` | `liveLow10` |
| FPS | 118.1 | 174.8 | 130.5 | 180.1 |
| p95 / p99 / worst, ms | 11.94 / 14.96 / 34.70 | 9.27 / 11.33 / 29.16 | 11.23 / 14.09 / 44.01 | 8.85 / 11.31 / 23.35 |
| Frames over 16.67 / 33 / 50 ms | 36 / 1 / 0 | 5 / 0 / 0 | 30 / 2 / 0 | 6 / 0 / 0 |
| Same step ≥50 ms, count / total / worst | 26 / 2.28 s / 256 ms | 3 / 0.19 s / 68 ms | 26 / 10.97 s / 1,904 ms | 8 / 0.56 s / 87 ms |
| Redraw CPU / GPU, ms | 8.39 / 3.79 | 5.59 / 2.58 | 7.90 / 3.69 | 5.43 / 2.56 |
| Peak working set / GPU allocated, MiB | 4,001 / 2,474 | 3,976 / 2,161 | 3,634 / 2,467 | 3,805 / 2,167 |

Station walking improved from 143 to 212 FPS and 9.78 to 7.87 ms p95.
The 1,200-person Old Town walk reached 121 FPS, p95 12.73 ms and p99
13.47 ms. No pauses ≥50 ms on either walk. A collision stopped `eastB10`
at 1,124 m. Exclude that trial. The packaged repeat `east116i` used the
inner lane after the standard route. It reached 1,323 m but waited 508 ms
at step 7021 to replace a street first built at step 2572 without collision.

R117 on the same station save, 22 Dec. Keep vehicle physics at 60 Hz
and automatically interpolate continuous poses above 60 FPS. Compare
with the light-feedback R113 control in the table above.

| R117 | liveB18 | liveLow18, 3 GiB |
| --- | ---: | ---: |
| FPS | 181.2 | 184.0 |
| Frame p95 / p99 / worst, ms | 8.86 / 10.51 / 26.34 | 8.59 / 10.23 / 28.05 |
| Frames >16.67 / 33 / 50 ms | 9 / 0 / 0 | 3 / 0 / 0 |
| Same step ≥50 ms, count / total / worst | 2 / 130 ms / 68 ms | 7 / 858 ms / 449 ms |
| CPU redraw / GPU, ms | 5.37 / 2.59 | 5.31 / 2.56 |
| Peak working set / allocated GPU, MiB | 3,986 / 2,161 | 3,817 / 2,160 |

At step 1554 the driver waited on (58,63) then (59,63). A paid
street worker already held one slot. Holding back a second full worker
left 41 MiB available for a 57 MiB collision job. The regular drive
also rebuilt (61,63) after consuming the paid copy 12 s earlier.

The R117 extended exit (eastB18, 1,324 m) ran at 165.9 FPS, p95 9.54,
p99 11.20, worst 27.89 ms. The two pauses over 50 ms totalled 152 ms
with an 82 ms maximum, down from 12 totalling 1.21 s on R116. Both
needed collision geometry that had been prepared and discarded earlier.

The 60 Hz FIFO run (autoF18, 961 m) delivered 59.95 FPS, p95 18.95,
p99 19.91, worst 41.57 ms. It had one 116 ms pause, one frame over
33 ms and no frame over 50 ms. Automatic interpolation stayed off.
The GPU averaged 3.22 ms. Check intermittent CPU waits during surface
preparation separately from presentation and the interactive controls.

The next trial (2e712c66e, B20) kept paid collision geometry, reused
lighting data and scheduled the contact shade of prepared walls before
optional map upgrades. At Vinohradská 15/15 fronts appeared in 3.68 s
vs 10.42 s on R117 (fronts20). Overhead captures match. Eye captures
used different ticks, so compare those again after both loads settle.

The first three drives ran during unrelated CPU activity. Host CPU
medians were 48–54% vs 31–33% for R117. Both normal and extended drives
had zero same-step pauses ≥50 ms, but recorded 10 and 19 frame intervals
over 33 ms. The 3 GiB drive had four pauses totalling 329 ms. Keep these
trials separate. At 30% host use the 3 GiB repeat (liveLow20b) ran at
191.7 FPS, p95 8.52, p99 10.79, worst 40.76 ms, 2 frames over 33 ms.
No simulation pause reached 50 ms, peak working set 3,854 MiB. Mean
redraw 5.04 ms, GPU 2.48 ms, upload 215 KiB per advance vs 474 on R117.

The Wilsonova patient recovered after 9 s of treatment (medB20). Both
crew returned. No repeat of the dispatch freeze. A later one-star police
dispatch held tick 3128 for 1.16 s while rebuilding tile (59,61).

B21 (1b70fc270, private 99908c69) kept the same High settings. Host CPU
medians were 34% on the regular drive, 38% at 3 GiB and 32% on the exit.

| Trace | FPS | p95 / p99 / worst ms | Frames >33 ms | Pauses ≥50 ms | Peak MiB |
| --- | ---: | ---: | ---: | --- | ---: |
| liveB21 | 184.2 | 8.78 / 10.59 / 39.88 | 2 | 107 ms | 4,081 |
| liveLow21 | 175.2 | 9.10 / 11.84 / 34.78 | 1 | 71 + 55 ms | 3,828 |
| eastB21 | 168.6 | 9.53 / 11.44 / 44.84 | 4 | 85 ms | 4,202 |
| oneIT21, 1,200 people | 150.9 | 11.00 / 11.72 / 33.40 | 1 | none | 4,006 |

No interval over 50 ms. Advancing uploads on Wilsonova fell from 482
to 212 KiB vs R117. A visual replacement of (60,63) preceded a cold
collision request at step 506. At 1,324 m the exit drive had dropped
(60,67) just 275 ms before needing it. The early bench transaction
still left one-frame holds. Check the actual refusal before keeping it.

The medB21 patient recovered and both crew returned. The test failed
its live maintenance check. A traffic refill waited for bus road data
while steps continued. Crowd redistribution stalled at pass 62 for
about 13 simulation seconds. Repeat the unchanged check after separating
the half-second city timer from optional vehicle replenishment.

B22–23 (9a259927a, private 1578caef) carried collision shapes across
verified identical tile replacements. Projecting the existing cook order
along the car velocity prepared (61,67) in time on both long drives.
Using the last published camera for bench updates eliminated the short
bench waits in all four drives below. The 100 focused native checks passed.

| Trace | FPS | p95 / p99 / worst ms | Frames >33 ms | Pauses ≥50 ms | Peak MiB |
| --- | ---: | ---: | ---: | --- | ---: |
| liveB23 | 189.1 | 8.59 / 10.09 / 29.68 | 0 | none | 4,160 |
| liveLow23, 3 GiB | 199.0 | 8.26 / 10.29 / 20.86 | 0 | none | 3,893 |
| eastB23 | 176.9 | 9.02 / 10.56 / 35.85 | 1 | 5 totalling 746 ms | 4,302 |
| eastB23b | 178.0 | 9.04 / 10.72 / 28.23 | 0 | 2 totalling 149 ms | 4,222 |
| oneIT18b, R117 Old Town | 127.4 | 12.33 / 13.17 / 31.71 | 0 | none | 4,021 |
| oneIT23c, Old Town | 138.5 | 11.91 / 12.73 / 28.14 | 0 | none | 3,990 |

Back-to-back 1,200-person walks. Uploads per advancing frame fell from
802 to 306 KiB. An earlier launch (oneIT23) exited with 0xc0000374 at
startup. No dump found. Both following candidate launches completed.
The longest driving pause (491 ms) involved (58,66), over 700 m away.

The unchanged medB22 and medB23 checks passed with active population
maintenance beyond 440 m and both medics back after 9 s of treatment.
The earlier 15 s dispatch freeze did not recur. Two concurrent offscreen
city loads still delayed required collision work by up to 1.14 s (medB23).

B24–25 (00779aeba, private e3fbcdc5) identified the exact vehicle behind
each physics wait. An approaching bus and a parked car waited 694 ms for
(62,65) with 3 GiB. Keep a worker available during background loading,
refresh collision scheduling on replacement and reuse an outlying spare
only after a nearer cook succeeds. Required car and player contacts stay
protected. The 100 focused native checks passed on both builds.

| Drive | FPS | p95 / p99 / worst ms | Frames >33 ms | Pauses ≥50 ms | Peak MiB |
| --- | ---: | ---: | ---: | --- | ---: |
| liveLow24, 3 GiB | 186.6 | 8.64 / 10.90 / 25.03 | 0 | 3 totalling 813 ms | 3,859 |
| liveLow25, 3 GiB | 201.2 | 8.14 / 9.65 / 23.74 | 0 | none | 3,877 |
| liveB25, adaptive | 194.0 | 8.43 / 9.99 / 22.63 | 0 | none | 4,133 |
| eastB24, 1,324 m | 180.3 | 8.74 / 10.29 / 24.39 | 0 | 2 totalling 125 ms | 4,252 |
| eastB25, 1,324 m | 175.4 | 9.12 / 10.64 / 26.61 | 0 | none | 4,177 |

All driving queries hit on B25. Tile (63,67) finished about 880 ms before the
long drive needed it. Tile (62,65) finished early on liveLow25 but the bus
did not need it in that run. Recheck the longer route for frame cost.
The R117 and B24 fixed-time overviews and street views matched byte for
byte in four 1080p High summer and winter comparisons (steady24).

B26–28 (b0be46bd9 plus working diagnostics and medical readiness,
cd19bf0b). Active scene replacements check exact collision equivalence.
Stamp step walls into placement during construction. Reject market probes
outside the loaded site tickets. A CPU-only scratch spike can stop
speculation for one local sample before eviction. Hard ceilings still
apply. The focused run passed 132 native, two world and seven core checks.

| Trace | FPS | p95 / p99 / worst ms | Frames >16.67 / 33 ms | Pauses ≥50 ms | Peak MiB |
| --- | ---: | ---: | ---: | --- | ---: |
| liveB28 | 183.3 | 8.67 / 10.15 / 24.21 | 3 / 0 | none | 4,049 |
| liveLow28, 3 GiB | 185.6 | 8.70 / 10.60 / 24.47 | 3 / 0 | none | 3,868 |
| eastB27 | 187.7 | 8.69 / 10.39 / 39.93 | 12 / 2 | 87 ms | 4,216 |
| eastB28 | 178.4 | 8.98 / 10.63 / 26.80 | 11 / 0 | none | 4,230 |
| oneIT27, 1,200 people | 130.0 | 12.47 / 13.30 / 29.34 | 2 / 0 | none | 4,028 |
| oneIT28, 1,200 people | 134.5 | 12.32 / 12.81 / 26.71 | 1 / 0 | none | 4,036 |

Wilsonova CPU/GPU averaged 5.31/2.53 ms. Uploads averaged 206/158 KiB
on advancing/same-step frames. Old Town retained all 1,200 people and
submitted continuous camera motion. On eastB27 a pressure sample during
a loading job evicted 13 collision cooks. The (62,67) sedan needed one
35 s later. On eastB28 it hit, but the new sample guard did not trigger.
Another upgrade evicted 16 at once later. Retest the sustained case.

On medB24 and medB25 a second ambulance dispatch cost 2.63–3.11 s.
Like TypeScript, prefer a supported street from the original 30 tries.
Keep the first cold route for strict fallback. Hold a reachable casualty
through a gap between responses (medB26b lost care at 62.65 simulated
seconds), and reuse paid ground within the 300 m response district.
The patients recovered on both B27 runs and four B28 runs.
Accelerated 5 Hz inspection still blocked for 510–770 ms at a far
image transition in three B28 runs. In dualB28c the nearby wait was 42 ms. Separate these wall times from live pacing.

R118 High retest (cd19bf0b). The 1,324 m repeat (eastB28b) reached
168.4 FPS, 9.50 / 11.19 / 35.49 ms, one frame over 33 ms and no
50 ms repeat, 4,303 MiB. On the full status sampler (gpuB28, ~1,000
polls), 76.8 → 122.2 FPS, p95 25.08 → 20.07, p99 29.79 → 22.58,
worst 54.33 → 32.89 ms, 35 → 0 pauses. With a 3 GiB city budget
(limitedB28, CPU diagnostics) 86.4 → 133.0 FPS, p95 23.33 → 18.80,
p99 28.19 → 21.28, worst 49.86 → 54.56 ms, 38 → 0 pauses.
That drive took 67.7 s for 961 m. Keep these full-poll results separate.

B29–30 (bdb796882). At 5 Hz the accepted car travelled 10.1 m
between views. The 8 m camera cut rule then waited 606 ms for an image
374 m away (medB29). Check each accepted step of the same car and
compare the camera shift with that displacement. Keep the 8 m rule
for unverified motion. The patient recovered in medB30 and the far wait
disappeared. One extended attempt to break the car for a fire test instead
triggered a legitimate arrest. Earlier a crew sprayed water (dualB28b),
but a repeat retired without spraying (dualB28c). Investigate separately.

eastB29 hit a 487 ms motorcycle hold on (59,66), prepared as ground at
initial placement. Extend the existing funded departure check to those
constructors. Keep the hard cap. At 112.9 s a 325 MiB temporary overshoot
discarded 13 paid collision sets. Recheck a full in-flight loan, including
pending replacements, for the same single sample. 146 focused native tests
passed. A wider filter found 30 canonical physics failures also failing on
the R113 control. Some fixture paths and errors differ.

B31 (ed898f83f, b94fa4058) indexes immutable land layers at publication
and combines finite checks. The four steady24 / steady31 captures
matched byte for byte, summer and winter, overhead and eye level.
The median of 393,216 bounds checks fell from 9.95 to 9.38 ns each.
Renderer CPU averaged 2.25 → 2.20 ms on liveB28 / liveB31, ticks
400–3840. B31 ran 960 m at 186.5 FPS, 8.53 / 10.14 / 34.01 ms,
one interval over 33 ms and no simulation repeat of 50 ms. At tick
2379 the city encoder took 13.8 ms during a 5.17 MiB upload.

B33 (3a3fb8cb1) keeps the 40 m departure endpoint search and checks
each new street once. At the Anděl incident, 243 road choices needed
15 metadata checks instead of 3,857. In dualB33 the patient stayed
protected at 447 m, recovered after nine seconds of care and both medics
returned. After a fire-engine replacement all three firefighters reached
the original wreck and applied water. The 3 GiB drive liveLow33 hit
traffic at 655 m. Exclude it from full runs. It lost a paid collision
for (61,64) 737 ms before use and froze for 95 ms at tick 1655.

**R119** (068799b43 plus the inherited fixes, d2121152). 150 focused
checks passed. The governor keeps a single 250 ms sample for tile
scratch even across a new hardware reading. Paid collision copies
survive a bounded street replacement through its private upload.
High 1080p, DX12 Immediate, real Rapier, light input and GPU queries.

| Trace | FPS | p95 / p99 / worst ms | >16.67 / 33 ms | Pauses ≥50 ms | CPU / GPU ms | Peak RAM / GPU MiB |
| --- | ---: | ---: | ---: | --- | ---: | ---: |
| liveB34, 960 m | 185.4 | 8.70 / 10.19 / 26.45 | 5 / 0 | none | 5.27 / 2.55 | 4,175 / 2,161 |
| liveLow34, 960 m, 3 GiB | 189.9 | 8.57 / 10.44 / 20.45 | 6 / 0 | none | 5.14 / 2.55 | 3,855 / 2,162 |
| eastB34, 1,324 m | 183.5 | 8.87 / 10.29 / 27.83 | 7 / 0 | 57 ms at 1848 | 5.33 / 2.55 | 4,227 / 2,157 |
| oneIT34, 1,200 people, walk | 136.1 | 12.08 / 12.85 / 28.33 | 1 / 0 | none | 7.21 / 1.48 | 3,997 / 2,295 |

The 3 GiB sedan found (61,64) ready. Before the Old Town walk there
were 151 ms at entry and 72 ms at step 403. The walk itself showed
136 distinct camera positions/s. In liveB34 ticks 400–3840 each sun
refresh averaged 425 tree instances submitted and 9,589 rejected.
The first Lidická walk did not move. The packaged repeat (lidDef34b)
covered 28.6 m at 60.06 FPS synchronized, p95/p99/worst 17.78/20.63/
33.43 ms. The longest repeated step at entry fell from 417 to 89 ms.
An 81 ms overhead interval still needs attribution.

**R120** (43774f42b plus inherited changes, db1592b5). 150 native and
43 renderer checks passed. Same settings and maps as R119 above.

| Trace | FPS | p95 / p99 / worst ms | >16.67 / 33 ms | Pauses ≥50 ms | CPU / GPU ms | Peak RAM / GPU MiB |
| --- | ---: | ---: | --- | --- | ---: | ---: |
| liveB36b, 961 m | 189.5 | 8.71 / 10.78 / 25.05 | 4 / 0 | none | 5.15 / 2.56 | 4,081 / 2,161 |
| oneIT36, 1,200 people, walk | 127.7 | 12.62 / 13.50 / 28.13 | 2 / 0 | none | 7.68 / 1.49 | 4,033 / 2,295 |

At Old Town the replacement for (54,65) was cooked 2.15 s before use.
The 72 ms stop at step 403 disappeared. The first step still held for
152 ms. The full 28.6 m walk showed 127.6 distinct camera positions/s.
Walking was slower in this sample, mostly in simulation. The first
drive attempt stopped before boarding and is excluded. On ticks 400–3840
the mean encoding time went from 0.894 to 0.828 ms. The driving p99
rose by 0.59 ms. Recheck both tails before attributing a gain.

**B38 trial**, same High preset. No promotion after the 3 GiB drive.
In Old Town at a fixed dusk start with 1,200 people (fixed120 / fixed38),
both walks covered 28.55 m. Live particle counts varied.

| Trace | FPS | p95 / p99 / worst ms | >16.67 / 33 ms | Pauses ≥50 ms | CPU / GPU ms | Peak RAM / GPU MiB |
| --- | ---: | ---: | --- | --- | ---: | ---: |
| fixed120 | 109.4 | 13.74 / 14.99 / 32.28 | 3 / 0 | none | 8.94 / 2.02 | 4,119 / 2,294 |
| fixed38 | 118.8 | 13.11 / 14.06 / 35.01 | 2 / 1 | none | 8.24 / 1.98 | 4,094 / 2,295 |
| liveB38, 960 m | 184.8 | 8.70 / 10.62 / 27.22 | 9 / 0 | none | 5.24 / 2.53 | 4,064 / 2,161 |
| liveLow38, 962 m | 185.5 | 8.89 / 11.09 / 57.29 | 9 / 2 | 880 and 74 ms | 5.22 / 2.50 | 3,874 / 2,161 |

f57237913 used earlier local collision work. The initial Old Town repeat
fell from 110 to 51 ms. In liveLow38 only 14 distant streets fit early,
down from 20 in liveLow34. A bus needed (62,62) at step 2370, rebuilding
the street that had been prepared without collision input. On Lidická
a required wire pole held step 73 for 299 ms before the measured walk.

**B39 and B40** (through 83a698952 plus inherited changes). The drive
uses the same 3 GiB city CPU limit as liveLow38. Both Lidická walks
use Immediate, the same daylight clock and the same 28.6 m path.
All four runs had focus. Exclude lidI40, which lost focus and stayed still.

| Trace | FPS | p95 / p99 / worst ms | >16.67 / 33 ms | Pauses ≥50 ms | CPU / GPU ms | Peak RAM / GPU MiB |
| --- | ---: | ---: | --- | --- | ---: | ---: |
| liveLow39, 960 m | 181.5 | 9.15 / 11.50 / 20.50 | 7 / 0 | none | 5.33 / 2.53 | 3,818 / 2,161 |
| liveLow40, 960 m | 185.2 | 8.77 / 11.56 / 29.85 | 9 / 0 | none | 5.21 / 2.54 | 3,849 / 2,161 |
| lidI39 | 151.2 | 10.54 / 13.47 / 26.42 | 7 / 0 | none | 6.44 / 2.10 | 3,944 / 2,049 |
| lidI40b | 152.5 | 10.71 / 13.08 / 21.61 | 4 / 0 | none | 6.38 / 2.09 | 3,965 / 2,067 |

0e8945919 keeps collision input on fully funded opening streets. In both
repeats the same bus found its paid recipe at step 2370, about 36 s after
it was ready. The worst repeated step fell from 880 to 35 and 31 ms.
2fc5c555c restores up to three paid neighbors together before retrying
the same footprint. 83a698952 reuses unchanged desktop HUD controls.
Mean frame uploads fell from 195 to 137 KiB driving and 320 to 265 KiB
walking. Focus matters because inactive windows hide those controls.
The walk produced 152.4 distinct camera positions/s with 352 active
pedestrians at the end. Separate stationary overhead views in both
runs had one 38 ms interval around step 475.

**B41** (eeaef8b40). Close buildings reject distant walls before the
exact distance check and retain buffers for the same wall and plate mask.
Over the instrumented drive, 50 updates shared 69.15 of 84.39 MiB.
Updates above 1 ms fell from 43 to 5, the slowest from 11.3 to 1.5 ms.
The phaseB41 trace also recorded a 1.04 s gap between CPU spans with
a late host timer. The ordinary drive had no comparable frame. It did
have a separate 339 ms simulation hold. A parked estate needed 59_65
at step 3336 after the first job for that street was cancelled and the
second lacked collision geometry. The overhead and eye-level images in
`steady42` matched `steady37` exactly, including all 15 detailed fronts.

**R121** (e42cd832c plus inherited changes, 022e18da). 185 targeted
native release tests passed. 1e9e53784 kept the running CPU job for
59_65 in an optional slot. The same parked estate used generation 69
with a collision hit instead of blocking for a replacement. The 3 GiB
city CPU drive also hit the bus recipe at step 2370. 030b5379d moved
normal startup tile expiry off the game thread while keeping its CPU
charges. Pressure still releases immediately. In overLid42 ten tiles
took 33.8 ms to drop in the worker. Around steps 451–489 the worst
frame fell from 35.46 to 13.12 ms with tracing and 37.77 to 13.81 ms
without. The ordinary Lidická walk showed 160.6 camera poses/s. Between
the third-person and eye checks a sedan still waited 75 ms for 54_59
after a hit was discarded during an unrelated load.

| Trace | FPS | p95 / p99 / worst ms | >16.67 / 33 ms | Pauses ≥50 ms | CPU / GPU ms | Peak RAM / GPU MiB |
| --- | ---: | ---: | --- | --- | ---: | ---: |
| liveB38, 960 m | 184.8 | 8.70 / 10.62 / 27.22 | 9 / 0 | none | 5.24 / 2.53 | 4,064 / 2,161 |
| liveB41, 960 m | 189.6 | 8.48 / 10.39 / 25.15 | 6 / 0 | 1 × 339 ms | 5.10 / 2.53 | 4,052 / 2,161 |
| liveB42, 961 m | 188.5 | 8.57 / 11.43 / 27.29 | 7 / 0 | none | 5.12 / 2.54 | 3,983 / 2,162 |
| liveLow42, 959 m | 194.7 | 8.42 / 10.31 / 20.68 | 4 / 0 | none | 4.96 / 2.51 | 3,806 / 2,162 |
| lidI42, 28.6 m | 160.8 | 10.46 / 13.30 / 19.34 | 3 / 0 | none | 6.01 / 2.06 | 3,958 / 2,049 |
| eastB121, 1,324 m | 177.2 | 9.27 / 11.32 / 28.62 | 9 / 0 | 3, 183 ms total | 5.47 / 2.55 | 4,290 / 2,157 |
| fixed121, 1,200 people | 119.1 | 13.08 / 14.03 / 30.64 | 2 / 0 | none | 8.23 / 1.99 | 4,083 / 2,295 |

The longer drive had two collision waits and an ambulance departure
wait of 58–63 ms. It ended unfocused like eastB34. The dense walk
showed 118.9 camera positions/s. Every fixed121 checkpoint had
1,200 pedestrians and zero missing required tiles. Before the measured
walk, step 1 took 56 ms. With tracing, phaseB42 shared 81.9% of 87.45
MiB over 52 building updates. The slowest frame was 59.58 ms in that
diagnostic drive. Grass and leaf uploads took 97 ms of 1,047 ms spent
on vegetation over 5,321 frames. Check empty grass cells first.

A separate allocation trace of ticks 400–3840 includes Rust requests
on the frame and renderer threads. Median requested bytes on repeated
steps fell from 1.24 to 0.81 MB, on advancing frames from 1.78 to
1.22 MB. Advancing p95 request count fell from 2,359 to 905. Do not
rank frame times from the instrumented runs (alloc113s / alloc18).

The old upload counter dropped some individual writes during aggregation.
Only compare its recorded subset within R113–R116. Shadow and main
views cull independently. During the drive, about 290 figures were candidates
per redraw and 80 needed packing for either view. Compatible visible geometry
merged about 869 draws per redraw. The small DX12 test checks colour and sun
depth across an omitted range, a material change and a final flush.

With the 3 GiB city CPU limit, repeated steps of at least 50 ms summed to
11.87 s on `limited113`, 1.61 s on `limitedB6b` and 1.14 s on `limitedB10`.
The longest took 1,617, 109 and 257 ms respectively. On R116 a required
99 MiB cook had only 69 MiB beside another city build. Traffic
stopped an earlier attempt after 693 m, excluded from full-route numbers.
An unrelated death in an intermediate drive exposed a 90 s hospital
deadlock. Prepaying lamp replacements and allowing their retry while
the old traffic picture lacks support let the focused recovery complete.
The recovery took 20.5 s in R115 and 16.4 s in `recoverB7` including the timer.

The 445 m dispatch completed treatment, revival and retirement with an
active pursuit in `medB4b`. There were no medical readiness or police spawn
waits. R113 had a 14.96 s wait. On R116 the same patient was revived and both
crew returned. The longest repeated step after dispatch was 184 ms waiting
for 59_64 collision support. Both R113 and the first trial exited at
step 348 in Old Town with all 32 bin slots full. Swept collision admission
kept the scene running with 1,200 pedestrians. Nearby, loose and contacted
bins retain physical authority. All standing catalogue rows remain visible.

**Experiment status, 22 December.** A check records an implemented and
measured optimization. Remaining coverage and tradeoffs are noted below.

1. [x] Reuse unchanged presentation rows and uploads. Invalidate for motion,
   interpolation, camera, transfers, scene, tile, lighting and device changes.
   40315e3d5, fee255df6, 0e0e2aa34 and 033c60a08 reuse ground fits,
   furniture, exact skeleton samples and material writes. Repeated-step
   extraction dropped from 66,654 to 5,740 median Rust bytes (alloc113s /
   alloc18). An accepted tick alone cannot key an interpolated picture.
2. [x] Test pedestrian visibility before pose and instance preparation. Check
   all views, shadow casters, boarding, umbrellas and sudden camera turns.
   6eec24998 packs about 80 of 290 candidates on the drive. The eye,
   sun and lamp tests keep uncertain bounds. Edge, turn, low-sun and
   passenger identity checks passed. The ordinary walk covers three views.
   Rain and boarding together still need a targeted visual check.
3. [x] Reuse stable crowd identities, support samples and obstacles. Check
   bridges, removal, moving blockers, held actors and replacement.
   a9de24f13, fbfd59d9d, 104c58eba and 6d6ae8faf share identity, ground
   and obstacle work within its valid lifetime. Bridge masks, passenger
   retirement, driver holds and tile-grid tests passed. Moving blockers
   stay live. The full crowd step averaged 0.63 ms on the phaseB33 drive.
   922478a47 skips noncrossing spans of long foot surface outlines.
   On 3,294 real rings all 989,034 containment answers matched. Median
   time across 11 interleaved runs fell from 78.8 to 45.1 ms for that
   query set. This isolated result does not predict total frame cost.
4. [x] Count tree casters and measure GPU shadow passes where supported. Cull
   conservatively for the sun view including offscreen and low-sun shadows.
   053e3af85 and dc60ec33c cut sun work and merge contiguous visible
   ranges. GPU sun refresh cost 1.05 → 0.29 ms on gpu046a / gpuB10.
   Wind, falling trees, bloom, offscreen and low-sun checks passed.
   Historical survey count mismatches remain separate from culling.
5. [x] Validate and pack each row once. Preserve identity checks, failure
   atomicity, peak accounting and the previous valid picture.
   04d5e2060, 11ac81cb6, b4feb610a and 2801f5531 reuse ordered cycle
   ranges, rosters and scratch. Reordering, unchanged uploads and invalid
   packets passed in b046-renderer17b. Advancing-frame allocation count
   p95 fell from 2,359 to 905 across the combined changes.
6. [x] Refresh costly service resources on real input or readiness changes.
   Include quality changes, worker results, new scenes and device recovery.
   47c43109a caches service assets and transport charges. 81ebc5f77,
   b35e5d349 and cf92d500c update markets, furniture and tree lighting
   when their inputs change. In matched
   phaseB33 / phaseB35 driving, 9533f9b18 reduced bridge stone demand
   checks from 37.9 to 0.6 µs per redraw. Readiness still drives actual
   uploads. 328b8f752 checks shared texture ownership on sign retirement.
   18a369d09 updates damage bounds on pole events. Keep live responders
   and transport current (16 and 7 µs). Over ticks 400–2140 in phaseB35 / phaseB38,
   vehicle lighting fell from 373 to 332 µs, vegetation from 188 to 170 µs
   including new work. New tile arrivals can still cause spikes.
7. [x] Amortize repeated visibility tests conservatively. Reconsider hidden
   geometry promptly. Check turns, jumps, elevation and replacement.
   dc60ec33c, ed898f83f and b94fa4058 share contiguous ranges, SIMD
   clip checks and a land index.
   Other clip variants lost in the bounds benchmark. 7cd5b7b9a indexes
   ordered ground draws by role. ec9eddd25 reuses crown bounds in the
   camera and sun passes within 1 MiB. Direct vs cached range and DX12
   role-order checks passed. 18a369d09 skips empty lamp cells in sorted
   order and rejects distant car shadows before body lookup. Shadow
   selection fell from 67 to 37 µs. On R8/R11, steady37 / steady38
   Vinohradská matched pixel for pixel in overhead and eye views.
   (52,66) failed on R119. With d9cde6947 both Charles Bridge views
   reached the full authored detail without reducing ground resolution.
8. [x] Separate probe and pose uploads, command recording, encoder finish
   and queue time. Sample the optimized DX12 build against locked wgpu 30.0.2.
   Compare serial and parallel passes in one ordered submission, including
   CPU contention, GPU time and p95/p99 in the full city. Evaluate batching,
   bundles, indirect draws and the likely gameplay gain of direct DX12 before
   considering any backend change.
9. [x] Prioritize motion above 60 FPS. Count repeated camera, player and
   nearby actor poses per present. Compare accepted-snapshot interpolation
   with the fixed-step baseline, including input delay, identity changes,
   holds, cuts, teleports and resets. Keep simulation state authoritative.
10. [x] Test two 120 Hz Rapier substeps per 60 Hz city tick with and without
    interpolation. Check force and input timing, suspension, contacts, events
    and delivery of intermediate poses. Compare pacing and headroom on the
    same High 1080p drives, walks and dense scenes before changing defaults.

**Motion at high frame rates.** Keep 60 Hz with automatic interpolation.
R118 mode comparison on the same station departure, 4 GiB city limit.
Intervals include steering input commands. Motion covers ticks 400–3840.
No continuous repeat of a simulation step reached 50 ms in these drives.

| Trace | FPS | p95 / p99 / worst ms | >33 ms | Shown poses/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| autoD28, Immediate | 178.6 | 8.91 / 11.37 / 26.88 | 0 | 178.0 | 4,099 |
| mailD28, Mailbox | 118.3 | 12.63 / 13.74 / 40.29 | 1 | 118.4 | 4,044 |
| autoF28, FIFO | 59.95 | 18.92 / 19.71 / 47.89 | 2 | 59.9 | 4,082 |
| waitF28, FIFO Wait | 59.95 | 17.51 / 17.95 / 38.32 | 1 | 59.8 | 4,199 |
| blendF28, Wait forced interpolation | 59.95 | 17.51 / 17.94 / 36.66 | 1 | 59.9 | 4,060 |

Keep automatic interpolation. In 283–285 API steering changes on FIFO
Wait, the median time to submit 95% of the first physical steering
change rose from 16.4 to 32.9 ms with forced blending. In Old Town
(townF28 / townW28), walking p95 18.28 → 17.56, p99 19.47 → 18.02,
worst 36.20 → 35.38 ms. One FIFO overhead gap lasted 187 ms, with 10
unpresented redraws and a queue acknowledgement over 200 ms. On Lidická (lidF28 / lidW28), the same 1,200-person run gave
walk p95 18.06 → 17.81 and p99 21.33 → 20.10 ms, worst 27.91 → 31.00.
All three stationary views remained at 59.8–60.1 FPS. In both runs
tick 562 froze for 400–417 ms while a traffic car needed a collision
cook on (53,56). One slot was free, but only a driving player could
use it beside a running city job. B32–33 let the same claim use the
spare worker on foot, including beside an independent live replacement.
With the DX12 wait enabled by default, the first Lidická hold fell from
498 to 64 ms and Old Town entry from 934 to 167 ms (lidDef32/33 and
townDef32/33). The Old Town walk kept 1,200 people at 60.06 FPS,
p95/p99/worst 17.60/17.90/33.69 ms. Lidická still froze for 417 ms at
tick 733 when both workers were busy outside the required view.

R117, same 961 m drive, full city, High, DX12 Immediate, 4 GiB city limit.
Full-route intervals include input commands. Motion and CPU simulation use
ticks 400–3840. These are submissions. The 59 Hz desktop cannot establish
panel cadence or input-to-photon timing.

| Rapier and presentation | FPS | p95 / p99 / worst, ms | Poses / s | Repeats | CPU per advance, ms | GPU, ms | Stops ≥50 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 60 raw (oneD18) | 179.2 | 9.04 / 11.00 / 36.85 | 59.6 | 66.9% | 3.10 | 2.62 | 1 |
| 60 interpolated (oneID18a) | 186.7 | 8.64 / 10.47 / 35.34 | 184.8 | 1.3% | 3.00 | 2.53 | 2 |
| 120 final (twoD18) | 183.9 | 9.13 / 10.92 / 38.39 | 59.8 | 67.5% | 3.40 | 2.52 | 0 |
| 120 midpoint (halfD18) | 170.0 | 9.62 / 12.12 / 27.47 | 114.5 | 32.6% | 3.65 | 2.56 | 0 |
| 120 interpolated (twoID18) | 160.2 | 10.23 / 12.29 / 37.33 | 157.3 | 1.8% | 3.95 | 2.58 | 2 |

At 17 m/s, 60 Hz interpolation reduced mean stride error from 9.61 to
1.06 cm. Over 212 / 204 steering changes the median first response was
12.3 / 11.8 ms, half response 12.3 / 16.2 ms and 95% response 12.3 /
27.0 ms. Midpoint alone reached half response in 12.7 ms and left nearby
actors at 60 Hz. Both interpolated runs removed repeats for the sampled
moving pedestrians and traffic within 60 m. Traffic and services vary.
The 120 Hz combined run waited 107 ms on fire coverage. Even before
that wait, CPU per advance averaged 3.90 vs 2.95 ms (ticks 400–2160).

The split uses two 1/120 s solves per city step with the same controls,
one force duration, one-shot impulses, intermediate breakage, both halves
of contacts and a generation-checked vehicle midpoint. Suspension and
lateral impulse behavior vary with step length. Keep it experimental.
Earlier split drives sometimes encountered a stopped sedan on the bridge.
Under changing host pressure, a separate camera-image wait lasted 36 s
near (-2125, 2774) and an unfunded collision job waited 26 s near departure.

R117, same station save, 28.3–28.5 m walk, 4 GiB city limit. All four
walks had one frame over 16.67 ms, none over 33 ms and no ≥50 ms stop.
GPU 1.98–2.02 ms, peak working set 3,855–3,938 MiB. Mean stride error
fell from 1.84 to 0.17 cm with 60 Hz interpolation. The extra physics
step alone still leaves the walking camera at the city tick rate.

| Station | FPS | p95 / p99 / worst, ms | Camera / s | Repeats | CPU simulation per advance, ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| 60 (oneS18) | 217.4 | 7.82 / 8.62 / 19.31 | 59.7 | 72.6% | 3.19 |
| 60 interpolated | 219.6 | 7.75 / 8.56 / 18.36 | 218.4 | 0.6% | 3.18 |
| 120 (twoS18) | 218.3 | 8.00 / 8.59 / 18.81 | 59.8 | 72.6% | 3.37 |
| 120 interpolated | 218.9 | 7.77 / 8.46 / 20.16 | 218.8 | 0% | 3.29 |

Wilsonova (twoD16) stopped at step 3078 until the 90 s timeout. A bike
was on deck 1 in (61,64). At the outgoing lane heading a wheel crosses
onto deck 2 about 2 cm lower. Terrain was roughly 9 m below. Check
the surface used for the pose within the existing 25 cm tolerance. Both travel
directions pass against the actual tile, and missing support still fails.
A separate 25 s wait (twoID16, 1655) followed a resident cook with only
18 MiB spare. Track joined shape credit independently of frame pacing.

R117, Old Town, 1,200 people, 28.5 m, same 60 Hz city tick. Each walk
had no ≥50 ms stop and no frame over 33 ms. Camera counts are distinct
submitted positions per second. Physics alone leaves on-foot motion
at 60 Hz. The second solve cost 0.23–0.43 ms per advancing redraw.

| Walk | FPS | p95 / p99 / worst, ms | Camera / s | Repeats | CPU simulation per advance, ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| 60 (oneT18) | 158.5 | 10.61 / 11.44 / 24.91 | 59.7 | 62.5% | 4.91 |
| 60 interpolated | 156.2 | 10.72 / 11.66 / 18.97 | 156.4 | 0% | 4.90 |
| 120 (twoT18) | 165.5 | 10.63 / 11.51 / 23.90 | 60.0 | 63.9% | 5.14 |
| 120 interpolated | 144.3 | 11.21 / 12.46 / 17.67 | 144.4 | 0% | 5.33 |

The automatic 4 GiB drive (autoD18) reached 179.3 FPS with no ≥50 ms
stops. At steps 400–3840 it submitted 178.4 distinct poses/s. The
steering picture first responded after 12.3 ms median, reached half
after 16.2 ms and 95% after 26.7 ms. For three walking and three
traffic identities sampled within 60 m, repeats went from 63% and
67% in the accepted poses to zero in the interpolation.

**DX12 decision, 21 Dec.** Keep wgpu. On the RTX 5060 Ti the release build
on Wilsonova spent 1.42 ms in finish, 0.04 ms uploading poses, 0 in probe
uploads and 0.28 ms submitting (`liveB8`, clear weather). In 4,761 active
finish stack samples from the same route, D3D12 and NVIDIA paths accounted
for 45%, tracking and initialization 19%, heap and OS routines 9%, and
validation, bind checks and locking 7%. The locked wgpu-core 30.0.2
replays commands at finish. Independent lists can overlap but resource
transitions and queue submission stay ordered.

Splitting HDR after the world at unchanged High settings took 2.83 ms of
renderer CPU time serially and 2.39 ms with a worker, versus 2.68 ms unsplit
(`split8`, `parallel8`, `one8`). GPU stayed within 2.56–2.58 ms.
The main thread waited 0.46 ms for the worker and increased submission from
0.28 to 0.40 ms. A split before the world or after actors saved little.
With GPU queries off the worker improved driving p95 from 9.65 to 9.14 ms
and p99 from 11.51 to 11.26 ms. Collision waits persisted.

Two runs of the pixel-checked offscreen pass (`pass-a`, `pass-b`) cost
0.270 ms CPU for 768 direct draws, 0.136 ms for cached bundles and 0.055 ms
for direct D3D12. Removing repeated pipeline or material changes saved
0.07 ms each. Eight passes cost 0.325 ms. With shared state, direct range
merging cost 0.104 ms vs 0.121 ms direct and 0.147 ms indirect. Scaling
from 384 to 768 draws suggests about 0.18 ms of exposed CPU savings for
a comparable 716-draw city pass at most under those assumptions. This is
an estimate. Extra native state tracking, synchronization and recovery
would outweigh the case for maintaining a second backend.

Track 16.67 ms frame budget, p95/p99, worst interval and missed frames. A
fast average with regular long pauses remains open. Accept reductions in actual
work only with equivalent visible coverage, simulation and no shifted stalls.

## C · Improve the city pipeline where journeys benefit

1. [ ] Rank collision, geometry and simulation dependencies by critical path.
   Trial independent streaming, static preparation and versioned offline
   compilation with neighbourhood invalidation and safe fallback. Compare
   package growth, build cost, cold start, first drive and warm return.
2. [ ] Predict likely roads, stops, turns and landing zones. Cancel obsolete
   work. Check reversals, fast turns, station exits, flight and descent.
3. [ ] Keep live loans, scratch, replacement buffers and queued uploads within
   budgets. Reduce eviction and rebuilding. Batch or split oversized geometry
   atomically and restore deferred detail. Test 52_61, a second dense tile,
   exact fit, a byte short, cancellation, stale jobs and repeat recovery.
4. [ ] Check progressive detail at street level, overhead and in flight.
   Restore natural rail crowds with bounded visible placement only after
   departure, approach, platform and disembarkation agree across repeated
   S9 and metro trips. Include Výtoň camera turns. Reject shifted stalls.

## Operating and evidence rules

Use the [native guide](../.agents/skills/performance/references/native-performance.md).
Serialize compilation, game-lock runs and GPU timings. Keep 20 GiB free.
Use one current candidate and one recommendation, isolated test profiles
and shared immutable banks. Preserve failures, save integrity, rotation,
crash and freeze diagnostics. Keep raw records local in `docs/evidence/` or
`.codex-attachments/r2-check/`. No remote actions.

Pin revision, settings, map, save, population clock, weather, camera, adapter
and profiling flags. Separate cold load, travel, destination and warm return.
Alternate matched release runs and repeat promising results. Record FPS,
frame p50/p95/p99/max, counts over 50/100 ms, completed steps, longest
continuous hold across causes, total by cause, distance, duration, worker
overlap, rebuilds, charged CPU/GPU and process memory. Measure GPU execution
separately where available. Inspect normal overhead, eye and chase views.
Keep quick controls distinct from exhaustive long-session and parity checks.
