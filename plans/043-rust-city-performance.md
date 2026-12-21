# 043 · Rust performance from pavement to skyline

20 December 2026 · Native first · Browser strategy open

Make movement through Prague smooth while keeping the street detailed, the
overhead view readable and the skyline continuous in flight. Start with work
that interrupts play. Measure steady frame cost separately.

## Starting point and scope

- [x] Wait for the Windows thread integrating `origin/main` to finish. Record
  the resulting Rust revision, upstream reference, map, banks and build
  settings. Work from that integration, preserving the other checkouts,
  packaged previews, local profiles and concurrent art changes.
- [x] Recheck the relevant paths against that revision. Start with existing
  recordings, offline fixtures and focused tests. Keep live game runs for
  the later measurement stage.
- [ ] Retain wgpu, Rapier, the fixed simulation step and the existing rules
  for saves, actor ownership and randomness. Keep the work separable so a
  losing experiment can be dropped independently.

This complements [Plan 042](042-rust-engine-port.md). Keep both the TypeScript
game and Rust browser host intact. Rust replacing TypeScript in the browser
remains an option. Maintaining TypeScript for the web alongside native Rust
also remains an option. Neither retirement nor permanent dual maintenance is
decided here. Share map semantics, tests and data formats where useful. Let
storage, workers, memory budgets and GPU submission differ by host.

## 1. Find the waits that players feel

Two independent cases deserve attention. Both recordings predate the December
map integration.

| Case | Existing evidence | Question |
| --- | --- | --- |
| Windows preview on 19 December | The [stutter report](../todo.md) records 22 frames in 4.66 s. Parking preparation overlapped the slowdown. | Which frames stalled in simulation, installation, presentation or a queue wait? |
| Vršovice to hlavní nádraží by train | [R1218, R1219 and R1222](../docs/rust-port-status.md) sampled pedestrian placement holds of 25.9, 24.8 and 22.7 s at tick 330. Each saw 44 distinct tile loads. | Which queries actually needed each tile and what did each worker build? |

- [ ] Correlate existing frame, worker and tile records by scene, generation,
  tile and time. Separate queued time, worker duration, installation, GPU
  completion and held simulation steps. Report missing observations and
  overlapping jobs. A scripted wait cannot establish live FPS.
- [ ] Check whether existing diagnostics can explain the preview stutter.
  If needed, add a bounded history for long frames and held steps with
  parking, quality changes, required tiles, CPU stages and GPU waits. Keep
  expensive formatting off the frame path. Compare overhead on and off.

## 2. First optimisation · pedestrian placement

The [spawn cursor](../rust/crates/sop-core/src/crowd/spawn_cursor.rs) can try
an edge far outside the arrival district. In the R1222 recording, 39 of 44
loads were observed with CPU demand and no GPU demand while loading. Some
later became visible. Use this distinction to choose work by consumer.

- [ ] Record the placement phase, selected edge and exact support bounds.
  Verify distant choices against the integrated walk graph and random draw
  order. Check for redundant region requests before changing the builder.
- [ ] Compare the [native worker](../rust/crates/sop-native/src/streaming.rs)
  with the shared [support builder](../rust/crates/sop-world/src/tile_job.rs)
  used by the [browser worker](../rust/crates/sop-web/src/source/job.rs).
  Start with remote, pedestrian-only queries. Exclude imminent physics,
  parking, visible tiles and shared requests that need complete data.
- [ ] Compare answers for ground, levels, roofs, authored landmarks, steps,
  fences, roads, doors and movable furniture. Apply live changes at query
  time. Use the complete path when equivalence is uncertain. A support
  result must never mark visual geometry or physics colliders ready.
- [ ] Test stale jobs, low memory, cancellation and promotion to a full tile.
  Compare the complete trip including later loads. Require identical actor
  identities, placements, random draws and boarding outcomes. Report wait,
  preparation work, peak memory and bytes rebuilt on promotion.

## 3. Prepare the static city offline

Start with measured pedestrian queries. Store immutable walk-edge samples and
tile dependencies, then evaluate terrain, collision inputs, parking candidates
and indexed render meshes one family at a time. Key each product by source
and neighbour data, format version and relevant settings. Support partial
rebuilds, bounded reads and fallback to the current builder for missing,
stale or dynamically generated content. Test cold load, warm return, package
growth, decode cost and peak memory before extending coverage.

## 4. Stream around the journey

Extend current velocity and passenger lookahead with road branches, destination
stations and travel time. Give required ground and collision work priority.
Cancel obsolete speculation on a turn, route change or teleport. In flight,
predict a swept area from speed, altitude, camera direction and descent.
Prepare roofs, obstacles and landing surfaces before the aircraft reaches them.
Check fast turns, sudden braking, reversing and a diverted landing under pressure.

## 5. Visibility and detail from street to air

Build on the [camera-height-aware sweep](../rust/crates/sop-render/src/street_visibility.rs).
Prototype a coarse city layer for terrain, the Vltava, bridges, blocks, trees
and landmark silhouettes. Measure the cost of keeping it resident. Swap in
detailed pages only when ready.

