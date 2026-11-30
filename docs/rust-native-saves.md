# Native save and resume checkpoint

Run native play with `--save-dir <profile-directory>` to enable file saves. F5
creates a source `hand:<Date.now()>` slot; an admitted simulation interval strictly
greater than five seconds creates `auto`. Escape/window close wait for the final
auto write. If another write is active, shutdown waits for it and then takes a
fresh final snapshot. Paused manual saving is allowed. Saving is disabled by
default while the native session/start-screen flow is still being integrated;
test scenes without an explicit profile cannot overwrite real user data.

The event thread copies only the live pose, clock, wallet, health and small vehicle
state. A single worker owns projection, source-v2 composition/patching, validation,
encoding and atomic FileStorage replacement. Concurrent manual requests return
busy; no queue of arbitrary snapshots accumulates. Failed writes retain the old
slot and authoritative baseline, report failure in the HUD, and permit retry.
Failed final writes keep the live game open and restore its previous pause state.
Pending final writes reject mutating controls/commands. Retired raw documents are
released on a worker, including the last old baseline reference. The save is
source SaveData, never serialized `Game`; surface/GPU presence is not required
to capture an already-started CPU session during suspension.

Fresh native MVP sessions explicitly supply their actual current single-player
state: clear fixed weather, no jobs/reputation/heat, source default wallet and
health, current season. Existing documents use the lossless patch adapter. Unknown
subtrees are not replaced by fresh defaults. Jobs/reputation archives remain raw;
their gameplay consumers are still unported. Season has a live owner and is
captured after the source truthy/clamp/round resume rules.

The currently rendered fallback hatch qualifies its paint from selected authored
Paint/DoorPaint linear material factors with source THREE.Color.getHexString
conversion. The shipped asset yields `#a03f3f`, matching the actual Three loader.
Only the actual hatch/no-variant model is admitted; other Physical profiles do
not become hatch saves by substitution. Entering from an on-foot baseline uses
the explicit new-vehicle adapter. A completed exit captures `car:null`; an
occupied baseline retains unported raw vehicle fields and updates live damage.
Future model/appearance switching must replace this identity qualification
together with the real prepared resources and applied paint.

`node scripts/rust-saves-smoke.mjs` runs a real native window with an isolated
ignored profile. It checks ordinary timed E entry/exit, manual foot/driving/exit
saves, the five-second autosave, paused manual save, final shutdown flush and no
temporary-file leak. Every written document passes the actual `src/save.ts`
validator. Actual Proj4js inverse coordinates and source compass headings match.
The saved-state HUD was inspected at TPV size. Existing four native FileStorage
fault/UTF-16 tests and all 24 app CPU tests pass; native strict Clippy and shared
app/render Wasm checks pass. This is correctness evidence, not a timing run.

## Explicit profile resume

`--save-dir <profile-directory> --resume auto` (or `hand:<timestamp>`) reads a
source slot on a worker. Area/schema validation and separate live-state admission
happen before activation or any automatic write. Native currently admits clear
fixed weather, zero police heat, on-foot saves, and the actually prepared hatch
paint/no variant with supported damage state. Courier boxes/radio/armour/broken
parts/dents and other vehicle models/paints remain named admission gates. This
does not classify a decoder-valid unsupported save as corrupt or clear its file.
Live capture also refuses an active bridge fall, fatal bridge/provider state or
poisoned Physical rim query. A partly advanced failing actor cannot overwrite a
good slot. Ordinary cached last-deck/shore history is transient, as in source;
its presence alone does not reject a settled car.

Map-tile availability supplies this host's `world.hasAt` boundary. Country data
has no provider yet. A genuinely unavailable point uses the source index clamp,
not a fallback caused by transient cache misses. After the destination collision
and renderer are ready, a worker searches the owned bounded collision snapshot
with the source `nearestWalkable(...,150)` ring order and five-cell footprint.
Source on-foot resume retains the existing heading; supported cars retain their
saved heading and start the ordinary timed E controller. Clock, money, health,
held ticket and season use the source restore rules. No simulation or autosave
advances during restore. Original opaque state stays authoritative for capture.

`scripts/rust-reference-placement.mjs` executes the real private source placement
helper; 288 cases check point selection, probe counts, short-circuit order and
blocked fallback. Unavailable collision aborts rather than becoming clear ground.
`node scripts/rust-resume-smoke.mjs` runs native sessions covering on-foot clamps,
season/ticket restoration, ignored foot heading, ordinary hatch boarding, opaque
UTF-16 car/progress metadata and an 8 MiB unknown payload. It checks blocked
mutations during the final write and a real non-directory write failure: the
game stays open, retains the old file, restores pause state and saves after the
profile is repaired. Unsupported paint is rejected with its file unchanged.
Six captures cover TPV/overhead/eye placement; inspected overhead and eye views
show readable HUD. These do not qualify the still incomplete scene/cabin presentation.
Native Clippy with warnings denied, placement fixtures and shared Wasm pass.
The loopback client now rejects a connection closed without a response, making
native startup/restore failures diagnosable rather than leaving unresolved waits.

Remaining Stage 9 gates include wider unsupported-system admission, start-screen
and save listing/load/delete/import/export UI, preferences application, localized and
accessible controls, platform profile locations, focus/suspend persistence policy,
and final service/platform acceptance. Complete progression, night/weather
presentation and other vehicle ownership remain their separate milestone gates.

The host now tracks a car lifetime independently of model and paint. A successful
worker write records the exact captured lifetime alongside its lossless baseline;
that key never enters the source save schema. Saving the same restored car keeps
its opaque fields. Replacing it with an identical-looking car captures a fresh
car subtree. The native resume regression passes both cases, preventing retired
car metadata from leaking into a replacement, including while writes are owned
by the worker.

Native on-foot death now uses the source settled guard: manual/automatic captures
skip wasted/dead state. Closing while dead retains the last valid slot; a valid
snapshot already owned by a worker finishes first. The actual mapped landing /
hospital scene checks rejected dead saves and byte-identical last-slot retention
on a second dead exit. See [native recovery](rust-native-recovery.md).
