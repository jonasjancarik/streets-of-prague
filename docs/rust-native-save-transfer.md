# Native manual-save JSON import and export

This is an explicit native extension over the authoritative source SaveData
format. `src/save.ts` and the saved-games section of `src/settings.ts` currently
provide localStorage Save/Load/Delete, **not** JSON download, clipboard or file
import UI. No claim is made that these native controls reproduce an existing
browser transfer dialog.

Main connects the Saved Games panel to the serialized transfer worker. The
Windows Save As dialog and explicit-path checks have separate evidence below.
A real OS file drop still needs verification.

## Ordinary flow and unchanged behavior

In Saved Games, **E** exports the selected source-readable manual slot through
Windows Save As. Existing list indices, arrow/page navigation, Enter Load,
three-second load/delete confirmation and Esc Back stay unchanged. A steady
footer explains E and JSON file drop in English/Czech. No export folder is
created automatically.

Drop one JSON file on the **open, idle Saved Games panel** to request import.
The host retains that menu's existing pause ownership and clears/swallow inputs;
it must not accept drops while profile operations, loading or another transfer
are pending. The worker reads/validates the file and produces a bounded summary.
The separate confirmation overlay asks Enter to add a new manual save, or Esc
to cancel. Import does **not** load, change the live save baseline, touch auto,
change preferences or replace an existing slot. After the successful write,
refresh the ordinary catalog; subsequent Load uses the existing complete
candidate → exact auto write → matching acknowledgement → atomic scene commit.

While a read/preview is pending, Esc cancels the overlay. Late read receipts
cannot reopen it. The host still checks request/profile/scene generations;
otherwise an old receipt could alias a newly opened read. Enter consumes the
owned import candidate exactly once. Once the write is dispatched, Esc and
additional drops cannot cancel or duplicate that write. Root retires/joins
actual workers before profile or application shutdown. No queue of dropped
paths or hidden retry is provided.

## Source data and refusal boundaries

- The existing lossless decoder handles source v1→v2 migration and source schema
  validation. Export emits source **v2**, not a new native wrapper. JSON field
  normalization is the same existing source-compatible codec; original lexical
  whitespace/duplicate known properties are not a file-byte preservation claim.
- Unknown compatible object fields, metadata, progress and lone UTF-16 surrogate
  strings remain opaque. There is no `Game` serialization, per-field substitute
  schema or invented missing-system defaults.
- Input must be a regular UTF-8 file of at most the existing **16 MiB** storage
  limit. The bounded decoder retains its existing depth/member limits. Invalid
  encoding/JSON/schema, future versions and resource limits refuse explicitly.
  No BOM stripping, version guessing, string replacement or silent future
  migration is added.
- Import rejects another map area and native static vehicle/weather/heat
  incompatibility before any slot write. Its actual projected target must be
  covered by the map: an imported location is not silently moved to the normal
  resume fallback. Normal slot resume retains its existing fallback semantics.
- Static import acceptance does not assert destination collision, renderer or
  asset readiness. Ordinary Load still owns those complete transactional gates.
- Export can preserve a source-valid manual slot whose state is not currently
  playable natively; it does not attempt restoration. Invalid/future unreadable
  slots cannot masquerade as an exported current-format document.

Import names the new slot with existing source `new_slot(at_millis)` using the
host's Date.now-style time at the accepted confirmation. A timestamp collision
refuses visibly rather than replacing or quietly choosing another slot.
Import and export write and sync a private sibling file before publishing the
chosen name. Windows uses a same-directory move without replacement or copy.
Other native targets publish a new hard link and remove the temporary link.
The filesystem resolves concurrent attempts. A collision reports AlreadyExists
and leaves the winner unchanged. A failed write or sync leaves the chosen name
unpublished. A crash or cleanup failure can leave an orphan temporary file.
Storage-full and quota errors have a separate English and Czech message.

Export requires an explicit absolute path with an existing parent. The worker
resolves the destination directory and rejects the canonical profile subtree,
including aliases into it. Windows alternate data streams are refused. Export
creates no directories and offers no overwrite option.

When a normal game write or New Game would retire an unreadable save, the
profile first preserves its original bytes outside the slot catalogue. Hard
links preserve even oversized files. On Windows, if the filesystem reports
that links are unsupported, the worker can instead copy and sync a regular
file within both the configured limit and 16 MiB. Permission failures and
oversized records without link support stop the operation and retain the
original.

## Integration ABI

`saves::transfer` runs only on the existing serialized save worker:

```rust,ignore
Import::read(path: &Path, index: &MapIndex, paint: &str, lang: Lang)
    -> Result<Import, Error>; // private immutable document + public Summary
Import::commit(self, profile: &Path, at_millis: u64) -> Result<String, Error>;
Export::read(profile: &Path, slot: &str) -> Result<Export, Error>;
Export::write_to(self, selected: &Path, profile: &Path) -> Result<(), Error>;
```

The error enum distinguishes Read, Limit, Invalid, OtherArea, Unsupported,
NoSave, BadSlot, Write, AlreadyExists and ProfileDestination without matching
messages. Source input and last-good slots remain unchanged on refusal.
`Resume::from_data(Arc<SaveData>, &MapIndex)` is the pure factor shared by slot
reads and import. It performs no canonical file staging or storage write.

`native_saved_games::Panel::export_selected(snapshot) -> Option<String>` is the
additive E hook. It requires the existing open/enabled/idle snapshot and a
readable selected entry, and clears any armed Load/Delete confirmation. Existing
Action/Operation enums are unchanged. Root owns keyboard and scripted-command
dispatch, permission/profile policy and busy operation state.

