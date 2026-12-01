# Native mission progress and source saves

This leaf projects only the native Taxi controller's owned progress and the
source Standing values. The actual runtime, passengers, HUD and Main wiring
remain separate. It does not award money or run a second mission controller.

## Cold source projection

`saves::mission::Seed::fresh()` is the source initial `done: {}, failed: 0,
earned: 0` plus no assigned faction values. `Seed::read(&SaveData)` is worker-only
and reads individual ASCII-owned paths, without decoding opaque job/faction
siblings into UTF-8/serde values. `Resume::mission_seed()` copies the optional
result cached by Root's restore worker; it performs no event-thread JSON work.
Ordinary Resume preparation never uses it as a save-admission gate.
`Session::source_data()` borrows the actual authoritative Arc so a host can
retain it for worker-only projection. No frame JSON or IO is needed.

Source `save.ts` validates `jobs.done` as an object but does not validate its
values. Source-readable strings, objects, nulls, booleans or negative counts
therefore cannot silently become native numeric counters. The current native
mission profile accepts a missing taxi count as zero and present finite,
nonnegative numeric taxi/failed/earned values. Other forms explicitly make
missions unavailable. They remain source-readable and can still be saved or
loaded normally, unchanged. No counter is coerced, rounded or dropped to make
a mission start. Finite fractional numeric counters retain their source value.

Standing reads only the actual `taxis`, `couriers` and `pubs` faction IDs, only
finite Numbers, applying source `Math.round` then clamp[-100,100]. Missing or
other-type known values are absent from its typed saved state and `of()` returns
zero. Unknown raw fields remain authoritative in the document. An actual taxi
completion raises taxis by four and lowers its rival couriers by two, each
independently rounded and clamped. Primary saturation does not prevent the
rival change. Failure/giving up do not invent faction penalties.

## Owned worker capture

`Snapshot::with_mission_progress(Capture)` attaches a fixed-size scalar receipt.
It is optional for every existing on-foot/Hatch/cycle/owned-four-wheel snapshot.
The normal capture path is unchanged without it. The save worker applies at most
five changed paths: `jobs.done.taxi`, `jobs.failed`, `jobs.earned`, `rep.taxis`,
`rep.couriers`. It uses the existing transactional SavePatch path, preserving
other job counts, opaque nested values, lone-UTF16 keys/strings, and unrelated
faction/sibling raw data. It never replaces the complete jobs/rep objects.
Known fields become owned only after real source effects; merely reading a save
does not normalize its raw fields on the next save.

Capture is cumulative for the live mission scene. An older in-flight save or a
failed file write cannot acknowledge away newer mission changes. Ordinary
worker errors retain the old slot/source Arc; the same scalar receipt can be
retried. Scene replacement reseeds from the exact selected raw document rather
than transplanting old mission changes. No active mission/passenger is saved,
matching source page-restart semantics.

## Runtime receipt connection

`native_mission_progress::State::new(seed, runtime.scope().clone())` binds the
exact cold projection to the real runtime's private Arc scope before mutation.
`observe(&receipt)` consumes the sealed value from `runtime.receipt()`: same last sequence
returns `Duplicate`, while a foreign scope, older sequence, gap or inconsistent
terminal counters refuses without changing the projection. Fresh scopes begin
at sequence one. `replace_progress_after_stop` rotates the runtime scope and
resets its sequence; replace the projection with a fresh seed too. An old scope
can never authorize imported progress merely because numeric scene IDs match.

Observe every existing receipt, including one returned after a runtime error
that happened after actual source effects. A true preflight refusal with no
receipt needs no acknowledgement. After successful observation, acknowledge the
runtime's exact scope/sequence before its next mutation. Do not ignore a gap or
reseed from guessed counter values to hide a lost terminal event.

Only real terminal `Failed` increments failed; `Done` increments taxi count and
earnings and applies the source Standing gain/rival change. Banner records are
not second outcomes, and Earn instrumentation is not a second payment. The
derived counters must equal the actual final Core progress before publication.
No wallet reference, award, timer, RNG, JSON or IO exists in this hot owner. It
scans at most the runtime's 32 bounded records and retains only scalar progress,
standing, a dirty mask, the scope Arc and last sequence.

`capture()` returns `None` until a genuine terminal change, then a cumulative
Copy receipt for `Snapshot::with_mission_progress`. Main must take it from the
actual scene's projection and retire the old projection/runtime together when
the exact selected document commits. An older asynchronous save acknowledgement
never clears this ownership. Reading/importing a new document is not a reason to
apply a retired scene's capture to it. `status()`, `progress()` and `standing()`
are read-only scalar getters; no Main or shared command changes belong here.

## Focused evidence

Four new CPU save checks pass, covering the real FileStorage path, malformed owned
counter admission without breaking ordinary saves, escaped duplicate keys,
unknown job/faction metadata and lone UTF16, owned-path patches, actual worker
IO refusal, last-good baseline and retry. The small three-case Standing fixture
is generated by executing the actual `src/factions.ts` class in Node 24.22.3;
its source SHA is recorded in `saves/mission/source-standing.json`. Cases cover
JS negative-half rounding, both clamps, unknown/non-number inputs and rival
updates when primary standing is already saturated. The local source probe is
`.codex-attachments/mission-progress-source.mjs`.

The affected `native_save_transfer` carrier passes all 49 checks with the
Windows hard-link permission required by its existing no-replace import tests;
its strict Clippy check passes. The initial restricted run's two unrelated
hard-link write refusals (47 passed) remain in the local log, followed by the
permitted 49/49 result. No test or no-replace guarantee was weakened.

```powershell
$env:CARGO_TARGET_DIR=Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS='2'
$a=@('test','-p','sop-native','--test','native_save_transfer','--locked','--offline','--','--test-threads=2')
& ./scripts/rust.ps1 @a
```

No device/GPU, new network, gameplay or performance run was made here. Live
mission admission requires the real sealed runtime receipt owner and matching
fresh scene, and Root owns that connection.

The subsequent receipt-owner carrier passes three focused checks and strict
Clippy against the real `NativeMissionRuntime` (checked prerequisite 2901068b).
They exercise actual sealed inactive-stop receipts, duplicate/gap/foreign-scope
refusal and real stop/import scope rotation with all actor/world/render/cargo
providers explicitly unavailable. No fake live readiness or public receipt
constructor is introduced. A separate counter-fold boundary reuses the existing
recorded source payout of 169 Kč, verifies no second wallet award, and applies
older/newer cumulative captures to an opaque document. It is not a new native
passenger/actor acceptance claim. Invalid folds never publish partial state.

```powershell
$a=@('test','-p','sop-native','--test','native_mission_progress','native_mission_progress::tests','--locked','--offline','--','--test-threads=2')
& ./scripts/rust.ps1 @a
$a=@('clippy','-p','sop-native','--test','native_mission_progress','--locked','--offline','--','-D','warnings')
& ./scripts/rust.ps1 @a
```

Local logs: `.codex-attachments/mission-progress-state-{tests,clippy}.log`.
Main must wire the typed owner and actual source busy/stop/load precedence;
this leaf does not make live Taxi admission ready by itself.
