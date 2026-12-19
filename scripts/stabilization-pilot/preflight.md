# Paired pilot readiness

**No matched timing pairs yet.** Re-reading the 27 R1180A attempts in
`measurement-1797624938095/plan.json` retains 14 failures and 13 reported
completions. All 21 available monitor starts agree with their own runner’s
actor inventory. That says nothing about agreement between the two runs.

Freeze TypeScript `ce295e034`, deployed `beta-1fc762a18d6a`, seed 11 and the
same native build, actors, route, deadlines, captures and assertions for
both roles. Keep the original runners intact. This covers
the local `.codex-attachments/bench-monitor.mjs`, `bench-pref-monitor.mjs`
and `bench-junction-monitor.mjs` sources inspected for this handoff. Their
stage capture logic agrees. Archive the actual sources and hashes for each
new pair. Historical receipts may predate those sources.

## Integration priorities

Stage names denote full `bench-<name>.json` observations in each
attempt directory. The monitor writes these from `record(cmd,s)` immediately
after the wrapper’s `ownedCommand`. The offline adapters read and validate
them. Missing stages stay unverified.

### 1. Zipp passenger trip needs native payment evidence

The monitor emits `called`, `kerb`, `approach`, `seated`, `choice`,
`terminal`, `exit` and `walk` when observed. Neither role emits
`bench-wallet.json`. All five reported Platnéřská completions lack it.
On `49d987a06`, controls and RNG alone cannot prove each transaction.
The `platner2` pair also differed in initial scene and instrumentation hash.

- Record actual wallet mutations in `money.rs` at the balance changes in
  `Wallet::take_with` and `give_with`, including the taxi debit from
  `native_taxi.rs`. Under opt-in tracing, attach ordered changes and state
  to each completed external frame alongside `controls_draws_state` in
  `main.rs::scripted_steps`. Preserve all internal world steps in order.
  A final batch balance cannot reveal a refund and recharge.
- In the monitor’s step and pad-step branch, retain one row per completed
  frame from 1 through `walk`. Write the array once as `bench-wallet.json`.
  [paymentHistory](benchmark.mjs) needs
  `{frame,epoch,tick,rng,money,phase,destination,metres,id,changes}`.
  Use actual world tick, session RNG, cab slot/generation or null, and
  `changes: []` only for observed quiet frames. Zero-completion holds stay
  on the command tape. Keep the wallet file beside the receipt after adapt.
- Match the pickup edge/station, same cab, destination 0 and final approach.
  The last Riding step and automatic Off step must be adjacent, one world
  tick apart, with a neutral single 1/60 s exit step. Require one
  `{kind:"taxi",delta:-paid}` and unchanged balance for at least 120 more
  frames. In `src/taxi.ts`, Zipp charges `round((45 + 24 * metres/1000)/5)*5`
  Kč. Accident `leave(false)`, cancellation and manual exit cannot qualify.

### 2. Manual T15 needs monitor transitions

The monitor emits `driver`, `active`, `saved` and `reloaded` conditionally.
R1180A tram3 original has all four but lacks the following observations.
Extend the tram branch of `record` for both roles using returned states.

- Save `boardable` from the last settled T15 step before `interact` and
  `passenger` from the ridden, non-driving step before `tram/takeover`.
  Bind the same vehicle, numeric line index, driver and mission run through
  `mission/job` and five manual `tram/doors` commands.
- Capture `open-1` through `open-5` on completed steps with both passenger
  doors and shift open. Capture `stop-1` through `stop-5` on settled closures
  at those same stops. Preserve manual throttle between stops. If a batch
  hides an entire wave, the missing transition remains unverified.
  `src/jobs.ts` and `src/missions.ts::serve` award 60 + 6 × (on + off) Kč
  per credited closure with a 240 s limit. The benchmark requires five
  distinct names, the same passenger counts and exact payout.
- After the fifth payout verify a new committed `hand:2` save. Capture
  `confirming` after the first `saved_games/activate` selects that slot,
  before the second confirms. Require epoch +1, restored clock, wallet,
  counters and released vehicle. Keep the slot-only save acknowledgement
  and both activations on the command tape. No additional completed input
  after save is supported by this adapter.

L2 `trial/door-times.json` records pre-door times only. R1209A
`tramreloadcontrol-1797666841587` retained both but missed the reload
deadline while unfocused. Keep that failure separate from paired timing.

### 3. Foot arrival needs two observable final steps

The current monitor emits `selected`, `walking`, `arrival` and conditionally
`previous`. All six reported R1180A foot2–4 endpoints ended in six-frame
batches, lack `previous` and differ in initial scene across roles. The
current monitor alone cannot recover an interior frame.

