# Stabilization pilot v1

These sidecar runners leave the original journeys, assertions and failed receipts intact. Integration owns the game lock, process, frozen binary check, isolated profile, deployed map authentication, screenshots, deadlines, teardown and qualification. Do not attach to an existing test, change a running player's settings, or point the pilot at a user's profile. The tram journey writes hand slot 2. Run a fresh ordinary start for each case.

## Offline use

From the repository root with Node 24, run the following. Substitute the absolute paths of completed receipt directories.

```powershell
node --test --test-concurrency=1 scripts/stabilization-pilot/pilot.test.mjs scripts/stabilization-pilot/trace.test.mjs scripts/stabilization-pilot/loss.test.mjs scripts/stabilization-pilot/benchmark.test.mjs
node scripts/stabilization-pilot/audit.mjs pilotloss <R1180A-pilottaxi-directory>
node scripts/stabilization-pilot/audit.mjs lostcab <R1177A-lostcab-directory>
node scripts/stabilization-pilot/audit.mjs pilottaxi <pilottaxi-directory>
node scripts/stabilization-pilot/audit.mjs meterletna <meterletna-directory>
node scripts/stabilization-pilot/audit.mjs letnaretry <letnaretry-directory>
node scripts/stabilization-pilot/audit.mjs meterwait <meterwait-directory>
node scripts/stabilization-pilot/audit.mjs meterpointer <meterpointer-directory>
node scripts/stabilization-pilot/audit.mjs castlerun <castlerun-directory>
```

The offline tests use synthetic transcripts and a minimal numerical receipt fixture. They exercise each adapter and check downstream settlement, closure, reload and arrival independently. The eight historical audits are specific to the receipts in the assessment below. They require no player or modules from npm. They cannot establish a successful journey.

## Live capability gate

**Require a build that publishes `random_streams.session.{seed,state,draws}` in ordinary Status and all full command responses.** R1176 at `8d7d70a46` exposes the stream on capture metadata only. R1176A meterqueue and meterpress Status receipts cannot run this pilot. R1177A ac0f01afa provides this field. The runner refuses incomplete candidates. Never synthesize RNG state from a draw count.

Use the existing silent scripted test-port harness with explicit `--test-replay-trace`. Both `step` and `pad_step` need `batch.controls_draws_state` for every completed input frame. Keep the actual R2 scene, active ground, traffic ownership, passengers and world services. The pilot has no app launch, placement, clock, contact, mission or save injection commands. Test telemetry remains opt-in.

Call the module from the owner immediately after port confirmation, before scenario inputs. This is the preferred entry point. The repository's `ownedCommand` helper has normal project dependencies including proj4. An integration owner can instead supply its existing `ownedCommand(owner, command)` function on the owner object. Avoid a concurrent socket client.

```js
import { ownedPilot } from './scripts/stabilization-pilot/pilot.mjs';
const config = {
  source: 'ce295e034', map: 'beta-1fc762a18d6a', seed: 11,
  build: verifiedFullGitCommit, clock: 133200,
  start: ordinaryStartDescriptor, profile: freshProfileDigest,
  environment: { binarySha256, renderHz, stepBudgetMs, graphics, weather, viewport, hardware },
  actors: expectedInitialPopulation, ordinaryStart: true, isolatedProfile: true,
  runner: 'pilot', level: 'L1', suppressed: [],
  pilot: 'tram', scenario: 'castlerun'
};
await ownedPilot(config, owner, freshAbsoluteOutputDirectory);
```

Supply real launch values from the fixture, including the initial clock. For a strict repeat add `initial` from the matched result. The runner records and compares the observed walker, wallet, clock, RNG, build, active actors, mission, map installation and initial view. A manifest is a declaration, not proof of an ordinary start or map identity. Keep the owner receipt alongside it. Output directories must be new and their parent must exist.

A CLI option accepts an integration module exporting `withOwnedGame(config, run)` that acquires the usual lease, verifies launch and port ownership, awaits `run(owner)` and tears down its own child in a finally block. Alternatively `pilot(config, {call, shot}, out, reference)` accepts a guarded full-response command adapter and optional capture callback. Capture failures must propagate.

