# Native save-transfer integration scenario

`scripts/rust-save-transfer-smoke.mjs` is an owned, isolated correctness scenario
for the native transfer adapters, confirmation UI and ordinary saved-games Load.
It is **not** a performance, audio-output, OS drag/drop or Windows Save As test.
The diagnostic export command supplies an explicit destination instead of
opening the OS picker. The ordinary UI must still be checked separately.

The integration owner runs it after the new scripted command is installed in a
frozen build, with exclusive device admission:

```powershell
node scripts/rust-save-transfer-smoke.mjs --binary="C:/qualified/sop-native.exe" --seed-profile="C:/prepared/noon-foot-profile" --facade-cache="C:/prepared/facades"
```

`--seed-profile` is required. `--seed-slot=hand:1` is the default; `--binary` and
`--facade-cache` are optional. Supply the existing **genuine noon, on-foot Újezd
save at the normal native spawn** (approximately local 2.7, -184), with zero heat
and actual fixed clear weather. The script verifies source validity, geography
and noon, copies its bytes into a fresh evidence-only profile and hashes the
original before/after. It does not patch its clock, gameplay fields or the
provided profile. Do not select a player's working profile as the source.

The separate import JSON derives only new opaque metadata from this seed:
top-level nested metadata and an unpaired UTF-16 key/string, plus an opaque jobs
sibling. Its original location, clock, car:null, money, health, jobs and other
gameplay fields remain intact. The actual `src/save.ts` upgrade/validator is
extracted through the existing helper, not recreated in the observer.

## Assertions

1. Cold source resume becomes genuinely ready. Make a manual save through the
   installed `save` command; open pause → Saved Games using its existing actions.
2. Refuse a valid source document for another area. Original source file,
   profile entries, current game/progress, source clock and scene epoch remain
   unchanged. Close only the transfer overlay; Saved Games retains its pause.
3. Preview the real source import in English. A second drop request cannot
   replace the retained request generation/candidate. If an actual busy worker
   is observed it is recorded; the test does not invent a busy observation when
   the worker already completed into Preview. Wait for Preview, step 120 actual
   fixed 1/60 requests with throttle held and prove the paused game, clock and
   save session stay frozen. Cancel without creating a slot.
4. Choose Czech using the ordinary paused language action and reopen Saved Games.
   Preview again, then explicitly confirm. Exactly one new source manual key
   appears; its parsed data equals the imported source document, including the
   opaque UTF-16 fields. Existing manual saves, auto and the explicitly selected
   canonical Czech preference remain byte-identical. Game/progress/save session
   and epoch remain unchanged. No autoload is permitted.
5. Select that exact slot through the ordinary list navigation, export to a new
   explicitly named evidence file and validate source v2 content. Export bytes
   equal the stored imported document. Export to that same destination again
   must report AlreadyExists and preserve both the file and entire profile.
6. Make another genuine manual save of the still-current game. It must not
   acquire the import-only metadata: this checks that adding a slot did not
   install it as the live lossless baseline.
7. Select the imported slot and use ordinary double-Enter Load. After the existing
   exact-auto/candidate transaction succeeds, scene epoch advances once, foot
   position/progress agree, source on-foot heading remains π/2 and auto equals
   the exact imported manual bytes. The manual slot and language remain intact.
8. Reopen Saved Games, start one more valid import and leave it at **Preview
   without confirming**. Record all manual-slot byte hashes and the existing
   export hash, then request ordinary shutdown directly while that preview is
   open. Require owned exit code 0, no timeout/forced cleanup, identical manual
   slots and export, and a source-valid normal final autosave. The regular final
   autosave is allowed to recapture the now-loaded scene; auto bytes need not
   equal the earlier Load transaction, and no new manual import may appear.
   This covers retiring an uncommitted modal preview before final-save admission.

The small integrated refusals are foreign area, retained-work duplicate and
existing export destination. Invalid/future JSON, malformed nested values,
invalid UTF-8, oversize and storage-limit failures are already covered by the
adapter's focused CPU checks; this scenario does not create another corpus.

## Host command/status contract

Enabled only under `--scripted`:

```json
{"op":"save_transfer","action":"import","path":"C:/explicit/input.json"}
{"op":"save_transfer","action":"confirm"}
{"op":"save_transfer","action":"cancel"}
{"op":"save_transfer","action":"export","path":"C:/explicit/new-output.json"}
```

Import/Export use the **same** ownership/admission/worker adapters as ordinary
drop/E. Export acts on the real currently selected readable manual slot. It
does not add an arbitrary slot override or bypass no-overwrite/profile-path
rules. Confirm/Cancel use the actual overlay input method.

`status.save_transfer` exposes the actual child Panel status (either directly or
under `state`), plus `busy`, `request_generation` and `last_imported_slot`.
Panel phases are Closed/Reading/Preview/Writing/Result, with the existing typed
error names, `imported` and `exported`. A refused duplicate may return a command
error or unchanged status, but it cannot advance the accepted request generation
or replace the accepted panel. Reading may finish into Preview concurrently.
Actual successful export and write-error receipts appear as Result; OS Cancel
is outside this diagnostic flow. Existing `saved_games`/`pause_menu` status and
commands retain their meanings.

## Ownership and evidence

Each run creates `docs/evidence/rust-save-transfer-smoke/<time>-<pid>/`, an
isolated `profile`, selected import/export files, bounded trace/last/result JSON,
native log and six PNG+metadata captures: cold TPV, English preview, Czech preview,
import receipt, export receipt and loaded-foot TPV. Captures demonstrate the
actual UI for review; pixel/word readability still needs that visual review.

The process uses the shared exclusive `bench` game lock, an OS-assigned free
loopback port, a confirmed owned-child listening log, frozen binary SHA-256 and
source validator/seed hashes. It launches only its owned `--scripted --mute`
child with 5 Hz test rendering and the shared fast **fixed 1/60** step helper.
Logs cap at 4 MiB, trace at 48 milestones, evidence JSON at 16 MiB and images at
8 MiB each. Readiness/commands and whole-run/child lifetimes are bounded.
Shutdown timers are cleared after actual completion; error cleanup targets only
the owned child and releases the device lease after observed exit. It never
deletes a provided profile, old evidence, export or save.

CPU-only preparation check (does not read a binary, acquire the GPU lock, create
run evidence or launch the game):

```powershell
node --check scripts/rust-save-transfer-smoke.mjs
node scripts/rust-save-transfer-smoke.mjs --self-test
```

Those checks pass at authoring. No live/device acceptance is claimed by this
script-only checkpoint. Main/winit integration and serial execution belong to
the integration owner; actual OS Save As and real file-drop acceptance remain
explicitly open until separately observed.

The first failed live receipt `1796101750152-17120` remains unchanged. It exposed
the observer's expected-command-rejection handling and then a genuine pending-
preview final-save gate during failure cleanup; that child required forced
cleanup and is **not** a clean-exit pass. The integration owner's `bed330a7`
quit repair is exercised by the final unconfirmed-preview scenario above; only
a later observed complete run can qualify it.
