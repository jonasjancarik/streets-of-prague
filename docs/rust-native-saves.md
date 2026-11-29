# Native save writer checkpoint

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
The save is source SaveData, never serialized `Game`.

Fresh native MVP sessions explicitly supply their actual current single-player
state: clear fixed weather, no jobs/reputation/heat, source default wallet and
health, current season. Existing documents use the lossless patch adapter. Unknown
subtrees are not replaced by fresh defaults. The native read/restore path is not
yet admitted, so this checkpoint does not claim imported-game restoration.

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

Remaining Stage 9 gates include native restore and unsupported-system admission,
save listing/load/delete/import/export UI, preferences application, localized and
accessible controls, platform profile locations, focus/suspend persistence policy,
and final service/platform acceptance. Complete progression, night/weather
presentation and other vehicle ownership remain their separate milestone gates.