| View | Policy | Failure to check |
| --- | --- | --- |
| Street and low flight | Use precomputed visibility only inside verified camera volumes. Keep uncertain geometry visible. | Missing courtyards, intersections or tower tops |
| Overhead | Select by camera footprint and projected size. Preserve road markings and roof shapes. | Illegible streets or missing blocks |
| Rising above roofs and flying | Exit street restrictions as soon as the eye leaves their valid volume. Use projected size and conservative terrain occlusion. | Vanishing skyline, holes, popping or late landing geometry |

Use the camera position even when it differs from the player. Keep shadows,
mirrors, probes, simulation and physics independent of main-camera culling.
Compare against culling disabled at pedestrian height, third person, normal
overhead zoom and throughout takeoff, low flight, orbit and descent over the
river, Petřín and a dense district.

## 6. Reduce steady frame cost

- [ ] Measure per-pass CPU encoding, GPU time, uploads and visible geometry.
  Try reusing packed vertex and index bindings in the sun shadow pass, as
  the main pass already does. Preserve draw order and caster selection.
- [ ] Profile traffic, crowds and pose updates. Reuse unchanged presentation
  data first. Evaluate cheaper distant updates only where contacts, time,
  mission events and deterministic continuations remain correct.
- [ ] Consider indirect drawing, compute culling or shadow caching only where
  measured costs justify them. Keep a direct path for comparison.

### Windows follow-up after Plan 045

Finish [Plan 045](045-rust-simulation-waits.md) first. Use its completed
build as the baseline for this queue. Check what changed since R101 and
reuse evidence from 045 where it covers the same question. Keep simulation
holds visible in the whole-drive results even when analysing ordinary frames
separately. See the [native profiling guide](../.agents/skills/performance/references/native-performance.md).

#### Historical evidence from the R101 drive

Local run `.codex-attachments/r2-check/ambient101a`, interactive epoch 2,
after drive start through the final driving step. Excluding frames marked
`fixed_step_held` left 5,208 frames. The profiler reported 9.23 ms mean CPU
work, including 4.51 ms for draw encoding and submission, 2.48 ms simulation,
1.55 ms extraction and 0.43 ms stream installation. Picture preparation
averaged 0.84 ms. Avoid summing overlapping measurements.

- 1,761 frames (34%) immediately followed another unheld frame at the same
  physics step. These averaged 1.28 ms extraction and 196 kB of uploads.
  Camera, animation and streaming changes can still require fresh work.
- The renderer submitted about 294 simple person instances per frame.
  Measure how many contributed to each view before estimating savings.
- Main geometry averaged 6.21 million triangles per frame. Sun shadows
  refreshed on 2,057 frames (39.5%), averaging another 5.07 million triangles
  per refresh across all casters. GPU timings were unavailable. These counts
  cannot establish tree cost or predict an FPS gain.

#### Ordered experiments

1. [ ] **Reuse unchanged presentation data.** Compare consecutive redraws
   with and without a physics advance. Trace vehicle transforms and ownership
   checks in `native_motion_bridge.rs` and uploads by buffer. Reuse unchanged
   rows while preserving camera movement, interpolation, tile replacement,
   actor transfers and device recovery.
2. [ ] **Filter pedestrians before pose preparation.** Compare the early
   visibility check in `src/people.ts` with `native_cycle_view.rs` and
   `simple_people.rs`. Count candidates, packed poses and submitted instances.
   Keep simulation intact and account for shadow casters, boarding, umbrellas
   and camera turns. Verify normal overhead zoom and eye height.
3. [ ] **Reduce crowd bookkeeping.** Count support checks and index and
   obstacle rebuilds in `native_crowd.rs` during preparation and refresh.
   Reuse stable membership. Invalidate position and terrain data independently.
   Exercise spawn, removal, moving obstacles, bridges and held actors.
4. [ ] **Cull tree shadow casters.** Compare TypeScript tree page bounds
   with the full eligible ranges in `standing_trees.rs`. Test conservative
   sun-camera culling and measure tree-only triangles and shadow pass time.
   Check low sun and shadows cast into view by trees behind the camera.
5. [ ] **Avoid duplicate validation and packing.** Trace `validate_mixed` and
   `mixed` in `sop-render/src/avatar/city.rs`. Measure how often simple rows
   are packed twice. Trial single-pass staging while keeping identity checks,
   memory accounting and the previous valid picture on failure.
6. [ ] **Skip redundant service preparation.** Profile transport, responders
   and street furniture in the native extraction loop. Separate cheap early
   returns from repeated work. Trigger proven redundant work on input changes
   and worker completion. Test new scenes, quality changes and device loss.
7. [ ] **Spread visibility tests across frames.** Compare `src/occlusion.ts`
   with native per-object tests. Rust already runs the sweep on a worker.
   Try less frequent retests for previously visible objects, promptly reconsider
   hidden objects and invalidate stale results on camera jumps and tile changes.

For each item, record the measured cost, matched comparison, correctness
checks and decision. Move on when profiling rules out a suspected cost.
Report any regressions in Plan 045 waits and retest the combined build.

## Acceptance and browser decision