```powershell
node scripts/stabilization-pilot/pilot.mjs run manifest.json owner-adapter.mjs new-output
node scripts/stabilization-pilot/pilot.mjs run repeat.json owner-adapter.mjs new-repeat original-L2
node scripts/stabilization-pilot/pilot.mjs source source-reference.jsonl new-output/source.jsonl
node scripts/stabilization-pilot/pilot.mjs compare original1/result.json original2/result.json pilot1/result.json pilot2/result.json
```

## Scenario matrix

| Pilot | Preconditions and controls | Checks |
|---|---|---|
| taxi | Ordinary player on foot, neutral pad then taxi menu, Zipp, approach in eye-relative coordinates, interact under 7 m, confirm first destination | Same actor and firm, unchanged wallet during ride, nonzero meter, automatic Arrived exit, exact 45 Kč plus 24 Kč/km rounded to 5 Kč, wallet after 120 more ticks |
| tram | Ordinary castlerun start at Švandovo divadlo, same viewport and click at 142,42, scheduled T15, board and take over, K for an unrelated offer | Existing beginTramShift and finishTramShift drive controls and doors, five distinct closed waves, 60 + 6 per boarding or alighting, original counters and payout, completed save and confirmed menu reload into new epoch |
| foot | Set `destination` to an exact nearby searchable Czech name, outside 7 m and reachable on the actual walking graph. Confirm on map, use eye view and walkSourceRoute | Require Satnav plan, qualified connectors and query hashes, new picked arrival, cleared goal and distance under 7 m. A nearest-footpath notice cannot satisfy this pilot |

The taxi checks `src/taxi.ts` and eye movement from `src/main.ts`. Exit uses a single final input step and the last observed meter. If its rounding interval crosses a fare boundary, request terminal metres before claiming exact payment. Tram expectations come from `src/jobs.ts` and `src/missions.ts::serve`. The walking pilot uses `src/satnav.ts` and requires the actual picked event. Retain all other Plan 042 gates, original runner budgets and views. Inspect overhead and pedestrian eye-height captures independently. No performance or visual conclusions follow from these checks.

- **L1** starts with a clear street and a complete journey. Only unrelated events may be suppressed by integration. Document them in `suppressed`. Keep actual routing, walker, cab, wallet, physical obstructions, T15 timetable, crew, crowd, signals, doors, streaming and saves. Separate taxi runs accept `variant` equal to `cancel`, `accident` or `obstruction`. The last two require `pickup: {edge, station}` and the obstruction also needs `blocker: {slot,generation}`. Proximity alone cannot establish cause. Check the actor, controls and collision independently. Adverse variants do not complete the journey.
- **L2** uses one external input frame per command. Supply a matched TypeScript observer with the same initial world, actor identity mapping, session state, draw count, entropy, independent transit draws, clock and controls. The default city stream starts at 11. Compare `source.jsonl` using the exact `sourceSample` schema, units, array order and JSON SHA-256 digests in session.mjs. Record index zero and every completed frame. The first changed row or absent suffix fails comparison. The shared fields are a diagnostic subset. The native solver, transit entropy and asynchronous I/O cannot be validated from them alone.
- **L3** requires unmodified deployed beta, real traffic, pedestrians, Rapier, streaming, uninterrupted starts, successful journeys and persistence/reload. The pilots emit diagnostic evidence only. Taxi and foot persistence, broader functional gates and visual qualification stay with integration. No checkpoint, reconstruction, suppression or synthetic evidence counts.
- **L4** retains dense traffic, adverse events, long sessions and multiple seeds. Additional seeded runs require a genuine selectable seed and matching RNG verification in both observers. This version refuses a non-11 session.

## Replay and assessment

Use `replay: true`, `level: "L2"` and the uninterrupted reference directory for an ordinary deterministic restart. To check a prefix, add `through` naming a recorded boundary such as `before-boarding`, `before-takeover`, `before-fourth-doors` or `tram-shift-stop-4`. A failed run can supply a prior fully traced prefix. Inputs, effective controls, actual RNG and R1176 checkpoint groups must agree before the runner continues. The runner recomputes commands and compares each before sending it. A changed retry or hold sequence is a divergence too. It does not deserialize solver or worker state. Validate against uninterrupted control runs before considering a checkpoint reusable. Preserve divergent logs, including the first failed command, affected tick, stage, clock, initial state and missing prerequisites.

