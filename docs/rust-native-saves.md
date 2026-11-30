# Native save and resume checkpoint

Run native play with `--save-dir <profile-directory>` to enable file saves. F5
creates a source `hand:<Date.now()>` slot; an admitted simulation interval strictly
greater than five seconds creates `auto`. Quit game/window close wait for the final
auto write. If another write is active, shutdown waits for it and then takes a
fresh final snapshot. Paused manual saving is allowed. Saving is disabled by
default while the native session/start-screen flow is still being integrated;
test scenes without an explicit profile cannot overwrite real user data.
Escape/P now opens the connected [pause menu](rust-native-menu.md), including its
manual save and same-process load actions.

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
occupied baseline retains unported raw vehicle fields and updates live scalar
damage, broken lamps, blow records and ram flag.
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
paint/no variant with supported damage state. Courier boxes/armour and other
vehicle models/paints remain named admission gates. This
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

Restore readiness now covers the actual 150 m destination search, including
coarse readiness for every available tile it can query. It does not wait for
unrelated background render demand. The first Centrum stop-sign check exposed
this distinction: tile `4_10` failed its stair preparation cap while the real
destination in `4_8` was ready. The failed result remains in streaming status;
the destination regression proves that an in-search missing/failed tile still
blocks. The separate stair preparation defect was subsequently
[repaired within its existing limits](rust-native-stairs.md); the native
stop-walking run loads all25 wanted tiles. This does not claim that every stair
in the district has received visual acceptance.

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

## Damaged hatch capture and resume

The native snapshot now copies the actual bounded `DentState`, including the
case where body contact creates dents while scalar `Car.damage` remains zero.
The worker writes the source `broken`, `blows` and `ram` fields. Native Physics,
rollover, roll/pitch and bridge transients have no fields in source `main.ts`'s
capture: source resume constructs an upright car. They are omitted here too;
actual failed-query states still refuse capture. No replacement Game JSON is
used. Save validation and atomic file replacement finish before installing the
new authoritative raw baseline; a failed capture retains the last good file.

Worker restore prepares the source first eight blows, defaults missing `y` to
0.5 and `dy` to0, and applies the actual source depth clamp. A present blows
array increments the fresh source car's dent version once, including an empty
array; normalized zero-depth records are valid. The source validator still
rejects null optional numbers before this step. Broken lamps are restored.
Ram geometry and legacy `crush` without an overriding blows array remain explicit
unsupported restore cases; their files remain unchanged. The worker retains a
small boxed prepared dent state so event messages stay small; apply does not
decode opaque metadata on the event thread. `Resume::read_optional` distinguishes
an absent slot with one read, sharing the existing read/schema/admission path.

The existing lossless object implementation now has a thin bounded `RawObject`
wrapper. Same-car blow objects retain unknown keys, nested metadata and lone
UTF-16 surrogates while their owned numerical fields change. This provenance
uses the actual source stable-slot policy: append below eight, otherwise deepen
the matching or nearest existing object. It does not assume an eviction/shift.
Freshly appended records and replacement cars inherit no unrelated metadata.
Source jobs/reputation and unknown car siblings remain raw.

`scripts/rust-reference-saved-damage.mjs` records the actual source car's
eight-record nearest merge plus the original main.ts restore assignment. Four
native CPU tests cover manual file write/read, actual timed entry, source
normalization, lamps/opaque metadata, stable-slot merge/new append, omitted
transients, unsupported input and byte-identical last-good-file retention.
Shared damage and persistence regressions cover normalized zero-depth records,
UTF-16/duplicate-key handling and transactional failures. Actual impact/save/
quit/resume scene acceptance is integration-owned, separate from these CPU checks.

## In-session load preparation

`saves::load::read` runs on the worker, reuses the single-read source migration
and admission path, and returns typed NoSave/Read/Unsupported errors without
message matching. It prepares season truthiness/round/clamp together with dent
state. `load::prepare` applies those typed values to caller-owned fresh Game and
Progress plus the actual placed foot point and ready Ground. It returns an owned
Prepared only on success. The caller supplies its own actual fresh-time/season
policy and default parked car; this helper creates no clocks or defaults and
does no file I/O or JSON decoding while applying the candidate.

The host keeps the live game paused and retains the candidate while checking
presentation/camera resources. Prepared provides an AutoWrite worker job holding
only an immutable SaveData reference. The job atomically writes the exact loaded,
migrated source document to `auto`, matching browser load's write-before-restart
policy. It does not recapture normalized live health/money, advance timestamps,
write preferences, or discard opaque fields. Only after the matching write and
qualification succeed may the host install the candidate and retire the old city.
The host serializes profile writes and rejects stale load generations; the helper
adds no queue or implicit retry.

Three focused CPU tests cover V1 migration and opaque UTF-16 preservation, raw
auto equality despite candidate vitals clamps, missing/IO/unsupported error kinds,
late candidate entry failure and a real FileStorage quota failure. Original live
Game/Progress and the previous auto file stay unchanged on either failure. This
is the data/application boundary. The connected keyboard/menu, scene retirement
and live foot/hatch load receipt are documented in [native pause/load](rust-native-menu.md).

## Remembered car radio station

The worker now prepares `Resume::remembered_station` (also carried by the owned
load candidate). Source `car.radio` is an optional finite Number: undefined means
the car takes the currently tuned station; -1/valid station integers are remembered;
other finite numbers take the source reselect branch on actual entry. A private
runtime rejected marker represents only that branch and is never exported as save
data. The original source document keeps its exact field until an actual radio
OwnerStation write occurs. No JSON decode or file read is added to candidate apply.

After taking the existing small snapshot, the host may call
`snapshot.with_radio_station(actual_car_key, actual_written_station)` using
`LiveRadio::remembered(key)`. It validates the occupied lifetime and actual source
station range. The worker patches only `car.radio`, preserving opaque car/progression
siblings. Without an actual write, capture leaves the raw field unchanged. Fresh
cars without a write omit the field, matching source undefined/JSON stringify;
on-foot saves remain `car:null`. This never writes the separate `radio` preference.

Two focused CPU cases cover undefined/valid/invalid source numbers, private-marker
rejection, real file capture/read/qualification, unchanged raw invalid state,
opaque UTF-16 siblings, wrong-car refusal and independent preference retention.
Live tune/save/menu-load/fresh-process acceptance is recorded in the
[connected radio receipt](rust-radio-live.md#connected-native-receipt-30-november).
