# Native transfer host ownership

`native_save_transfer_host.rs` is a small event-thread owner over the existing
lossless transfer adapters and cached confirmation panel. It does not own Main,
game commands, pause, Save As, auto, gameplay, scene commits or preference policy.
Those remain integration-owner responsibilities. No new dependency or Cargo
change is required.

`State` retains one actual pending blocking job and its cancellation flag until
the matching completion is acknowledged. It also retains the single preview or
destination-choice flow, a checked u64 request serial, scene epoch/profile identity
and last successfully imported slot. It never queues multiple dropped files.
Per-path retention is capped at 131,072 encoded OS-string bytes; paint at 4,096
bytes, manual slot at 128 bytes. Existing 16 MiB/source decoder/file caps remain
inside the unchanged adapters. These are payload bounds, not a Tokio/process
heap limit.

## Main adapter

Declare the new module beside the existing transfer panel; replace the App's
panel-only field with `State`. Existing Main command/window integration remains
outside this commit. State exposes `set_language`, `rows`, `is_open`, `busy` and
`status`. Status retains the smoke scenario's structure:

```text
{state: actual Panel::status(), busy, request_generation, last_imported_slot,
 job: ImportRead|ExportRead|Committed|Exported|null, choosing_destination}
```

Before every begin/confirm/write call, Main must check **actual** Saved Games is
open, idle and paused, the intended source profile has write/read authority,
there is no competing SavedIO/scene transaction and the runtime is live. There
are no eligibility booleans in this API that pretend to prove those conditions.
Main must separately include host `busy()` in its save/pause snapshot gates and
route all overlay input before gameplay/list controls. Preview/result can be
open while no worker is busy; Main must also use `is_open()` for input ownership.

Public methods (callback always `FnOnce(Completion) + Send + 'static`):

```rust,ignore
state.begin_import(path: PathBuf, index: Arc<MapIndex>, paint: String,
                   lang: Lang, scene_epoch: u32, profile: PathBuf,
                   runtime: &tokio::runtime::Handle, on_complete)
    -> Result<(), StartError>;
state.begin_export(selected_slot: String, diagnostic_destination: Option<PathBuf>,
                   scene_epoch: u32, profile: PathBuf, runtime: &Handle, on_complete)
    -> Result<(), StartError>;
state.ack(completion: Completion, current_epoch: u32, current_profile: &Path) -> Effect;
state.input(Key::{Confirm,Cancel}, at_millis: u64, current_epoch: u32,
            current_profile: &Path, runtime: &Handle, on_complete)
    -> Result<Effect, StartError>;
state.resolve_destination(choice: Destination, selected: Option<PathBuf>,
                          current_epoch: u32, current_profile: &Path,
                          runtime: &Handle, on_complete) -> Result<(), StartError>;
state.cancel_read() -> bool;
state.fail_destination(choice: Destination, current_epoch: u32,
                       current_profile: &Path, error: transfer::Error)
    -> Result<(), StartError>;
```

The host callback posts `Event::SaveTransfer(completion)` through Main's existing
event proxy and immediately returns. It must not panic, perform more I/O,
reenter State or spawn another task. All adapter I/O and work-capture cleanup
have completed before delivery; a Tokio task may still be returning from that
final event-post callback when the event is processed. The retained JoinHandle
is dropped at acknowledgment, not used as an invented filesystem cancellation.

`Completion` owns serial/epoch/profile and typed
`Payload::{ImportRead,ExportRead,Committed,Exported,Cancelled}`. Neither the
completion nor the private source document/destination is serialized into status.
Main forwards current epoch/profile to ack; a foreign serial, profile, epoch or
operation kind cannot clear a newer pending job. A matching job from a retired
scene/profile is drained without installing its result. Even after an early
Cancel, its actual read job stays pending until that receipt arrives.

## Effects, destination and cancellation

- `Effect::None`: no scene/save-baseline action.
- `Effect::Imported(slot)`: refresh the ordinary saved-games catalog **only**.
  The imported source document has been written to a new manual key. Do not
  install a live baseline, load it, write auto or change the current Game.
- `Effect::ChooseDestination(choice)`: owns a non-Clone private token containing
  the actual prepared Export, bound epoch/profile/serial and optional explicit
  scripted destination. `choice.explicit_destination()` is read-only. For the
  ordinary path, Main calls the existing unsafe Save As wrapper with the real
  live HWND on its owning event thread. Pass the selected pathname to
  `resolve_destination`; `None` is quiet OS Cancel and spawns no write.

Export-read and destination choice keep the host busy without pretending to be
an import preview. The parent Saved Games panel remains visible while preparing
the export; completed export/error receipts use the existing transfer overlay.
After the user chooses a destination, exactly one export write is dispatched.
The same native adapter enforces selected-path, profile-subtree and no-overwrite
rules. Root handles an actual OS-dialog error with `fail_destination(choice,
epoch, profile, Error::Write)` (or the explicit Unsupported gate). This validates
the bound destination, drops only its matching flow and displays the actual
typed export failure; it is distinct from quiet OS Cancel. No write worker is
spawned and no invented destination is resolved. Raw OS error codes stay in
diagnostic logs, not the player message.

If a destination token belongs to another/newer flow, refusing it leaves that
flow/pending job alone. A token for the matching old flow but a now-retired
epoch/profile is consumed and that obsolete destination flow is dropped. A
matching destination/path/serial resource refusal drops its export and displays
the native Limit receipt; it cannot strand a consumed token as permanently busy.

Reading/Preview/Result/choice cancellation dismisses UI and retires a preview
document. A pending read is marked cancelled but retained, so no second worker
is admitted. The cancellation flag is checked before and after the unchanged
bounded adapter read; it does not abort an OS filesystem call already in flight.
Writing blocks Cancel. Confirm consumes the actual panel's Import once and also
checks current epoch/profile **before** dispatching any slot write. There is no
automatic retry or rollback claim after an external write.

Adapter panics unwind completely into typed Read/Write receipts. They do not
manufacture a source error for native cancellation. The callback/runtime-liveness
requirements are explicit: if Main closes its event sink or runtime first,
there is no honest way to claim a normal matching acknowledgment. Main must
cancel reads/drop previews, continue servicing actual completions, wait until
`busy()` is false and only then retire profiles/scenes or perform normal quit.
Dropping State sets the read cancellation flag; dropping a Tokio blocking-task
handle cannot abort a write and is not a substitute for that exit ordering.

## Checks and scope

The CPU carrier has 34 passing checks: four new host cases plus the focused
existing save/UI checks. New cases cover cancel-with-pending-job retention,
blocked second admission, foreign/stale acknowledgments, stale confirmation,
single-use commit, real manual publication without auto/preferences changes,
quiet OS-choice cancellation, old-scene export disposal, actual explicit export
and no-overwrite receipts, and caught adapter unwinds. Strict carrier Clippy
passes. Actual hard-link checks use permitted local NTFS access; the initial
sandbox denial remains in ignored local evidence.

```powershell
./scripts/rust.ps1 test -p sop-native --test native_save_transfer_host --locked --offline
./scripts/rust.ps1 clippy -p sop-native --test native_save_transfer_host --locked --offline -- -D warnings
```

This checkpoint does not invoke Save As, game commands, a real window, GPU,
device, network or live scenario. Main and the already prepared
`rust-save-transfer-smoke.mjs` are connected/run separately by the integration
owner. Source schema, adapters, existing UI modules, Cargo and Main are unchanged.
