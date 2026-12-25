# Native performance

## Keep iteration short

- When tests are slow, compare total elapsed time with Cargo's `Finished`
  and the harness's `test result` lines. Look for build locks, toolchain or
  target changes and repeated compilation. Compare a warm repeat with a
  representative edit. A warm rerun alone says little about edit latency.
- For a native binary test, use `test-native-fast` where available. See
  [focused Rust checks](../../scene-testing/references/native-scenes.md#focused-rust-checks)
  for the equivalent Cargo invocation and fixture selection. Avoid running
  two Cargo jobs against the same target directory at once.
- For a performance idea, profile the suspected work first. Use a short
  matched release run to check the direction of change. Repeat on the
  final executable with trial switches removed before attributing a gain
  to that build. Distinguish a smoke check from a timed comparison.

## Compare two native games

For a live street walk in both cameras, run from the checkout root with
two saved release binaries. Use a matched map and asset set throughout.

```sh
node scripts/rust-compare.mjs --baseline old.exe --candidate new.exe --mode quick
node scripts/rust-compare.mjs --baseline old.exe --candidate new.exe --mode thorough --hours 14,22
node scripts/rust-compare.mjs --baseline old.exe --control --mode thorough --hours 14,22
```

- Quick mode screens the idea in one pair. Thorough mode runs ABBA per
  hour with longer walks. Use the same options for the A/A control.
  Both views share one game load per build and hour. Screenshots are taken
  before the timed walks. Expect some variation in live traffic.
- Defaults are Bořivojova at 14h, High, 1600 × 900. Override with `--spot`,
  `--hours`, `--quality`, `--size` and `--views`. Choose a named street with
  parked cars and a clear two-metre path in the heading direction.
  `--map` selects a prepared Prague edition and `--assets` the public root.
  Use `--dry-run` to validate inputs and inspect the plan without launching.
- Inspect `report.md` and `results.json` in the printed evidence directory.
  Check the pictures, distance, parked counts, frame tails, CPU cost,
  GPU sample coverage, held time and completed steps. The runner withholds
  a pair's delta if the starts differ by over 0.6 m, distance by over 15%
  or parking counts differ. Inspect the cause before repeating a failed run.
  Use the route-specific tools below for driving or first-use issues.

## Choose comparable evidence

- Start with existing traces. Match the executable hash to the worktree,
  revision and local edits. Check active flags and early exits. For a port
  comparison use the TypeScript revision the port was based on.
- Match map and asset versions, route, camera, graphics tier, resolution,
  presentation mode, device, build profile, diagnostics, population and time
  of day. Verify that the expected work is present. A fall in draw counts
  can mean missing facades or cars.
- `scripts/rust-bench.mjs` uses the checkout's Újezd data at 1920 × 1080.
  Its default qualification runs three rounds of long drives, walks and
  transitions. For a short initial check of those routes, set
  `--suite=qualify --runs=1 --seconds=10`, a distinct `--out=...` for each
  build and `--binary=...` for the intended release program. The transitions
  still run for 18 seconds. Label this short run as preliminary even though
  the suite is named `qualify`. The smoke suite includes an intentional stall.
  For a full-city issue, reproduce the actual route with matching live traffic.
- Check the result schema before using `scripts/rust-bench-report.mjs`.
  Windows prerelease drives can have `trace.json`, `timeline.jsonl`
  and `drive.json` instead of `metrics.json`.
- Run one game at a time. Repeat matched release builds in alternating order.
  Check completion, distance, elapsed time, dropped frames and trace failures.
  Keep short or failed routes as diagnostic evidence. Report each run separately.

## Is the simulation advancing?

Select the interactive scene epoch and driving window from the actual route
markers. Exclude menus, warmup and intentional pauses. Keep consecutive frame
numbers. A repeated physics step can be normal when rendering faster than the
fixed simulation rate.

- Where available, sum valid `interval_ms` on `fixed_step_held` frames by
  `consumer_wait`, including unlabelled frames. Also measure the longest
  contiguous hold across changes of consumer. Break runs at gaps and epoch
  changes. Check completed world steps and visible motion for stalls the flag
  misses. Report wall time, frame intervals and simulation progress together.
- A wait label identifies where progress stopped. Trace the requesting actor,
  tile, operation and worker before assigning a cause. A single police label
  can cover patrols, officers and aircraft. Timeline samples may repeat a
  step. Count samples separately from events and elapsed time.
- Compare the TypeScript fallback when data is missing. For optional ambient
  work, try bounded retries, deferral or keeping the last valid picture.
  Recheck occupancy and ownership when publishing. Preserve active patients,
  missions, imminent contacts, ground support and scene/device validity.
  Distance alone cannot establish that a collision tile is safe to skip.
  Check total waits after a change, since work can move to another consumer.

## What repeats on ordinary frames?

- Analyse unheld frames separately. Split consecutive redraws with unchanged
  `physics_step` from frames that advanced. Compare extraction, simulation,
  uploads and draw counts. Camera movement, interpolation, lighting and
  streaming can still require fresh work. Verify which inputs changed before
  reusing a result.
- Trace a representative actor from simulation through visibility, pose
  selection, validation, packing and upload. Look for repeated roster rebuilds,
  checks of immutable data and transforms built before visibility filtering.
  Verify invalidation on spawn, removal, tile replacement and camera changes.
- Separate shadow redraws from reused shadows. Check culling against the
  relevant camera, including offscreen casters. Submitted instances and
  triangles describe workload. Use GPU timestamps to establish GPU cost.
  Queue submission time is CPU time, and worker timings can overlap it.
  Avoid summing nested spans or treating a reused worker result as a new job.
- Report frame interval median, p95, p99 and worst frame alongside throughput.
  Distinguish measured costs, suspected waste and verified savings. Use focused
  Rust tests and matched drives to check behaviour and performance. For visual
  changes compare normal overhead zoom and pedestrian eye height.
