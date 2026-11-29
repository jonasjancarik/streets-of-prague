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
the source SHA-256 and 163 save cases plus 24 storage operations. The ordinary
tests cover 162 cases, migration, nested malformed fields, numeric boundaries,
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
export/import UI, autosave cadence, settings/preferences and browser storage execution
remain separate integration/acceptance work. Native code
must preserve the owned progression payload for systems that are not yet ported.

## Atomic native adapter

On native targets, `persistence::FileStorage::open(directory)` implements `Storage`.
`open_with_limit(directory, bytes)` overrides the default 16 MiB per-file IO budget;
the byte limit is a storage error, not a narrowing of the shared save validator.
Slots retain their source logical keys. UTF-8 key bytes are encoded as lowercase
hex filenames so colons, Unicode and slashes cannot address paths outside the chosen
directory. Enumeration ignores unrelated files and abandoned staging files and uses
stable lexical key order; timestamp sorting remains in the shared source helper.

Writes reserve a unique same-directory temporary file with create_new, write and
sync it, close its handle, then rename over the destination. The old file is never
deleted first. Failed writes/rename leave the prior destination intact and clean
their own staging file when possible. A stale staging file does not hide a valid
slot. Symlinks/non-regular save entries are rejected rather than followed. Corrupt,
newer-version, oversized and invalid UTF-8 files are not removed by reads. Hosts
should report IO failures distinctly from an absent slot; the source-shaped helper
still treats blocked storage reads as unavailable.

Three real filesystem tests pass on the current Windows environment, including
overwrite, a locked destination failing atomic replacement, staging cleanup,
Unicode/path-like keys, unknown/corrupt saves, byte limits and invalid UTF-8. This
does not qualify macOS/Linux or power-loss durability across filesystems; directory
journal flushing and installer/storage location policy remain release work. The
adapter is excluded from Wasm, leaving DTO/slot behavior portable.
