# Native performance

## Choose comparable evidence

- Start with existing traces. Record the executable revision, worktree, map,
  route, camera, graphics settings, device, build profile and tracing flags.
  Compare the TypeScript version used by that port. Check each active call
  path, including feature flags and early exits.
- For new runs, see `scripts/rust-bench.mjs` and `scripts/rust-bench-report.mjs`.
  The interactive report expects `metrics.json` and its matching result schema.
  Windows prerelease drives can instead have `trace.json`, `timeline.jsonl`
  and `drive.json`. Inspect the actual fields before choosing an analyser.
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
