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
| Development | [R116 High](../.codex-attachments/r2-check/Streets-of-Prague-eea9ee1-R116/Play-1080p-High.cmd) · e299a037 executable · five checksums verified |
| Latest matched drives | Wilsonova 960 m, High, DX12 Immediate with light input. R113 control 118.1 FPS, p95 11.94 ms. R116 174.8 FPS, p95 9.27 ms. |
| Main problems | The 1.32 km extension completed but support for 63_67 held for 508 ms. Check VSync cadence, constrained worker contention and repeated uploads. |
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

1. [ ] Reuse unchanged presentation rows and uploads. Invalidate for motion,
   interpolation, camera, transfers, scene, tile, lighting and device changes.
2. [ ] Test pedestrian visibility before pose and instance preparation. Check
   all views, shadow casters, boarding, umbrellas and sudden camera turns.
3. [ ] Reuse stable crowd identities, support samples and obstacles. Check
   bridges, removal, moving blockers, held actors and replacement.
4. [ ] Count tree casters and measure GPU shadow passes where supported. Cull
   conservatively for the sun view including offscreen and low-sun shadows.
5. [ ] Validate and pack each row once. Preserve identity checks, failure
   atomicity, peak accounting and the previous valid picture.
6. [ ] Refresh costly service resources on real input or readiness changes.
   Include quality changes, worker results, new scenes and device recovery.
7. [ ] Amortize repeated visibility tests conservatively. Reconsider hidden
   geometry promptly. Check turns, jumps, elevation and replacement.
8. [x] Separate probe and pose uploads, command recording, encoder finish
   and queue time. Sample the optimized DX12 build against locked wgpu 30.0.2.
   Compare serial and parallel passes in one ordered submission, including
   CPU contention, GPU time and p95/p99 in the full city. Evaluate batching,
   bundles, indirect draws and the likely gameplay gain of direct DX12 before
   considering any backend change.
9. [ ] Prioritize motion above 60 FPS. Count repeated camera, player and
   nearby actor poses per present. Compare accepted-snapshot interpolation
   with the fixed-step baseline, including input delay, identity changes,
   holds, cuts, teleports and resets. Keep simulation state authoritative.
10. [ ] Test two 120 Hz Rapier substeps per 60 Hz city tick with and without
    interpolation. Check force and input timing, suspension, contacts, events
    and delivery of intermediate poses. Compare pacing and headroom on the
    same High 1080p drives, walks and dense scenes before changing defaults.

**Motion at high frame rates.** On the same station drive, the 60 Hz
control (`oneD13`) submitted 161 FPS but only 60 distinct moving player
positions per second. Close to 17 m/s, 63% barely moved the chase camera,
then the car advanced 28 cm. Blending two accepted poses (`oneID13`)
delivered 156 position changes per second at 158 FPS, with p95 9.61 ms
in both. The median time from API steering change to a submitted half
response rose from 12.35 to 17.31 ms over 199 samples per run. These are
game submissions. The Windows desktop reports 59 Hz, so they cannot
establish panel scanout or input-to-photon latency. Sampling immediately
after simulation (oneID14) reduced average cruise distance error from
4.68 to 1.07 cm per frame, with 16.57 ms median half response.

On the shared driving segment before the bridge, the five D13 modes
showed 60, 160, 59, 118 and 155 distinct positions/s respectively for
60 Hz, interpolated 60, two 120 Hz solves showing only the final pose,
showing the real midpoint, and blending both. Simulation CPU per advancing
frame rose from 3.19 to 3.53 ms with two solves. Keep 120 experimental.
At the bridge the 120 Hz sedan stopped across the lane in several runs
while the 60 Hz peer continued north. Do not rank failed full routes.
Under changing host pressure a separate camera-image wait lasted 36 s
near (-2125, 2774) and an unfunded collision job waited 26 s near departure.

With the same 4 GiB cap in `oneD15` / `oneID15`, the station drive ran
at 139.6 / 139.4 FPS. The middle of the drive showed 57 / 137 different
player poses per second. Cruise distance error fell from 10.2 to 1.3 cm
per submission. First steering response took 11.6 / 11.0 ms median, half
response 11.6 / 15.4 ms. Among moving samples with continuous identity
within 60 m, the blended picture repeated no positions in 1,240 walker
and 3,031 traffic frames. The unblended run also waited 1.4 s at tick
2402 for two world jobs and a 33 ms collision rebuild of (59,64). It
had prepared and discarded that street twice. Treat this as a separate
streaming problem when comparing the two modes.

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