`native_save_transfer::Panel` provides `begin_read(enabled)`, `install(result)`,
`input(Key::{Confirm,Cancel})`, `finish(result)`, `report_export(result)`,
`set_language`, `is_open`, `dismiss`, `status` and retained `rows`. Enter yields
`Action::Commit(Import)` by ownership; Close never implies unpause. Keep Saved
Games open after Close, so its parent pause remains authoritative. The overlay
has 14 cached rows, each at most 48 Unicode scalar cells, with no frame I/O,
JSON, gameplay/audio/save changes or ticking relative dates. Root keeps the
language fixed during a pending modal operation, or restarts its read with the
new cached language; the worker-created summary is not reformatted per frame.

For export, prepare the document on the worker, then call the dialog on the
real owning event thread. Do not write anything on Cancel:

```rust,ignore
unsafe { native_save_dialog::save_as(real_live_hwnd, cached_lang) }
    -> Result<Selection::{Cancelled, File(PathBuf)}, Error>;
```

The host supplies the actual non-null raw HWND and owns focus/pause/audio-clock
transitions. The wrapper bounds its path buffer to 32,768 UTF-16 units, retains
all synchronous call buffers, and preserves actual Unicode/Windows filenames.
`GetSaveFileNameW` uses no hooks/templates, does not change current directory or
add the chosen filename to Recent Documents. Dialog errors are typed separately
from worker read/write errors. Non-Windows dialog availability is explicitly
unsupported. The only required feature of the existing windows-sys 0.61.2
dependency is `Win32_UI_Controls_Dialogs` in addition to existing Foundation;
the integration owner owns that Cargo feature change.

One pending candidate holds at most a 16 MiB admitted JSON payload plus bounded
parser/summary metadata; input, normalized document and encoded output can
overlap during worker work. These are payload/resource admission bounds, not a
hard whole-process heap cap. No PCM, GPU, source asset or runtime package change
is involved.

## Focused checks

CPU checks cover concurrent no-replace canonical publication, v1 migration,
opaque UTF-16/job retention, no import side effects before confirmation,
unchanged auto/preferences, collision/invalid/future/other-area/weather/location/
UTF-8/oversize/quota refusal, explicit export content/destination preservation,
cached Czech/English confirmation/error bounds and single-use ownership. Dialog
tests interpret actual API outcomes and reject null/relative/unterminated
selections without opening any real window.

```powershell
./scripts/rust.ps1 test -p sop-app --test native_storage --locked --offline
./scripts/rust.ps1 test -p sop-native --test native_save_transfer --locked --offline --features windows-sys/Win32_UI_Controls_Dialogs
./scripts/rust.ps1 clippy -p sop-native --test native_save_transfer --locked --offline --features windows-sys/Win32_UI_Controls_Dialogs -- -D warnings
```

## 13 December 2026 verification

[Full Praha R392 transfer](evidence/rust-save-transfer/1797133360806-8720/result.json)
used an isolated copy of the R382 quay autosave. The import document added
opaque fields including unpaired UTF-16 code units. Wrong-map refusal,
English preview and cancellation, Czech confirmation, one new manual slot,
exact accented-path export and duplicate refusal passed. A fresh process
restored that slot and resaved the unknown root and job fields. Both
processes exited normally. This used explicit paths.

Three storage tests exercised staging failures, a competing publisher and
the bounded Windows recovery copy directly. Nine host and transfer checks
passed. Two of six file tests hit sandbox access denial during recovery.
All six passed with the identical executable outside the sandbox. The failure
logs remain in .codex-attachments/r392files.log. The copy path needs a real
filesystem without link support, and injected failures leave actual volume
exhaustion unqualified.

## Connected native checks, 1 December

Root connects the owned worker through ordinary Saved Games, modal input and
profile/scene generations. A dropped file starts the same import entry as the
opt-in diagnostic path; E prepares the selected manual save and invokes Windows
Save As on the actual winit event thread. Preview/result UI is dismissed before
ordinary quit saving; in-flight reads/writes must acknowledge first.

Executable `42f4bcff1f10c66a16ffc5b87073d2f2997f507a04c0e30d62e8cc106a14aaf2`
passes `docs/evidence/rust-save-transfer-smoke/1796102121974-35124`:
foreign-area and duplicate refusals, preview/cancel, English/Czech text, frozen
paused gameplay, exact new manual import with opaque UTF-16 metadata, unchanged
old slots/auto/preferences/live baseline, selected export, no overwrite and
ordinary confirmed Load. Quitting with an unconfirmed preview exits with code 0.
Six captures were reviewed. This uses explicit diagnostic paths, rather than
claiming an OS file-drop test.

Separate real Windows receipt `docs/evidence/rust-save-os/1796102375979-46072`
passes actual E → native JSON Save As → chosen accented filename → saved receipt,
then a second Save As → Escape cancellation. Export bytes match the selected
manual slot and pass source validation; paused Game/progress/epoch remain equal.
The owned process exits with code 0. Actual OS drag/drop and other native platform dialogs
remain unverified. No network, audio/FPS or complete platform qualification follows.

The first integrated receipt `1796101750152-17120` remains failed: its observer
did not catch the command promise rejection for a correctly refused duplicate.
Cleanup also exposed an actual quit bug: an open uncommitted preview blocked the
final save. The observer and quit path were corrected separately; that earlier
run required harness cleanup and is not relabelled as a clean exit.
