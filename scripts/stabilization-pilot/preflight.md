# Offline comparison preflight

Use Node 24 from the repository root. Read only frozen files and finished
receipts. Keep all output in a fresh evidence directory. These commands do
not start the player or write files. Success is diagnostic only.

## Check the retained report

```powershell
$tool = 'scripts/stabilization-pilot/preflight.mjs'
$env:SOP_R1180A = (Resolve-Path '.codex-attachments/r1180a-playable-batch').Path
node --test --test-concurrency=1 scripts/stabilization-pilot/preflight.test.mjs
node $tool audit "$env:SOP_R1180A/measurement-1797624938095/plan.json" foot4
```

The audit reads the archived sidecars and their sibling `-inputs.json`
preimages. It recomputes the original benchmark evidence and checks each
receipt independently. The archived map index digest is a declaration here.
The historical files cannot establish a pre-run lock.

The retained L1 report excludes foot1 because the initial projections and
scenes differ and both attempts failed. It excludes foot2, foot3 and foot4
because their full initial scenes differ. All six successful journeys pass
the foot assertions. Their pilot/original external frame counts are 2964/2964,
2964/3024 and 2965/3023. The original trace is `actual-controls.jsonl`.
A missing `partial.json` does not invalidate this complete tape. Never
silently substitute partial controls, frame estimates or an adjacent run.

## Before scheduling a pair

Create a UTF-8 plan with these fields. Replace the illustrative paths and
hash with actual frozen artifacts. Paths in the plan are relative to its
directory. Each role supplies its own independently collected inputs.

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

Use a genuine reference receipt on the intended build and route with
`trial/0-initial.json` for the pilot or `live.json` for the original.
The reference supplies the expected start only. It cannot count as a new
attempt. A caller must independently verify the deployment and planned
wrapper behaviour. A hash cannot prove which process actually ran.

Supply the R1180A input format. Each digest uses SHA-256 of UTF-8 JSON.stringify
with recorded key order, except strings use their literal UTF-8 bytes.
Binary, map, monitor, wrapper and tape hashes use exact file bytes.

- `machine` is the recorded CPU, GPU and driver array. `profile` is the
  initial file inventory, including content digests when nonempty. Use an
  empty array only for an observed empty profile.
- `instrumentation` includes the monitor file digest as `monitor`,
  `frameTrace: true`, diagnostics and the complete ordered capture schedule.
  Preserve the launch flags and frozen wrapper sources.
- `deadlines` includes positive millisecond values for start, step and
  session. Include all scenario deadlines. `criteria` and `timing` are the
  reviewed exact success and common clock definitions. The monitor starts
  before launch, records the first focused ready status, then completion
  after the final assertion. Outer elapsed includes teardown.
- `initialActors` contains traffic from `traffic.poses`, trams from
  `trams.runtime.actors`, crowd from `crowd.state`, walker from
  `game.walker` and taxi from `taxi`. Preserve the source Status alongside
  these values. Collect each attempt's real inputs independently.
- For taxi add the start, pickupEdge, pickupStation and destination 0 to
  the route. For tram provide start, line and five ordered distinct stops.
  Preserve actual journey assertions and all additional protocol details.

```powershell
node $tool check preflight.json
node $tool start preflight.json $lockSha256 $finishedInitialStatus
node $tool adapt preflight.json $lockSha256 original $finishedOriginal $observedInputs
node $tool adapt preflight.json $lockSha256 pilot $finishedPilot $observedPilotInputs
```

Archive the full check output and use its `lockSha256`. Any failure exits
nonzero. Run start on a finished setup rehearsal before scheduling measurements.
Both roles must use the exact same initial boundary after wrapper setup. The
older third pair matched at wrapper live status, but the pilot's extra status
read changed tram publication. Preserve that discrepancy. Never overwrite the
pilot's actual start with an earlier status or skip streaming fields.

Capture each successful adapt stdout as a **new** UTF-8 JSON sidecar without
BOM, then reference it as `evidence` in the [benchmark plan](benchmark.md).
Retain observed preimages and the lock. Count every attempt and retry.
On exclusion retain stderr, the original receipt and its wall cost in the
plan even if there is no success sidecar. A changed binary, route, timing
definition or startup identity requires a separate cohort.

## Evidence still required from integration

Collect `measurement.json`, `bench-ready.json`, full scenario `bench-*.json`
samples, command responses and effective controls from the same run. Sum
completed external frames independently from zero. Keep actual step counts,
hold attempts, ticks, epochs and the RNG after each frame. A native hand:2
save acknowledgement has no frame counters. The adapter checks the pre-reload
endpoint and unchanged frame count through the new epoch. It rejects additional
post-reload input until separately recorded epoch segments are supported.

The lock records the complete benchmark initial projection, R1176 scene hash,
source, normalized launch arguments and config. It cannot enforce timing inside
a live wrapper. Integration must bind each observed input inventory, binary,
map, wrapper, monitor and time origin to the actual launch. The adapter checks
recorded metadata and evidence consistency. It cannot authenticate hardware
or infer missing monitor events from a final status.

L1 remains controlled diagnostics. L2 needs matched actual RNG and controls,
source comparisons and a validated uninterrupted checkpoint baseline.
This adapter handles uninterrupted starts only. Submit replay receipts through
the existing separate benchmark replay path. Preserve L3 ordinary full-world
qualification and L4 adverse, multi-seed and long-session gates. No synthetic
or restored observation grants journey credit.
