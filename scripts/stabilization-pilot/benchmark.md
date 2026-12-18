# Offline three-journey comparison

Run from the repository root with Node 24. This reader opens only explicit, finished receipts. Keep comparison plans and evidence sidecars in a separate evidence directory. Never modify earlier runs. The report awards no qualification.

```powershell
node --test --test-concurrency=1 scripts/stabilization-pilot/benchmark.test.mjs
node scripts/stabilization-pilot/benchmark.mjs letna .codex-attachments/r1177a-playable-batch/pilottaxi-1797617594462 .codex-attachments/r1177a-playable-batch/originaltaxi-1797618450676
node scripts/stabilization-pilot/benchmark.mjs compare path/to/plan.json
```

## Initial L1 observations

The two Letná attempts have the same frozen digest `60a3db141af670999a281467ea29e2d4a3662862ee4fef1c5f6b12d88926e2c4`, beta-1fc762a18d6a, reference ce295e034, seed 11, initial draw 31490, state 502305152, clock 133200, and identical projected initial state. The first 353 recorded control and RNG rows agree. The broader initial checkpoint already differs in tram picture publication (40 pilot, 37 original) and streaming memory. Crowd poses also differ at tick 233. Neither run completed. The recorded launch flags and runner labels alone cannot authenticate identical measurement boundaries, deadlines or capture schedules.

| Observation | Pilot | Original |
|---|---:|---:|
| Attempts / completed | 1 / 0 | 1 / 0 |
| First step receipt at tick 190, seconds from launch | 41.685 | 42.612 |
| First step receipt at tick 233, seconds from launch | 42.381 | 43.976 |
| First step receipt at tick 353, seconds from launch | 43.225 | 45.193 |
| Reported setup to ready, ms | 37843 | 38753 |
| Failed runner interval, ms | 5413.68 | 75486 |
| Full failed wall time, ms | 44320 | 115643 |

These runner intervals start at different boundaries. Each outer wall time includes its own launch and shutdown. Zero successful pairs, no repeats, no speedup estimate. No T15, foot or validated checkpoint sample is included in this initial report.

- **Pilot** requested 12 neutral controls at 353. Ten completed at 363, followed by a retained Refuse prefix at R2 step 364. Comparing completed 121464 draws with the later 121481 draws was a test defect. The hold cause remains unresolved. The taxi was Coming. Recheck with the corrected batch reader and an uninterrupted baseline.
- **Original** reached destination selection. At 5982 the last meter sample identified cab 73:2. At 6050 the session still said Riding but that actor was loose, with tram 133 part 2 contact. Reading a null id was a test defect. The receipt ends before ce295e034 taxi.ts could demonstrate its next-update agent-loss handling. Both the terminal outcome and the impact cause are unresolved. Retain the next ordinary same-run update before classifying. No paid arrival credit.

## Integration collection

Have the owner schedule serial uninterrupted attempts and retain all failures. Aim for at least three original/pilot pairs per journey per frozen condition. Use a new pair ID per repetition. Alternate order when feasible. Collect the same timings and telemetry on both sides, including trace/capture cadence. Respect the ordinary game lock, direct user authorization and opt-in tracing. All paths in this plan and sidecars resolve from the plan directory. Each attempt directory must have its final outer result.json. Example plan:

```json
{"attempts":[
  {"dir":"orig-1","pair":"taxi-1","retry":0,"evidence":"orig-1-proof.json"},
  {"dir":"pilot-1","pair":"taxi-1","retry":0,"evidence":"pilot-1-proof.json"},
  {"dir":"pilot-1-retry","pair":"taxi-1","retry":1,"evidence":"pilot-1-retry-proof.json"}
]}
```

For launch failures before runner initialization also supply runner (original or pilot) and scenario (taxi, tram or foot). Attempts with missing evidence remain visible and excluded. Do not mix different builds or routes as retries. Use a new cohort after a fix. List each attempt once, including aborted runs, without gaps in retry indices. The final successful attempt may contribute after earlier failures under identical verified conditions. A second success must start a new pair.

The reader loads owner.json, beta-launch.json, live.json or trial/0-initial.json, comparison.json or trial/result.json, and the original partial.json effective array or trial/effective.jsonl. It normalizes only the private save path and test port in launch flags. It checks full observed initial state including actual scene, services, session, poses and streaming via R1176 replayState. It also checks the initial projection and actual binary digest. A common name or declared seed is insufficient. Supply these additional sidecar fields, captured by the owner from the same run.