Compare only the same level, ordinary scenario, build, initial projection, environment and instrumentation. Record an original runner sidecar with `version: "sop-pilot/1"`, `config.runner: "original"`, `conditions(config)`, `initialProjection(firstStatus)`, `completed`, `marks`, `firstDivergence` if applicable and `metrics` from equivalent boundaries. These helpers are exported from session.mjs. Setup runs from owner handoff through the initial checkpoint. Runtime runs from there through final checks, excluding process launch and teardown. Compare reports raw successful timings, completion counts, first failed stages and exact checkpoint repeatability per runner. Empty arrays or null mean unavailable. Keep aborted wall time separately. An original early exit cannot be compared to automatic destination arrival as a completed journey.

| Pilot | Implementation and offline evidence | Remaining comparison |
|---|---|---|
| Taxi | Synthetic journey and adverse checks. R1172A meterwait-1797611706984 reached the kerb at 5513, then moved away by 5521. Confirmed eye-input test defect, 118183 ms original failed wall time. Meterpointer-1797611037964 lost its incoming agent between 11367 and 11427. Normal cancellation, unresolved collision cause, 186495 ms. | Original R1167A metertrip-1797607188549 queue at edge 2249406271>4775780450>0 station 42 remains open. Repeat that specific queue and a separate clear journey. |
| T15 | Synthetic five-wave and menu transcript. R1175A castlerun-1797614479822 accrued 360 Kč through four closures. At 24378 tile 52,66 stayed outside installed physics for 449 samples. Confirmed progression failure, cause unresolved, 433882 ms original failed wall time. | Trace ticket 625 admission and installation. Require fifth closure, payment and actual reload. |
| Foot | Synthetic map selection, walking route and picked arrival. No matched historical receipt assessed. | Supply the original named goal and start, trace any blocked junction, confirm actual arrival. |

All three need a patched Status candidate, integration runs, reference projections and uninterrupted replay validation. Matched setup, runtime, diagnostic improvement and repeatability remain unavailable. Keep outcome and cause separate. Use confirmed game defect, test defect, normal gameplay supported by TypeScript or unresolved pending evidence. Review automated classifications against the retained receipts. Preserve every failed attempt. No further migration before assessment.

## R1177A taxi evidence

The observer records world steps, real frames and the count of completed effective control samples separately. An accelerated input can advance several world steps. The effective count describes the run since owner handoff. Compare events.jsonl with the corresponding control ranges in effective.jsonl. New checkpoints include both clocks. Use a newly recorded uninterrupted baseline for exact replay. Historical receipts remain read-only.

A held single pad input can change taxi state before completion. Only preparing and ground holds retry the identical sample, including the button mask, every 100 ms within 600 attempts or 60 seconds. A release must wait for completion. Each zero-completion response goes to pad-holds.jsonl with the reason, input, phase, session and clocks. It must have an empty control trace.

A riding crash stops the paid journey immediately. Inspect riding-crash.json for the prior riding sample and the first observed crash, actor slot and generation, controlled and loose poses, R2 contacts, meter, wallet and clocks. The interval brackets the loss. Neither the last contact nor its impulse establishes the cause. The TypeScript free exit requires separate evidence from successful payment. A crash never earns completion.

- R1177A meterletna-1797616469484 reached Coming at tick 195 on a held confirm. The original runner treated zero completion as a test failure. The underlying preparation delay remains unresolved.
- R1177A letnaretry-1797616557297 held confirm at 195 and 5505. Its input receipt ends before boarding at 5469. Destination 0 was observed at 5566 world steps and 5531 real frames. At 6074 world steps and 5651 real frames the same taxi 73:2 was loose, with tram 133 part 2 contact and an unchanged 10000 Kč wallet. The free exit agrees with ce295e034. The null agent fare read was a test defect. The collision cause remains open. A fresh uninterrupted run is needed to exercise payment.


## Batch observations and replay

R1177A `pilottaxi-1797617594462` exposed an L1 test defect. At world step 353 the passenger taxi was still Coming. A request for 12 neutral controls emitted 10 completed frames. The last row ended at 363 with 121464 draws and state 1015623569. Status had 121481 draws and state 1693678659. Both are valid seed-11 states. Physics had solved step 364 and Refuse retained the same step and navigation scope. That pending attempt had no completed control row. This establishes a boundary mismatch in the previous assertion. It gives no evidence that the city RNG diverged from TypeScript or that the cab reached pickup.

