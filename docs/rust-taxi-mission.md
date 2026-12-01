# Source Taxi mission scheduler checkpoint

`sop_core::taxi_mission` ports the Taxi portion of `missions.ts` and
`JOBS.taxi` plan arithmetic. It does not open native Taxi ownership. The original
automatic offer, dialog, passenger, HUD and progression consumers must be wired
before that admission gate changes. Source passenger booking (`taxi.ts`) remains
a different role with its own Traffic agent, meter and wallet charges.

## Host ABI and order

`TaxiMission<K,D>` uses the host's real body identity `K: Copy + Eq`, and the
actual dialog lease `D`. `Input<K>` contains actual player position, logical job
vehicle role, occupied body key, busy state and offer permission. The role changes
as source `inCar` changes, including real timed seat/leave callbacks; an entering
target or permanent Foreground key is not proof of occupied Taxi ownership.

- Construct once with the imported Taxi projection of source `jobs` progress.
  Unknown/other job progress remains owned by the source save document.
- Call `key(J|K, input, host)` from ordinary controls. J requests/accepts or warns
  then gives up. K on an offer immediately requests another real plan. Idle keys
  for other job definitions return explicit Unready; this is not a general mission
  or off-foot job implementation.
- Call `update(dt,input,host,&mut actual_wallet)` at the actual source scheduler
  position: after Crowd and Bags, before the car/person body passes. Use admitted
  simulation seconds; pause does not invent a separate clock or a dialog timer.
- Consume the bounded borrowed `events()` in order immediately after each call,
  before another key/update/stop overwrites them. `BannerDone` precedes `Done`;
  source faction +4 and rival effects belong to a real same-step Done consumer.
  They are not applied by this module. No asynchronous event bus is introduced.
- `snapshot()`, `plan()`, `progress()` and `fault()` are read-only. Plan carries
  actual from/to names/positions, base pay, bonus and both limits for HUD/markers.
- `stop(host)` performs source cleanup without increasing failure count.
  `interrupted(host,wasted)` is the source Wasted/Busted failure path without a
  second failure banner. Source resume calls stop then replaces saved progress
  on the same owner: `replace_progress_after_stop` preserves the existing role,
  auto-offer and next-offer timers. Do not silently reset those by reconstructing
  the controller on every menu load. Scene replacement retires host actor leases.

The required `Host<K>` supplies complete ordered `Arc<Places>` receipts and the
existing shared source RNG. It also supplies actual dialog start/finished/end,
real cargo-body burn lookup, real passenger step tick/end, and synchronous
Wallet.onEarn. There are no default successful callbacks or empty-world helpers.
`preflight_accept(plan,briefing)` must prove those consumers and their actor,
dialog, placement and money capacity before an offer can be accepted. Missing
consumers return `Error::Unready`; the offer remains intact and no dialog starts.

First-time acceptance retains a real dialog lease until cleanup. Completion is
queried from the actual dialog promise/UI owner. Its end method must implement
source talk.end: cancel only while pending and active. Completed conversations
must not be replayed or cancelled as a fresh dialog.

`passenger_tick(run_id,Pickup|Dropoff,plan,cargo,dt)` must execute original
pickUp/dropOff against the same real Crowd/Car owners. It returns Pending, actual
Done with the real cargo body key or cleared cargo, or a typed source failure.
The controller calls `passenger_end` in original step order for every begun
passenger step when stopping. It does not independently move, spawn, board,
retire or animate a passenger. These live callbacks are currently unavailable;
an original-source return replay used in tests is explicitly not their readiness
proof. Cargo burn lookup applies to that real body even after the player changes
cars. A wrong-body change counts as away even if the new body is another Taxi.

After real step completion, source cleanup runs first. The existing actual
`Wallet::give_with(...,"taxi",...)` mutates money and invokes Host.on_earn with
already-mutated wallet plus the still-old job Progress snapshot. Then job done
count and earned amount change, followed by ordered banner/Done records. No
payment is made for an offer, acceptance, pending passenger, timeout or give-up.
The host must persist the resulting real progress and consume its real faction
outcome; no fabricated reward or fake accepted passenger is supplied.

