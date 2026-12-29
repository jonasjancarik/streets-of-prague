---
name: performance
description: Measure or improve Streets of Prague performance in native Rust and browser TypeScript. Use for slow test and build cycles, frame pacing, input lag, simulation stalls and freezes, streaming, GPU work and before/after benchmarks.
---

# Performance in Streets of Prague

## Choose the measurement

- For native Rust, Windows traces or a port comparison, read
  [Native performance](references/native-performance.md). Check which worktree
  produced the binary. For a freeze or delayed input, [measure the affected
  window](references/native-performance.md#measure-a-live-stall) against
  both simulation progress and frame delivery.
- For slow native tests, first separate queue time, compilation, startup and
  test execution. Use the [focused Rust checks](../scene-testing/references/native-scenes.md#focused-rust-checks)
  to avoid rebuilding a game just to run a unit test.
- For the TypeScript game, read [Browser performance](references/browser-performance.md).
  Start at **Measuring** for `scripts/bench.mjs`, **Stalls while driving** for
  hitches or **On a phone** for mobile. Check the browser commit guidance before
  integrating a change.

## Scale the work to the decision

1. **During edits**, use existing traces and the smallest check that exercises
   the changed code. Verify it ran and that the expected work is present.
2. **Screen an idea** with a short matched comparison on the affected route
   and camera. Stop early if the idea breaks behaviour or misses the intended
   work. Treat this first comparison as provisional.
3. **Verify a candidate** with relevant regression tests and repeated matched
   runs on the final build. Cover the requested views and conditions. Alternate
   baseline and candidate order. For small or sign-changing results, compare
   the same build against itself under the same conditions. If that difference
   rivals the effect, report the result as inconclusive.
4. Report what changed in CPU or GPU cost, frame times and visible motion
   separately. Preserve individual runs and explain exclusions. Keep local
   evidence in `docs/evidence/` or `screenshots/`.

Use the existing game queue in `scripts/game-lock.mjs`. For steady-state
timings, warm both variants and keep screenshots and expensive tracing outside
the timed windows. Measure cold loading or a first-use hitch separately when
that is the issue.
