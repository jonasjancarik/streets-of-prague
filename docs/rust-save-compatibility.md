# Rust save compatibility slice

This worktree ports the existing `src/save.ts` version 1/2 reader, validator,
migration and synchronous slot semantics. It is a component checkpoint, not
Stage 9 acceptance or a complete live save/restore flow.

`sop_app::persistence` exposes:

- `decode(&str) -> Result<SaveData, DecodeError>` and `upgrade(Value) -> Option<SaveData>`.
- `SaveData::value`, `into_value`, `area`, `position`, `at`, `clock`, `car`; `with_value`
  clones and revalidates edits, leaving the original untouched on failure.
- `encode(&SaveData)`, and `check(raw, area) -> Check::{Ok, OtherArea, Unreadable}`.
- A host-independent `Storage` interface and source-compatible `read_save`,
  `unreadable`, `write_save`, `clear_save`, `list_saves`, `key` and injected-clock
  `new_slot` helpers. Browser key names stay `save:auto` / `save:hand:*`.

The validated payload is an owned JSON Value, preserving unknown top-level and
nested state. The source checks `jobs.done` and `rep` only as objects; their entry
values remain unmodified. Money/health/heat, season and job counters keep the source's
finite-number rules without added clamping or integer requirements. Version 1
overwrites jobs/reputation with empty version 2 defaults, as the source does.
Unsupported future versions and corrupt saves remain in storage. Read/storage
errors do not delete them; failed writes/deletes preserve the previous payload.
Listing excludes saves from other areas but retains unreadable hand slots and
preserves partial results if storage becomes unavailable during enumeration.

Numbers round through JavaScript Number precision. Numeric overflow in unvalidated
extension values is accepted and encodes as null, matching JSON.parse followed by
JSON.stringify; overflow in validated finite-number fields still rejects the save.
JSON object key formatting/order is not a byte-identical export guarantee.

`node scripts/rust-reference-saves.mjs` executes the actual TypeScript module with
only UI imports removed; it does not mirror its validator. The fixture records
the source SHA-256 and 141 save cases plus 24 storage operations. The ordinary
tests cover 140 cases, migration, nested malformed fields, numeric boundaries,
unknown progression/vehicle fields, Unicode, round trips, storage quota/permission
failures, partial listing and transactional edits.

An exact parser gate remains open: JavaScript JSON.parse accepts lone escaped
UTF-16 surrogate strings, while serde_json rejects them because Rust strings are
UTF-8. The fixture retains one such source-accepted save and the separately named
gate is ignored in the ordinary suite. It fails explicitly with:

```powershell
./scripts/rust.ps1 test -p sop-app --test persistence exact_js_lone_surrogate_string_gate --locked --offline '--' --ignored
```

This difference must be resolved before claiming all legacy JSON inputs are
compatible. serde_json's default recursion limit also differs from the source
parser for unusually deeply nested extension values; no universal JSON parser
equivalence is claimed by the current component slice.

Native geographic conversion, actual gameplay restoration, asynchronous readiness,
export/import UI, atomic native storage, autosave cadence, settings/preferences and
browser storage execution remain separate integration/acceptance work. Native code
must preserve the owned progression payload for systems that are not yet ported.