Trace format `sop-pilot-batches/1` records each attempt in `batch-trace.jsonl`. Keep the prior logs and use a new uninterrupted L2 reference. A record contains the command index, effective sample offset, last completed frame and RNG, status RNG, owner stamps and pending frame. `trace-divergence.jsonl` records the first invalid batch or retained input, including prior and observed boundaries. A complete batch still requires identical final control and status RNG. On a partial batch a different valid state requires explicit pre-solve R2 or post-solve Refuse ownership and matching clocks. Other owners need independent evidence before generalizing the check.

Retry the same control and only the remaining count. A hold never adds an effective sample. L2 checks every native attempt and includes the original activation once in the TypeScript semantic tape. The next completed frame must cover the outstanding substeps and cannot rewind the retained RNG. No checkpoints inside pending frames. For other ambiguous holds, request an opt-in observer field that identifies the retained frame, service owner, epoch, world step and last fully completed RNG boundary, including zero-completion replies. A matched uninterrupted continuation, full fare, ordinary-world qualification and robustness still require separate runs.


## Missing cab while Riding

R1180A pilottaxi-1797619221391 stopped at world step 6050, frame 5627. Taxi 73:2 was loose and the current order no longer had a controlled agent. The original observation dereferenced a null id. That is a test defect. This receipt ends before the free-exit outcome can be checked. Contact with tram 133 part 2 does not establish cause.

The separate R1177A lostcab-1797618775968 receipt recorded its own ownership loss, a held Off observation at 6050 with zero completed controls and a confirmed unchanged wallet at 6051. The source calls leave(false) when the cab leaves Traffic during a ride. The two runs have different builds and RNG states. No later state from one may be used to complete the other.

The pilot saves ownership-loss.json before continuing. It keeps the prior controlled cab, matching slot and generation, contacts, loose poses and following samples in loss-observations.json. Inspect first-after-loss.json, after-loss.jsonl, the final failed-state.json and the traced commands together. A retained input finishes first. Subsequent observations use single neutral frames through the ordinary traced adapter, bounded by three completed frames, sixty attempts and a six-second polling deadline. A held notice alone is provisional. Missing evidence, a wallet change, a reappearing agent or an unexpected exit stays unresolved. Every such attempt ends as an incomplete paid journey. No change to checkpoint validation, trip thresholds or full-world requirements.

See [benchmark.md](./benchmark.md) for paired measurement and exclusion rules.

### R1180A patrol hold

From the repository root with the finished R1180A batch directory in `$batch`, run

```powershell
node scripts/stabilization-pilot/audit.mjs pilottram "$batch/pilottram-1797619353402" "$batch/pairedtram-1797619642664"
```

This L1 audit checks the failed pilot's actual police patrol geometry hold against
the solved R2 step, motion owner and contact witness. It compares all 242 completed
controls and RNG rows with the independent original and checks that original's
pending RNG, retry, payout and reload. The original does not supply missing pilot
frames. Other police waits still fail closed. L2 replay must reproduce the hold
and its owner on the same input before completion. Neither this audit nor a
restored continuation qualifies the uninterrupted L3 journey or L4 robustness.

### Pedestrian setup and R1180A regression receipts

Use a fresh ordinary pedestrian start in third person or eye view with an idle map,
no goal and no pending frame. Keep the same wrapper for both measured runners.
The successful Anděl wrappers wait for the gameplay observer, switch to eye view
at tick zero and verify it before starting the trial. The pilot leaves that input
untouched. Without wrapper preparation it polls map availability for up to 15 s,
requests eye view once if needed and allows up to 15 s for walking mode. Setup
cannot advance the clock, world steps, real frames or session RNG. Record wrapper
inputs separately and match the initial view and setup boundary for L2 comparisons.

To exercise the optional read-only receipt test alongside the synthetic checks,
set `$env:SOP_R1180A` to the finished R1180A batch directory and run
`node --test scripts/stabilization-pilot/foot.test.mjs`. The taxi and tram
checks reuse the existing audits. The foot check keeps the failed runs separate
from both successful wrapper observations and does not reconstruct a journey.

### Population wait after T15 takeover

