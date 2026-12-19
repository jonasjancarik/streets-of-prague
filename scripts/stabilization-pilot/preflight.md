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

## Passive integration for both roles

Use the adapters through `f04aa6ad2` with the pinned TypeScript and beta
above. Native `9bfcc58e2` exposes the R1204 live `satnav.nearest_path`
field added in `aa33b8fde` and the controls trace, but lacks a wallet
journal. Verify the frozen binary independently. These imports
are relative to a monitor directly under `.codex-attachments/`.

```js
import { tramObservations } from '../scripts/stabilization-pilot/tram-observations.mjs';
import { walletObservations } from '../scripts/stabilization-pilot/wallet-observations.mjs';
import { footDecisionWindow } from '../scripts/stabilization-pilot/foot-observations.mjs';
```

1. Construct one monitor per attempt before launch. Keep its monotone
   `performance.now()` origin. Call `record(cmd,s)` once per immutable
   `ownedCommand` reply. The first ready status sets `readyMs`. Insert
   passive collection after that guard, before the progress/game filter.
   Keep the existing `capture(name,s)` for full `bench-<name>.json` files.
2. Keep `commands` in `actual-commands.jsonl` order, including all
   `step` and `pad_step` attempts with zero completions. Preserve
   `{cmd,at,epoch,tick,frames,completed}` where `at` is elapsed ms,
   `tick` is world steps and `frames` is external real frames. The monitors
   omit `status` and `capture` from this tape. Keep their callback order
   separately if needed to establish uninterrupted observation.
3. Enable opt-in `--test-replay-trace`. Append each completed
   `batch.controls_draws_state` tuple `[controls,draws,state]` once to
   `actual-controls.jsonl` (`tape`). Record session `{seed,draws,state}`,
   `trams.time.{real_frames,world_steps,pending}`, scene epoch, physics
   steps and actual hold/owner evidence required by [inspectBatch](trace.mjs).
   A partially completed reply may include RNG from the next pending
   frame. Never replace a completed tuple with status RNG.
4. Call `done()` at the final successful assertion and `end()` on teardown.
   Setup is `readyMs`, journey is `doneMs - readyMs` and wall cost is
   outer `result.elapsed`, all in ms. Retain every failed or excluded
   attempt, raw replies, partial tapes, first divergence, outcome and
   cause separately. Keep missing times unknown. Include retries in total
   cost. Record the first differing state, input, time and evidence path
   against `ce295e034` or matched replay, and which gates actually ran. Never backfill stages, run successful `adapt` on a failure or
   infer speed from simulation ticks.

### 1. Zipp passenger trip requires native mutation evidence

The monitor conditionally saves eight snapshots. Read them as `stages`
keyed by `called`, `kerb`, `approach`, `seated`, `choice`, `terminal`,
`exit` and `walk`. All five reported Platnéřská completions lack
`bench-wallet.json`. The `platner2` pair also differed in starting scene
and instrumentation hash.

The native contract requires `--test-wallet-trace` alongside
`--test-replay-trace --trams --stream --scripted --mute --test-port <port>`.
Check these flags and the frozen build digest for both roles. Existing
R1180A receipts lack these observations. The closed R1220A L2 control on native
`86293bdb4` recorded 7,794 wallet attempts, 31 archived holds, five
additional inline ground waits and 7,758 completed frames. The single
50 Kč debit occurred at t8633, followed by 120 stable frames.

- Use the settled frame-zero runner status as `initial`. Bind
  `initial.wallet_sequence` to the observed counter, never a presumed
  zero. `money.rs::observe_writes` reads without resetting or draining it.
- Read `wallet-attempts.jsonl` in order. Each `{index,cmd,s}` corresponds
  to one step or pad attempt through `walk`, indexed from zero on the
  command tape. When `s` is null, use the same attempt’s full
  `hold-<index>.json.gz`. Keep that file and the raw tapes.
- `batch.wallet_frames` contains one
  `{frame,epoch,tick,rng,money,phase,destination,metres,id,sequence,changes}`
  per completed external frame. `batch.wallet_tail` drains the remaining
  `{sequence,changes}` through reply status, even on zero completions.
  Its counter must equal `s.wallet_sequence`. Preserve ordered
  `{kind,delta}` writes across all internal ticks and retries. Only
  observed quiet drains have `changes: []`. Nulls indicate unavailable
  evidence, including refused or overflowing 64-write journals.