At the wrapper’s `step(input,count)` boundary, expose consecutive single
1/60 s steps on final approach in both roles under the same frozen protocol.
Preserve every input, hold and deadline. Check `record` receives
the two settled replies with no intervening command. Keep live satnav goal,
revision, plans, station, length, reached and nearest-path flag on the prior
step. Keep `batch.post_tick_foot_probes`, RNG, controls and the cleared
`picked` arrival on the next step. `src/satnav.ts` requires distance < 7 m
and either distance < 2.5 m or reached with remaining length < 12 m.
A nearest-footpath notice or fresh helper route cannot supply this proof.
Foot timing also requires identical effective tapes and decisions.

## Offline checks

Run Node 24 from the repository root against finished files only. Audit
recomputes retained evidence with sibling `-inputs.json` preimages. It
cannot establish a historical lock or authenticate the deployed map.

```powershell
$tool = 'scripts/stabilization-pilot/preflight.mjs'
$env:SOP_R1180A = (Resolve-Path '.codex-attachments/r1180a-playable-batch').Path
node --test --test-concurrency=1 scripts/stabilization-pilot/preflight.test.mjs scripts/stabilization-pilot/benchmark.test.mjs
node $tool audit "$env:SOP_R1180A/measurement-1797624938095/plan.json" foot4
node $tool audit "$env:SOP_R1180A/measurement-1797624938095/plan.json" platner2
```

## Before scheduling a pair

Use a fresh UTF-8 plan per scenario. Resolve paths from its directory.
Replace the examples with actual frozen artifacts and separate role inputs.


```json
{
  "version": "sop-pilot-preflight/1",
  "reference": "../finished-known-start",
  "binary": "frozen/player.exe",
  "mapIndex": "frozen/index.json",
  "mapSha256": "<verified deployed beta index SHA-256>",
  "monitor": "frozen/bench-monitor.mjs",
  "pilot": {
    "wrapper": "frozen/pilot.mjs",
    "inputs": "pilot-inputs.json",
    "route": {"start":"7","name":"Bozděchova","point":[-4398.8,1187.7]}
  },
  "original": {
    "wrapper": "frozen/original.mjs",
    "inputs": "original-inputs.json",
    "route": {"start":"7","name":"Bozděchova","point":[-4398.8,1187.7]}
  }
}
```

The reference must be an independent completed setup on the intended
build. Use `trial/0-initial.json` for the pilot and `live.json` for the
original. Keep `owner.json`, `beta-launch.json`, `result.json` and either
`trial/result.json` or `comparison.json`. The reference cannot be reused
as an attempt.

- Each inputs file needs the CPU/GPU/driver `machine` array, `profile`,
  `instrumentation` with monitor SHA-256, `frameTrace: true`, diagnostics
  and capture schedule, positive `deadlines` for start, step and session,
  and exact `criteria` and `timing` strings. Preserve the R1180A input format
  and key order. The current monitors record profile filenames only in
  `measurement.initialFiles`. Match that array exactly. Separately verify
  and archive content hashes before launch, especially the character file.
- `initialActors` contains traffic poses, tram actors, crowd state, full
  walker and taxi. Both roles must agree with the reference. The monitor’s
  `bench-ready.json` and runner start must agree on those actors, clock,
  actual RNG, build and epoch at settled frame zero, focused with no held
  input or panel. The foot wrapper may switch to eye view before entry.
  Both runner starts must match the locked projection and scene.
- Give both roles the same `route.start`. Taxi needs `pickupEdge`,
  `pickupStation` and `destination: 0`. Tram needs numeric `line` and
  five ordered distinct `stops`. Use the real pin for foot.

```powershell
$lock = node $tool check preflight.json | ConvertFrom-Json
$lockSha256 = $lock.lockSha256
node $tool start preflight.json $lockSha256 $finishedInitialStatus
node $tool adapt preflight.json $lockSha256 original $finishedOriginal $observedInputs
node $tool adapt preflight.json $lockSha256 pilot $finishedPilot $observedPilotInputs
```

Archive the original lock output. Stop on any nonzero exit. `start` checks
a finished rehearsal’s projection and scene only. `adapt` checks the
completed attempt, including both readiness samples. Keep each successful
stdout as a new UTF-8 JSON sidecar without BOM for the [benchmark plan](benchmark.md).
Retain `measurement.json`, `actual-commands.jsonl`, `actual-controls.jsonl`
and pilot `trial/effective.jsonl`. Use the same monotone monitor clock from
before launch through ready and final assertion. Count all attempts, retries,
exclusions and teardown costs. A hash cannot attest which process ran.

Compare serial uninterrupted pairs only, aiming for three per scenario.
Keep L1 diagnostics, L2 known-start replay and direct resume separate.
Require L3 ordinary-start full beta journeys with authentic Rapier,
traffic, pedestrians, streaming, persistence and reload, plus L4 robustness.
No partial, synthetic or replay evidence grants timing or qualification credit.