Run `node scripts/stabilization-pilot/audit.mjs crowdtram "$batch/samplepilottram-1797620919081"`
against the finished R1180A receipt. The pilot reached manual driving with the
first doors open. Two completed frames after 9763 precede pending R2 step 9766.
The validator requires matching navigation and people scopes, crowd and updated
contact sequences, and an initialized pending scatter with a support region.
It records this evidence for L2 batch comparison. A loose Original retirement or
an unspecified population wait remains unsupported. A same-run continuation
through payout and reload is still required.

### Emergency service continuation

Run `node scripts/stabilization-pilot/audit.mjs jiripilot "$batch/jiripilot-1797621421534"`
to check the preserved L1 handoff from tile parking to brigade dispatch. The
R2 scene can advance one step without a completed input or an RNG draw. Require
the service credit and its runtime credit to agree with the solved contact scope.
The earlier service must have finished, the later service must still be idle,
and neither may claim a competing credit. This follows the brigade, ambulance
and refuse order in ce295e034 main.ts. A hold string alone proves no ownership.
An absent runtime credit, including a wait before the service starts, fails closed.

L2 compares both responder stamps, the held reason, scope, command and RNG at
each attempted boundary. Reissue the same input until completion and never save
a checkpoint inside this pending frame. The failed receipt ends before release.
The test for subsequent medical ownership and completion uses synthetic data.

### Original car retirement and remaining observer coverage

Run `node scripts/stabilization-pilot/audit.mjs towtram "$batch/samplepilottram-1797622326361"`.
This L1 audit checks the two manual closures, unpaid accrual, prior presence,
retirement receipt, body release, completed frame and pending RNG separately.
The original hatch is a non-tile car. In ce295e034 main.ts lines 3185–3195,
distance over 600 m triggers removal first. Otherwise a stationary or slow,
unattended car at least 40 m away and offscreen qualifies after **more than**
60 seconds, measured in 0.5 s rounds. Here the recorded 60.5 s is consistent
with towing. The receipt is not a continuous visibility replay. The failed
journey ends before population resumes. Neither payout nor reload was reached.

#### Native continuation inventory and proposed opt-in observer

The phase order comes from `native_city_continuation.rs` and the retained
payload checks in `main.rs`. Existing proof applies only to the indicated
subsets. An unrecognized post-solve wait still fails validation.

| Native phase in order | Evidence today or missing owner |
| --- | --- |
| DriverImpact, PlayerAir | Need pending landing and air effects credits, including the active motion stamp for impact |
| Police | Staged patrol geometry is covered. Other police waits need the selected air, response, officer, car or early credit |
| Brigade, Medical, Refuse | Covered when retained credits, completed stamps or navigation scope prove ownership. A wait before an inner credit still needs explicit evidence |
| Cannon | Need cannon credit and retained water input |
| TramDoors, Tours, Contacts, Fires | Need the contact frame plus the active alighter, tour metadata or support, contact cursor or late fire birth owner. These share a scope, so a navigation hold alone cannot identify the phase |
| Population | Covered for verified Original removal followed by scatter, or verified pending scatter alone. Other population tails need the population token and life cursor |

Keep pre-solve R2 admission, asset precredit and arrest arrival separate from
the post-solve city phases. A wait label alone does not establish a retained
input. No diagnostic should infer an extra completed frame from a scene step.

For integration, expose a versioned `city_continuation` object on opted-in
Status and capture metadata, null when absent. Populate from live retained
payloads independently of `r2_consumer_wait`. Include `version`, `phase`,
`epoch`, `dt`, `r2_scope`, `navigation_scope`, `owner_kind`, `owner_epoch`,
`owner_dt`, `owner_stamp`, `source_sequence`, `contact_scope`,
`contact_updated`, `population_pending` and a stable retained input ID tied to
the effective controls. Distinguish absent fields from unavailable evidence.
Keep Source sequence independent of scene step across resets. Report conflicting
owners explicitly. Validate fields against the same native resume preconditions,
contact receipt and phase order. Record owner-specific cursor or token identity
for retry comparisons without consuming RNG or exposing memory addresses.

L2 must compare each attempted boundary, including unchanged RNG and zero rows,
through release against uninterrupted controls. A pending observation is never
a restorable checkpoint. No observer proposal grants coverage for other phases.

### Refuse and population sharing navigation

Set `$env:SOP_SCOPE_TRAM` to the finished R1187A directory
`scopepilottram-1797627079104`. Run the following from the repository root.