## Preserved source rules

The auto offer happens once after strictly more than2.5 seconds in logical Taxi
role; busy suppresses proposing but does not stop that role timer. It lasts20
seconds and clears when the role is left. A source allowed=false plan is not
rerolled. The actual Taxi job uses Picker ring selection and source-order stable
nearest-ring fallback, >80m/name exclusions and only the source ring RNG draws.
Pickup uses120..450m, destination400..1500m. Pay is tens-rounded
`60 + distance*1.3/1000*36`, bonus80; pickup limit is rounded
`60 + approach*1.3/6`, dropoff `45 + distance*1.3/6`.

There is a20-second away grace with a strict greater-than test, while each timed
step expires at less-than-or-equal-zero before its passenger tick. Only one step
advances per update. Spare-time ratios feed the source rounded bonus. The next
real offer is requested after4 seconds following completion. Two J presses within
4 seconds give up; source giveUp does not increment the failed counter. Source
stop intentionally does not erase the existing scheduled next offer.

## Bounds and errors

Places are immutable complete cold receipts:4096 entries maximum, each receipt
at most1008KiB counting the Vec and every retained String capacity plus owner
overhead. Coordinates must be finite within the explicitly supported native
10-million-metre range. Rust scalar string equality is equivalent to JS UTF16
equality for these valid Unicode place names; a source adapter must refuse
unrepresentable surrogate names rather than rewrite them. Missing places are
Unready, whereas a certified complete empty receipt produces actual no-work.

There are at most two snapshot pins per plan and old+replacement plan overlap
at most four; with the checked controller representation at most32KiB, total
controller/cold-plan pinning stays within4MiB. Shared snapshots are conservatively
counted twice. Preparing receipt memory remains the provider's bounded cold job;
this controller never asks it to allocate during an ordinary steady-state update.
The selector scans only while the original source proposes a plan, with a100k
work ceiling, stable tie behavior and no temporary sort/filter Vec. Steady update
does bounded scalar work and required current-step callbacks. Ordered events use
16 inline slots, with no growing history. Host actor/dialog allocations remain
charged to their existing owners; this is not an allowance for extra population.

Invalid inputs and missing acceptance preflight are refused before corresponding
effects. An unexpected host/RNG/actor error after execution has begun latches a
diagnostic fault. That controller cannot retry or recreate actors to recover;
the scene owner must explicitly replace it and retire the real runtime consumers.
The serial is checked before acceptance and no run or actor identity is persisted
in source saves. Cancellation/stop cannot mint a foreign cargo or dialog lease.

## Focused evidence

`scripts/export-rust-taxi-mission-reference.mjs` executes the original Missions,
JOBS.taxi, Wallet and actual Taxi constructor. Its explicitly test-only Crowd and
dialog harness records original passenger returns, which Rust replays solely to
qualify scheduling. The16-action source trace covers exact auto/away boundaries,
K replacement and RNG order, first real dialog, passenger returns,169 Kč reward,
cleanup order, repeat offer and give-up without false failure. Source hashes are
retained in `rust/tests/fixtures/taxi-mission.json`.

Five focused CPU checks additionally cover actual cargo identity/burn precedence,
timeout, missing preflight without mutation, fatal unexpected provider error,
busy/once/exit behavior, source-order fallback ties, receipt limits and Arc release.
They do not certify live passengers, booking, Taxi gameplay or a completed Stage7.
No Main, native admission, renderer, world, Cargo, GPU or audio DSP is changed.

CPU results: all37 existing/new core library tests pass, including the five
focused mission checks; strict core all-target Clippy and shared Wasm compilation
pass. Node exporter syntax passes and its original-source16-action trace is
retained unchanged. No native game, device audio or GPU process was launched.