Use a matched release build, save, map, weather, camera, population, route,
resolution and graphics tier. Compare cold and warm passes in both orders.
Track raw frame p50/p95/p99 and worst interval, counts over 50 and 100 ms,
simulation seconds per real second, required-data waits, peak CPU/GPU memory,
startup and input latency. Check actual travel and visual coverage. Start with
the existing 60 Hz at 1080p target. Treat higher refresh rates as exploratory.
Record results and rejected trials here, keeping raw captures under local
`docs/evidence/`. Retest the combined changes.

Before deciding the browser future, compare the TypeScript and Rust browser
builds on the same journeys and representative desktop and mobile devices.
Include download size, time to play, memory, controls, saves, feature coverage
and maintenance cost. Estimate dual maintenance using a real map change and
a gameplay fix carried through both implementations. Present that evidence
before changing which versions ship.

## Work log · 20 December 2026

The Windows integration finished on `codex/rust-main-7a00574` at `8502fcd7d`
with upstream `7a00574d9`. Its Prague survey is dated 19 December, 13:53:33 UTC.
The map index SHA-256 starts with `0e376a0c2d5b423c` and the runtime asset
catalogue with `636c6609f63933d3`. The delivered preview disables police and
scheduled services after a first-step freeze. Keep that issue separate from
the earlier railway wait. Recheck full-service startup before a live comparison.

**Preview evidence.** The preserved log records frames 5462 to 5484 from
22:36:52.927 to 22:36:57.587 UTC. The parking message for 1,514 accepted
vehicles occurs between those samples. Individual frame stages are absent.
The [native hitch history](../rust/crates/sop-native/src/native_hitches.rs)
already collects CPU and queue information. Extend that data with per-frame
parking and quality transitions before building another profiler.

**First change.** Shared pedestrian placement now reuses a cumulative length
index for each frozen walking network. Draws close to floating-point boundaries
fall back to sequential subtraction. The original work charges remain in force.
Fresh measurements can reject an indoor candidate without requesting a tile.
Actual positioning still waits for terrain, including the final fallback.
The support-only tile builder remains a separate experiment.

**Offline evidence.** Rust 1.100.1, Windows gnullvm, release. On six survey
tiles around the station, all 2,400 seeded selections from 925 walking edges
matched the scan, including remaining work. Six alternating runs measured
1.567–1.582 ms for the scan and 0.083–0.092 ms for indexed selection per
2,400 draws. The index adds 7,400 bytes of lengths plus a vector header and
total. Building the entire shared topology once took 0.227 ms in this run.
This measures selection only. It cannot predict loading time or frame rate.

From `rust/` in the integrated checkout, point `SOP_PRAGUE_DATA` at the survey
directory containing `tiles/` and run the component comparison in
`crates/sop-core/src/crowd/spawn_cursor/sampling_tests.rs`.

```sh
cargo test --locked --release -p sop-core --lib arrival_edge_selection_cost -- --ignored --nocapture
```

The 35 focused crowd unit tests and five crowd integration tests passed.
The map fixtures for the two geographic tests use the project-relative
`public/data/praha_now` directory. The shared core passed a Wasm compile check
and strict library Clippy. The broader test-target Clippy run still reports
pre-existing warnings in `birds.rs`, `play.rs` and `physical_rims.rs`. No game
run or packaged binary update was made for this change.

## Shared native and browser resource management

20 December 2026. Preserve the movement, visual quality and frame targets
above. Apply these gates to both Windows and the Rust browser host.

- [ ] Give each host configurable CPU and GPU ceilings, restricted by its
  platform and adapter safety limits. Track resident capacities, temporary
  loans, uploads still in flight and worker peaks in the same cache.
  Report linear memory and process memory separately from logical charges.
- [ ] Before allocating, subtract retained owners and live loans. Include
  old and replacement buffers during growth, partition scratch and pending
  publication. Reduce worker concurrency and reclaim idle or unpinned
  optional data first. Never evict collision supporting a live actor.
- [ ] For geometry that does not fit in one pass, stream bounded batches
  with exact attributes, winding, materials and collision coverage. Account
  for accumulated output and publish atomically. Check cancellation between
  batches. Keep input, arithmetic, triangle, iteration and address limits.
- [ ] Use support-only pedestrian dependencies. Delay optional visual
  detail under pressure and restore it when credit returns. If required
  support cannot fit, keep the last safe state and give a bounded reason.
- [ ] Exercise the December 19 police search and restore near Petřínská
  (52_61, 262,851 GroundBase corners, prior shared cap 262,144). Verify
  matching map hashes, actual rendered frames, player support and Rapier
  contacts on both hosts. Retain the original failure and test one byte
  short, exact fit, simultaneous workers, cancellation, stale completion,
  repeated recovery and a second dense tile. Require no partial publication,
  leaked loans or growth across cycles after warm-up.
- [ ] Repeat matched walk, drive and arrival runs at normal and reduced
  budgets. Record p50/p95/p99 and worst frame, time blocked by stage,
  peak retained and transient bytes, worker overlap and deferred detail.
  Reject speedups that shift a stall to arrival or alter critical gameplay.
  Record cold and warm runs separately and keep platform-specific gaps open.