```js
// Offline before adapt. dir is this attempt's directory.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';
const loadHold = i => JSON.parse(gunzipSync(readFileSync(join(dir, 'hold-'+i+'.json.gz'))));
const {history} = walletObservations({initial,commands,tape,stages,route}, attempts, loadHold);
writeFileSync(join(dir,'bench-wallet.json'), JSON.stringify(history), {flag:'wx'});
```

[Payment verification](benchmark.mjs) requires the same cab and pickup,
destination 0, adjacent terminal Riding and automatic Off steps one world
tick apart, neutral single 1/60 s exit, one taxi debit and at least 120
stable frames. Zipp charges `round((45 + 24 * metres/1000)/5)*5` Kč in
`src/taxi.ts`. Manual exit, cancellation and accident `leave(false)` cannot qualify.

#### Scripted Start preparation for a fresh wallet pair

R1220A `platwalletreplay-1797702462173` failed at frame zero. Its pointer
was already at [328, 533] in Start. The control recorded null. Neither
receipt used the following protocol. Never pair either with a prepared run.

In **both** new manifests set `pointerPreparation: 'start-leave-v1'`.
Keep the existing monitor and clock. In its `record(cmd,s)` immediately
after computing `at`, before its readiness early return, append to a
per-attempt `inputs = []` exposed by that same monitor instance.

```js
if (readyMs == null && !['status','capture'].includes(cmd.op))
  inputs.push({at,cmd:structuredClone(cmd)});
```

In the scratch owner, immediately after the existing choosing/go wait,
before the first Start capture or activation, use the existing watched
command path once. Retain the full replies and original timeline.

```js
const before = s;
const after = await call('pointer',{kind:'leave'});
// Keep the normal Start capture, activation, Setup capture and activation.
// Retain this file once at teardown, including on failure where available.
json('pointer-preparation',{ownerStarted:started,before,after,inputs:watch.inputs});
```

The two activations are `{op:'start_screen',action:'activate'}`. Never
inject preparation into the gameplay tape, retry based on coordinates,
move the OS cursor or edit observations. The Start owner must be `start`,
the leave consumed, and the gameplay status `scripted` with no pending
input. The verifier retains incoming positions separately and compares
the complete pointer state from the leave reply onward. Archive the same
wrapper and monitor hashes for both launches. Two receipts alone cannot
prove what unexecuted branches in a wrapper would have done.

#### Independent Platnéřská replay (L2 only)

Integration owns the launch and lock. The old `bench-pref-monitor.mjs`
lacks wallet tracing.

1. Pin `controlDir` to the closed control with the same preparation protocol.
   Use the wallet control's frozen binary, launch arguments and watched
   owner, with a separate run directory, profile and port. Retain the same
   `wallet-monitor.mjs` call to `watch.record(cmd,s)` for every actual reply,
   including retries, neutral pad steps and pending frames. Preserve
   screenshots, deadlines and all assertions.
2. Keep the aligned first status. The control's `bench-ready.json` was
   unsynchronized at 29 tram publications. `live.json` and
   `trial/0-initial.json` agree at 1,024 with startup synchronized.
   Both samples were at world step zero with the same session RNG.
   Pass `{...config,replay:true,through:'before-boarding'}` to
   `ownedPilot`, keep its watched owner and new trial directory, and pass
   `join(controlDir,'trial')` as argument four. Keep all marks through
   `end`. This replays from startup, without snapshot restore.
3. The monitor saves raw attempts and stages only. Once the replay closes
   successfully, materialize its journal once with the exclusive write
   above (local `verify-wallet-v2.mjs <replayDir>` uses the pinned pickup
   and `live.json`). Pass null hold references through unchanged with
   `loadHold`. Do not overwrite any journal or backfill failed attempts.
4. With verifier `2f1f7e2a3` or later, inspect
   `readAttempt({dir:replayDir,controlDir,pair:'platwallet',retry:0}).replayProof`
   from `benchmark.mjs` using the actual retry index. Require
   `prefixVerified`, `continuationVerified` and the instrumented `wallet`
   report. An independently verified gameplay prefix alone cannot establish
   wallet equivalence. Preserve failures and costs separately. This does
   not establish an original/pilot timing pair or full-world qualification.

### 2. Manual T15 requires returned transitions

```js
// Once per attempt. Pass the configured launch target only for synchronized runs.
const tram = tramObservations({reloadTarget}); // undefined for ordinary runs
// At the top of record(cmd,s) after the common start, before any early return.
// Include the slot-only save acknowledgement and every existing reload status poll.
const sample = tram.record(cmd,s);
if (sample) capture(sample.name,sample.state);
// At teardown archive tram.report(). Exclude any issue or missing observation.
```

