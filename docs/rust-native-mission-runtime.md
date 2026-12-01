# Native Taxi mission runtime

`native_mission_runtime.rs` owns the existing source Taxi scheduler, actual
`NativeMissionPassenger`, dialog lease and HUD rows. This leaf is ready for an
application adapter; it does not enable Taxi ownership or certify a live fare.
It adds no movement, boarding, payment calculation, random source or timer.

## Root integration

Construct `NativeMissionRuntime::new(scene_epoch, imported_progress, language)`.
Keep its sealed `Scope` with the save/progress projection. Every admitted
`update`, `key`, `stop`, `interrupted` and consumed dialog input produces one
receipt, including an execution that returns an error. Read `receipt()`, apply
its ordered `core_events()` and actual `progress()` to the bound projection,
then `acknowledge(receipt.scope(), receipt.sequence())` before another call.
Copy the scope/sequence before mutably acknowledging. Pure preflight refusals
have no receipt. Do not retry a fused source execution. A receipt can contain
the real prefix of an unsuccessful call and must still be consumed.

`Context` borrows the actual Ground, WalkGraph, Crowd, player coordinates,
occupied `ActualCar {key, car}`, logical vehicle role, source busy/allowed
inputs, wardrobe, shared RNG, complete ordered `Places`, all-Look render owner,
protected ejection obligations and a required cargo resolver. Resolve cargo
against the same live body after the player changes cars; an unknown key is
`Unready`, never an assumed unburnt car. Root's actual transient `Car.burnt`
producer is the value authority. There is no ground/asset/appearance fallback.

Run the existing Crowd and Bags updates first, then runtime update, then the
existing person contacts. Passenger Flee intentions affect the following Crowd
step. Acceptance prepares the real text/dialog publication and checks actual
render/places/owned resources before reserving passenger capacity as the last
preflight mutation. Missing support after acceptance returns a source Pending
step with the same retained constructor; timers keep their source order.

Phone briefing does **not** pause the world (`src/main.ts` phone input path).
Route E/Enter/Space/Pointer through `handle_dialog` while active and suppress
their gameplay action, but keep W/S/A/D/Shift movement and ordinary updates.
Two explicit acknowledgements finish the two-line first briefing. J/K while
the dialog is active are consumed without replaying the previous Core batch.
The runtime never changes `Game.paused`.

Stop and consume/acknowledge its receipt **before** importing saved progress.
`replace_progress_after_stop(old_epoch, next_epoch, progress)` preserves the
same scheduler's source asked-in/repeat clocks, rotates Scope and resets the
receipt sequence to zero. Bind a projection seeded from that exact imported
progress before receipt one. A faulted whole-scene replacement can instead
use `abandon_epoch` after consuming its outstanding receipt, then discard the
old Crowd and runtime. Stale epochs and foreign acknowledgements refuse before
mutation. Normal give-up calls source Flee/time-zero cleanup on the real waiter;
it releases only the reserved future identity and does not add a failure.

An ordinary body/presentation reset is **not** a saved-progress import. Before
resetting the Game or retiring its real actor owners, run source `Stop` and
observe/ack its receipt. At the synchronous scene-epoch commit call
`native_mission_host::rebind_after_stop(&mut runtime, &mut projection,
old_epoch, next_epoch)`. It preflights stopped scheduler/passenger/dialog state,
no outstanding output, exact old scope/sequence and actual current counters
before changing either owner. It then binds the same projection to a new Scope
at sequence zero. It preserves current earned/done/failed, Standing, cumulative
dirty save paths and the same scheduler's asked-in/repeat clocks; it never reads
a saved Seed or calls Wallet. Even an idle non-Taxi city-life runtime must follow
this boundary when the host increments its epoch. Actual load/import continues
to use `replace_progress_after_stop` plus its exact imported Seed instead.

If stop/receipt/projection preflight refuses, retain the old scene and epoch.
Do not reset first or silently recreate the runtime from the last saved baseline.
Existing completion HUD notes keep the last genuine stopped frame until the
next actual update; the stopped job has no target or cargo to resurrect.

## Status and bounds

`status()` allocates only when explicitly requested. It returns:

- `profile`, `epoch`, `sequence`, `awaiting_receipt`, `state` (`idle/offer/on`),
  actual `run`, `step/steps`, `left/offer_left/away/pay/cargo/sure/note_left`;
- `progress {done,failed,earned}`, actual `plan` with `from/to {name,x,y}` and
  pay/bonus/limits, live `target` and streaming `demand`;
- `dialog {active,run,line,portrait_ready}` and `current_line {who,name,text}`;
- actual passenger status and `fault/last_error {kind,reason}` or null.

The passenger `last_release` is a bounded immediate source callback witness:
`{run,person,exists,state,time,point}`. It records the actual same actor after
cleanup (including Down when applicable) and survives reservation release until
the next accepted run. It is not a replay command or a new person. Source Flee
can become Rejoin on the next ordinary Crowd step; the witness distinguishes
that progression from a fake retirement. `spawned/retired` describe the last
accepted run and remain readable after cleanup.

One runtime reserves 32 output slots once; Core admits at most sixteen records
plus one synchronous Wallet onEarn observation per call. Capacity/sequence are
checked before Core mutation, and the next call is blocked until acknowledge.
Earn is instrumentation of the actual Wallet callback boundary, inserted after
Cargo and before completion/banner; no second reward is applied. Plans retain
the existing bounded immutable Places snapshot, and the existing passenger
provider retains its own graph/ID budget limits. HUD rows use the cached leaf.
No per-frame status serialization or unbounded event history is introduced.

## CPU checks

`native_mission_runtime` carrier uses explicit toy native ground and the actual
WalkGraph/Flee/Physical/Wallet/UI path. It checks ordinary Physical movement
during briefing, actual spawn/pickup/cargo/new-person dropoff, reward ordering,
source give-up same-person Flee/time-zero cleanup, missing-cargo fused refusal,
render preflight, epoch/scope rotation, output backpressure and no Core replay
for dialog-only input. These checks do not qualify real Prague assets, GPU
resources, a complete live fare, or the remaining NativeKnown world gaps.

## Reset scope repair, 1 December

An ordinary R reset on the previous `954814d0` executable reproduced a fatal
`stale mission scene epoch` on the next step, even with no active Taxi job.
Receipt `docs/evidence/rust-reset-citylife/1796123835467-31772` remains failed.
Reset had advanced the scene epoch while retaining the old mission receipt scope.

The native host now stops the previous run, preflights both runtime and progress
projection, and rebinds their scope together before publishing the new scene
epoch. Live progress, reputation, capture state and Source offer clocks survive;
this does not reconstruct the wallet or replay rewards. R, reset/place/travel
commands and startup placement share the ordered stop/rebind path.

Focused paid-fare/progress regression checks and strict native checks pass.
Frozen `3bef140a` also passes the actual idle city-life reset and next ordinary
frame at `rust-reset-citylife/1796124803275-1532`, with matching epochs and clean
exit. Its complete Taxi fare/reload receipt is recorded separately. A paid-fare
R reset has CPU coverage but has not yet been exercised in the live application.
