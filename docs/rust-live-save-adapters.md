# Existing-save capture and restore adapters

`sop-app::persistence::live` connects the lossless source `SaveData`,
`MapIndex::projection()` and shared Clock/Wallet/Health state without depending
on Game, a native entry point, storage or UI. The existing-document adapters do
not invent weather, jobs, reputation or vehicle metadata. The separately added
[fresh factory](rust-fresh-save-capture.md) requires complete caller-owned inputs.

The caller retains the authoritative raw SaveData. Both adapters require its
area to match the map index. They return owned results and never mutate that
document or any live component. Save operations allocate bounded raw documents,
patches and owned descriptor strings; they are not per-tick functions.

## Restore plan

`prepare_restore(&SaveData, &MapIndex)` returns:

- The projected source target and an alternative unavailable-map fallback using
  the source origin/size bounds with a 40 m inset. The host selects the fallback
  only after actual country readiness and `world.hasAt` results. The clamp uses
  `max(a,min(b,v))`, including the source behavior for a map smaller than 80 m.
- Source clock time/night, clamped money/health/heat, and the held ticket's numeric
  fields. These are state projections, not replacement serialized data. Resume
  changes only the fields source resume assigns, preserving other live transients.
- The saved car heading and an owned raw saved-car candidate. A portable descriptor
  is optional when its strings contain lone UTF-16 surrogates. A decoded descriptor
  still proves no model support: the host must resolve its actual model/type registry.

The source computes a saved heading but uses it only when creating a supported
car. Its on-foot resume teleports without assigning that heading to the walker.
This adapter exposes `car_heading` and does not change actor/camera orientation.
An unsupported candidate remains raw; preparing a plan does not remove, replace
or normalize its car or progression fields.

The host owns streaming, collision readiness, teleport/support selection, actual
vehicle creation and restored boarding. Weather/season/progression restoration,
missions, police behavior and native settings/UI remain separate consumers.

## Capture on an existing document

`capture_existing(&SaveData, &MapIndex, CaptureInput)` patches only `at`, geographic
`lat`/`lon`/compass `heading`, `clock`, `money`, `health` and explicit car/ticket
lifecycle fields. The host supplies the actual source capture actor: the unburnt
occupied car, otherwise the walker. The index origin is not added to the CRS.
Source settled/playing/saving eligibility stays with the host.

Car capture requires an explicit choice:

- `StillOnFoot` requires an already-null saved car. It cannot silently delete a car
  whose model has not been restored.
- `Exited` explicitly clears the car after an actual exit/discard/burnt-car transition.
- `Occupied` requires the actual live supported type/paint/model descriptor to match
  the existing baseline. It patches only `car.damage`. Box, variant, radio, broken
  state, blows, ram and unknown siblings remain raw. A new car without a baseline
  is a missing-live-field error; this adapter does not fabricate its save record.

Ticket capture also requires intent:

- `Unchanged` requires matching held `from`/`minutes` numbers and preserves the
  entire raw ticket subtree, including unknown fields.
- `Purchased` requires a valid held ticket and replaces the old ticket object with
  the purchase's numbers, as source purchase does. It replaces metadata even if
  those numbers happen to equal the previous ones.
- `Expired`/`Cleared` require an empty live wallet ticket and explicitly write null.
  Capture itself does not call `ticketLeft` or invent an expiry event.

Nonfinite live values, invalid clock time, missing/mismatched car qualification,
unresolved ticket changes, geography failures and save-budget/validation failures
return explicit errors. The original document stays unchanged. Heat, weather,
season, street, jobs, reputation and other unsupported fields retain their raw
values until their actual producers gain owned capture adapters.

## Source evidence and limits

`node scripts/rust-reference-live-save.mjs` executes the actual main capture arrow
function, selected actual resume scalar statements, actual dev CRS conversion
statements, and source Clock/Wallet/Health classes. Source SHA-256 hashes record
provenance. Seven captures cover walking, occupied matching car, explicit exit,
burnt-car actor selection, ticket purchase/expiry and unchanged null tickets.
Seven restore plans cover clamping, unsupported/opaque car descriptors, distant
coordinates and a tiny map. Coordinates use the same geographic tolerances as
the independently qualified projection implementation; other numeric fields
compare exactly.

Five CPU tests also check missing-live-field failures, descriptor mismatch,
explicit repurchase, unresolved ticket intent, area/CRS/live-value errors and
transactional preservation of opaque UTF-16 car/ticket/weather/progression data.
Whole-document UTF-8 Value views deliberately fail for these fixtures; the
lossless raw APIs remain usable.

This is an existing-save adapter slice, not native save acceptance. It does not
provide native fresh-game policy, complete restoration, storage/UI flows, live
model qualification, gameplay scenarios or GPU/performance evidence. Explicit
caller-owned new-car composition is covered by the fresh factory. Raw SaveData
validation and its resource limits remain authoritative.