- **protocol** includes route and SHA-256 digests of the verified map index, initial profile contents, hardware/driver, instrumentation settings, deadline table, success criteria, timing boundary specification and initial actor evidence. The exact keys are mapSha256, profileSha256, machineSha256, instrumentationSha256, deadlinesSha256, criteriaSha256, timingSha256 and initialActorsSha256. Keep the hashed inputs for review. The utility checks shape and equality of supplied digests. Integration must authenticate the underlying artifacts. Include actual path, start and intended stop or edge identities in route. Different protocols are never pooled.
- **timing** contains readyMs and doneMs measured on the same monotonic clock from launch. Ready is the first fully initialized gameplay Status before journey controls. Done is the final required check or failed assertion. The outer elapsed field extends through process teardown. Keep full timings even on retries. Legacy runner setup_ms and runtime_ms are reported verbatim separately.
- **trace** optionally points to a complete JSONL of R1176 controls, draw counts and states, in native tuple or indexed pilot format. Require fullTrace true and completedFrames equal to the independent sum of completed external inputs. Include all controls through reload with epoch boundaries in the owner log. A preboarding tape alone is insufficient. Do not derive extra rows from accelerated world ticks. The owner must retain actual command, boundary and effective tapes.
- **stages** optionally lists name, tick, elapsedMs from launch, stateSha256 and controlsSha256 for shared landmarks. Reports distinguish shared tick and state evidence from timing eligibility. **outcome**, **cause** and **review** record the observed result separately from its explanation, earliest mismatch, receipt path, prior inputs, clock, affected actor and next discriminating check. Use confirmed game defect, test defect, normal gameplay supported by TypeScript or unresolved pending evidence. Retain the firstDivergence field in runner results.
- **journey** holds the following verbatim Status samples or projections from successful runs. Failed or incomplete attempts contribute no paired speed estimate. Keep original tests and complete receipts intact.

| Scenario | Required journey fields | Required protocol.route fields |
|---|---|---|
| taxi | called, kerb, approach, seated, choice, terminal (last riding Status), exit, walk (at least 120 more real frames). Require Zipp, same cab, under 7 m, automatic destination arrival, exact single payment and stable wallet. | pickupEdge, pickupStation, destination 0, actual route identity |
| tram | driver, active, stops (five closed waves), saved, reloaded. Require manual T15, five distinct stops, source payout and counters, completed hand:2 save, new epoch and exact reload. | stops as ordered names, line and start identity |
| foot | selected, walking, arrival. Require ordinary map selection, genuine walking plan and picked arrival within 7 m. | name, point and start identity |

For L2 checkpoint comparisons set config.replay on the replay control and provide replay.uninterrupted (the complete baseline runner result) and replay.current (a recorded checkpoint in both results). Keep actual trace version and prefixCheckedThrough. Check the prefix against the uninterrupted control with the pilot replay verifier. Public boundary agreement cannot prove hidden solver restoration. Replay counts and costs are separate from uninterrupted pairs.

## Reading the report

Each scenario shows per-runner attempts, verified completions, diagnostic coverage, individual failure durations, retry wall cost and aggregate elapsed including failures. Missing wall data yields null. Reproducibility counts subsequent verified runs whose observed endpoint and entire effective tape match the first eligible run in that cohort. Never equate repeated failure with reliable completion. Compare setup, journey, full attempt wall time and total wall including retries independently. Report min, median, max and paired pilot-minus-original differences in milliseconds only within matched successful cohorts. Negative differences are shorter elapsed times for that measurement. No speed ratio is inferred. Inspect reasons and problems on every excluded pair and attempt.

L1 diagnostics retain real dependencies. L2 needs matched TypeScript inputs and actual RNG, clock, controls and actors. L3 still requires successful uninterrupted ordinary starts on the deployed beta, authentic Rapier, traffic, pedestrians, streaming, persistence and reload, with every original gate. L4 retains dense, long, adverse and multiple-seed runs. Seed 11 is the current supported benchmark stream. Keep other seeds separate until the reference and verifier support them. No migration recommendation before the live comparison.
