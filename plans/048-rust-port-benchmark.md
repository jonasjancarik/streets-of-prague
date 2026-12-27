# 048 · Was the Rust port worth it?

**Status** — Proposed

Measure how much performance the Rust and wgpu port gained or lost at comparable
quality, then account for the additional detail and simulation in today's game.
Evaluate the experience of playing both versions, including any pauses hidden by
high frame rates.

Related work includes the [engine port](042-rust-engine-port.md),
[city performance](043-rust-city-performance.md) and
[simulation waits](045-rust-simulation-waits.md).

## 1. Recover the historical baseline

- Find the last stable, playable TypeScript revision before the migration.
  Record the commit and restore it in a separate worktree.
- Recover the matching dependencies, generated map, models, textures and other
  assets. Record versions or hashes and how to reproduce the build.
- Confirm that buildings, objects, traffic and pedestrians load correctly.
  Check for failed requests, missing models, fallback geometry and console errors.
- Inventory features and data changes since that revision. The old loader may
  be unable to read today's assets. Keep the historical data intact and limit
  compatibility work to small, documented changes.
- If an exact recovery proves impossible, identify the closest working snapshot
  and document the differences before interpreting results.

## 2. Establish four configurations

| Configuration | Purpose |
| --- | --- |
| Original TypeScript browser build with period data | Establish the historical experience |
| Native Rust at comparable detail | Estimate the performance change at similar workload |
| Current native Rust with current data and features | Measure what players get today |
| Rust browser build using WebAssembly | Assess browser viability and the cost of the browser path |

Use existing Rust switches to match draw distances, building detail, object
density, population, lighting, shadows and effects. Use common assets where both
loaders support them. Record unmatched features and differences in map coverage.
Where practical, run Rust in the browser at parity as well, using the same browser
and hardware as TypeScript. That helps separate the native platform advantage
from the engine changes. No single comparison isolates the programming language.

**Start small.** Run the historical and parity builds on Bořivojova in both
views. Review screenshots and workload counts before expanding the matrix.
If parity is impractical, report the observed workload differences and limit
claims about the cause of any speedup.

## 3. Build a repeatable scene suite

| Scene | Workload |
| --- | --- |
| Bořivojova | Dense housing, parked cars, street furniture and façades |
| Wenceslas Square | Traffic, crowds and commercial buildings |
| Old Town Square | Complex architecture |
| Charles Bridge | Landmarks, pedestrians and long sightlines |
| Vltava embankment | Reflections, water and distant geometry |
| Residential outskirts | Low-density baseline |

Record geographic coordinates, camera height, heading, pitch, field of view,
normal top-down zoom, time of day, season and weather. Use the same population
seed where supported. Include daylight and a night lighting check.

For each scene, capture a stationary view after streaming settles and a walk
in both normal top-down and first-person views. Add a driving route through
multiple streaming regions where roads allow it. Match routes by world position,
distance and speed. Record how much real time each route takes to complete.

## 4. Check visual and simulation parity

Save paired screenshots and a workload record for every comparison.

- Verify nearby windows, doors, balconies and trim at pedestrian eye height.
  Check normal overhead readability separately. Record the active building LOD
  and detailed wall count in each view.
- Record visible triangles, draw calls, street furniture, parked and moving
  vehicles, visible pedestrians and total simulated entities where available.
- Record loaded and missing required tiles, shadow resolution and coverage,
  actual framebuffer dimensions and internal rendering resolution.
- Verify that the simulation advances during live tests. Keep stationary,
  paused rendering measurements separate from live gameplay.

Reject invalid stationary comparisons caused by missing geometry, loading or
camera drift. Preserve stalls and late geometry during movement as results.
Mark unavailable counters explicitly and explain any differences in definitions.

## 5. Measure performance

| Area | Measurements |
| --- | --- |
| Frame delivery | Average FPS, 1% lows, median, p95 and p99 frame times |
| CPU | Simulation, extraction, rendering preparation and main-thread waits |
| GPU | Scene, shadows, lighting and post-processing time where available |
| Memory | RAM, VRAM and peak allocations, with browser overhead identified |
| Streaming | Tile latency, visible pop-in, stutters and held simulation steps |
| Startup | Cold and warm launch to playable state and to fully detailed scene |
| Scalability | Maximum population and detail that sustain 60 FPS with simulation keeping pace |

Use production builds on the same machine. Record OS, driver, browser version,
graphics backend, power settings, refresh rate and any unavoidable frame caps.
Warm shaders and caches before steady-state measurements. Measure cold startup
separately. Run one game at a time, repeat each condition at least five times
and balance the order across builds. Keep capture and logging overhead comparable.

Report individual runs, medians and spread. Compute average FPS from total frames
and elapsed time. Define 1% lows consistently across builds. Compare game seconds
with real seconds and show the longest movement pause. Keep unfiltered gameplay
results primary and label any analysis excluding streaming or physics waits.

## 6. Check hardware sensitivity

Start at 1920 × 1080 on the RTX 5060 Ti. Repeat representative scenes at
1280 × 720, 2560 × 1440 and 3840 × 2160. Verify the actual rendered dimensions.
Use the resolution sweep to identify sensitivity to pixel load.

If available, repeat the key comparisons on an integrated GPU or older discrete
GPU. Record CPU and memory differences too. Higher resolution on a fast GPU
cannot establish performance on weaker hardware.

## 7. Account for new features

Starting from Rust parity, re-enable groups in stages where existing switches
allow a clean comparison.

| Stage | Change |
| --- | --- |
| A | Rust at historical detail |
| B | Improved façades and architecture |
| C | Additional furniture and environmental objects |
| D | Increased traffic and population |
| E | Improved lighting and shadows |
| F | Remaining features in the current game |

Record incremental CPU and GPU milliseconds, memory, object counts and visual
changes at each stage. Note interactions and features that cannot be separated
cheaply. Compare the final stage with the original build at each version's best
playable settings as a separate player-facing result.

## 8. Assess engineering trade-offs

Compare native distribution, browser accessibility, platform support, clean and
incremental build times, development iteration, maintenance burden, memory
management, parallelism and remaining functionality gaps. Use concrete examples
from building or changing features in both versions. Distinguish measured
benefits from future opportunities.

## 9. Deliverables

Keep experimental changes in separate worktrees. Store local measurements,
screenshots and reports under `docs/evidence/rust-port-benchmark/`.

- Reusable benchmark scripts, build instructions and scene definitions.
- A manifest of commits, data versions, settings and known mismatches.
- An interactive screenshot comparison for both camera modes.
- Timing and workload tables, frame-time charts and a feature cost breakdown.
- A ranked list of regressions and opportunities, with a written verdict.

## 10. Decision criteria

1. Is Rust faster at comparable visual quality and simulation load?
2. How much more detail and simulation can it sustain at the same frame rate?
3. Is gameplay smoother, including during streaming and movement?
4. How has the migration affected browser accessibility and performance?
5. Given the measured benefits, remaining gaps and engineering cost, would we
   choose the port again?

Give each question a separate answer and confidence level. Where differences
fall within run-to-run variation or workloads diverge substantially, state
what remains unresolved.