```powershell
node scripts/stabilization-pilot/audit.mjs scopetram $env:SOP_SCOPE_TRAM
node --test scripts/stabilization-pilot/trace.test.mjs
```

In e0c2d3baf, main.rs clears the refuse credit on service completion but
releases the navigation scope only when the city tail completes. The
navigation owner permits a repeat hold at the same epoch and solved step.
The pilot requires a preceding refuse hold and an unbroken pending input.
It checks both service and runtime release alongside the independent crowd,
contact and navigation evidence. A scope without history fails closed.

This L1 receipt ends during the fifth approach. L2 must preserve the separate
completed, refuse and population RNG boundaries and retry the unchanged input.
A checkpoint must wait for the pending frame to complete and the scope to clear.
The fifth closure, payment and reload remain required.

### Platnéřská L2 taxi prefix v3

The normal L2 taxi journey requires `sop-taxi-prefix/3` at initial and
before-boarding. Older records remain readable with `receipt` for diagnosis.
They cannot serve as new synchronized controls. The verifier takes exactly
one initial Status from the owner. It never waits for a matching hash.
Use `--test-replay-trace --test-startup-publications 1024`. Initial
`replay_startup` must be ready with idle workers and matching target,
published and tram publication counts. The native draw digest identifies
immediate draw sites. Shared RNG helpers can hide deeper callers.

Integration must supply an atomic opt-in `Status.replay_checkpoint` on the
existing scripted trace channel. The native startup barrier must settle
publication, navigation, streaming and physics before the first input, retain
that exact Status through the initial read, and fail on deadline. Preserve
ordinary real actors, traffic, clock and physical inputs. No field may be
filled in by a wrapper. The required object contains

- numeric `version` 1 and `start_synchronized` true only after successful native
  startup synchronization, retained for that run
- `epoch`, `world_steps`, `real_frames` and `session_draws` from the same observation
- `draw_order_sha256`, lowercase hex of an incremental ordered draw log from
  startup. Include actual stream, consumer identity, draw ordinal and sampled
  value in a stable encoding shared by both runs. Hashing only the final RNG
  state cannot establish consumer order
- `input_owner` identifying the actual owner and `pending_input` false at a
  settled checkpoint

The verifier adds exact navigation and tile generations, static collider and
shape counts, cooking reservations, pad state, pickup traffic and native proof
to the existing full checkpoint. It rejects missing evidence, pending work
and mismatched ownership. The initial lack of R2 readback is expected at
world step zero. Boarding requires the active R2 readback and controlled cab.

Offline verification from the repository root with the finished batch path

```powershell
$env:SOP_R1187A = (Resolve-Path '.codex-attachments/r1187a-playable-batch').Path
$env:SOP_PLAT_GATE = (Resolve-Path '.codex-attachments/r1189a-playable-batch/platgatecontrol-1797631466898').Path
node scripts/stabilization-pilot/pilot.mjs stopped-startup $env:SOP_PLAT_GATE
node --test scripts/stabilization-pilot/taxi-checkpoint.test.mjs
```

Integration alone schedules these serial commands after supplying the native
observer and a synchronized owner adapter. Use a fresh directory per attempt.

```powershell
node scripts/stabilization-pilot/pilot.mjs run control.json owner-adapter.mjs control-trial
node scripts/stabilization-pilot/pilot.mjs run replay.json owner-adapter.mjs repeat-trial control-trial
```

Use the same L2 taxi manifest, frozen candidate, beta, linked start, settings
and seed 11. Set replay false for the uninterrupted paid control. Set replay
true and through to `before-boarding` for an independent restart. Keep the
ordinary owner evidence including launch digest and teardown. Compare every
action, hold, effective frame and checkpoint through the stable wallet check.
Each step compares clock, RNG, traffic, actor, destination, fare and wallet.
Require `continuationCheckedThrough` equal to `end` and an identical paid
receipt. Per-stage `metrics.retryCosts` counts zero-completion calls and
wall time from dispatch until retry or rejection, already included in totals.
Record setup, `to_before_boarding_ms`, `continuation_ms` and total outer wall
cost for every attempt, including failures. A rejected prefix has no successful
continuation timing. This is input replay only. Direct snapshot resume,
TypeScript equivalence and L3/L4 qualification remain separate.