Keep existing `driver`, `active` and committed `saved` captures. In synchronized
mode take `reloadTarget` from `--test-reload-publications`. Disable only the
monitor's old first-epoch-change `capture('reloaded',s)` branch in that mode.
The collector emits `reloaded` once on the first fully verified ready status.
Keep `closed-5` for the first paid closure. In synchronized mode the
slot-only save acknowledgement emits `stop-5` from the last settled
step, after verifying any remaining neutral door-batch steps. R1194A
paid at t25505 and finished those 17 remaining steps at t25522.
The existing wrapper owns waits and timeouts. Neither add commands nor
replace ordinary reload capture when the flag is absent. R1194A recorded
`bench-reloaded.json` at publication 1, but the wrapper's separate
`reload-boundary.json` passed the 1,024-publication check. Neither receipt
has the five passive opening samples. Keep these records as observed.

The
collector returns earlier settled steps for `boardable` at `interact` and
`passenger` at `tram/takeover`. Bind the same T15, line, driver and
`mission/job` run. Each manual `tram/doors` needs a completed `open-1` …
`open-5` step with passenger and shift doors open, then a settled
`stop-1` … `stop-5` closure at that stop. Keep the actual throttle and
passenger counts. Five distinct closures earn 60 + 6 × (on + off) Kč
each under the 240 s limit in `src/jobs.ts` and `src/missions.ts::serve`.

Require the exact payout, a new committed `hand:2` save, `confirming`
on or after the first `saved_games/activate` before the second activation,
then epoch +1 with restored clock, wallet, counters and released vehicle.
No completed input after save is supported. R1180A tram3 original lacks
the supplemental samples. R1209A `tramreloadcontrol-1797666841587`
retained boarding and passenger steps but lacks observed opens and missed
the reload deadline while unfocused. Its L2 door timestamps prove neither
open waves nor paired timings.

### 3. Foot arrival still lacks a demonstrated unchanged baseline

Keep `selected`, `walking`, `previous` and `arrival` from actual callbacks.
The monitor only retains a previous settled single step with a live goal.
Read those last two files as `previous` and `arrival` after the attempt.

```js
const windowReport = footDecisionWindow(commands,tape,previous,arrival);
```

`framesAdjacent` describes two checked frame samples. A recorded hold or
status between them prevents `adjacent` and `observable` even when the
frame numbers are consecutive. The current monitor omits status reads
from the tape, so inspect callback order before claiming no intervening
read. Never drop commands to force adjacency. A hold before both samples
does not by itself invalidate them. Require two consecutive settled
`step` commands, each requested and completed once at 1/60 s, with no
pending input, matching controls, RNG, ticks, epoch, physics and clock.
Keep live goal, station, length, reached, plans, revision and nearest-path
flag before arrival, then `batch.post_tick_foot_probes` and cleared
`picked` event. Always run `adapt` for the actual journey checks.
`src/satnav.ts` requires distance < 7 m and either distance < 2.5 m or
reached with remaining length < 12 m. A helper route cannot supply that
decision. Paired foot timing also needs identical effective tapes and decisions.

All six R1180A foot2–4 endpoints completed six frames in the final batch,
lack the interior snapshot and probe, and differ in initial scene across
roles. R1198A t163–164 demonstrates adjacency only, before live
`nearest_path` and without arrival. The unchanged helper
`walkingCruiseSteps` can request one step but allows up to six near the
goal. No verified procedure yet yields both required samples in both
roles on this route. Keep batching unchanged and exclude hidden decisions.

## Offline checks

Run Node 24 from the repository root against finished files only. Set
`$receipts` to the archive root if it lives outside this checkout. The
first command group exercises all three adapters and preflight. Audit
recomputes retained evidence with sibling `-inputs.json` preimages. It
cannot establish a historical lock or authenticate the deployed map.

```powershell
$pilot = 'scripts/stabilization-pilot'
$tool = "$pilot/preflight.mjs"
$receipts = (Resolve-Path '.codex-attachments').Path
$env:SOP_R1180A = (Resolve-Path "$receipts/r1180a-playable-batch").Path
$env:SOP_R1198A = (Resolve-Path "$receipts/r1198a-playable-batch").Path
$env:SOP_R1209A = (Resolve-Path "$receipts/r1209a-playable-batch").Path
node --test --test-concurrency=1 "$pilot/wallet-observations.test.mjs" "$pilot/tram-observations.test.mjs" "$pilot/foot-observations.test.mjs" "$pilot/preflight.test.mjs"
if ($LASTEXITCODE) { throw 'Passive adapter smoke failed' }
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
