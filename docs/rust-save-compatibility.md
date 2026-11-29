# Rust save compatibility slice

This worktree ports the existing `src/save.ts` version 1/2 reader, validator,
migration and synchronous slot semantics. It is a component checkpoint, not
Stage 9 acceptance or a complete live save/restore flow.

`sop_app::persistence` exposes:

- `decode(&str) -> Result<SaveData, DecodeError>`, configurable `decode_with_limits`,
  and a bounded/drop-safe `upgrade(Value) -> Option<SaveData>` convenience path.
- `SaveData::position`, `at`, `clock`, `area() -> Option<&str>` and `matches_area`.
- `field_raw(&[&str])` returns an owned `RawValue` at an object path without
  decoding its children. `field_value` and `try_value` are fallible UTF-8 views;
  failure must never be used to discard or replace the authoritative save.
- `patched` takes `SavePatch::set(path, Value)` or `SavePatch::from_raw(path, json)`.
  It clones and revalidates named edits transactionally, preserving the original
  on failure. Patch payloads flatten immediately, including rejection/drop paths.
- `encode(&SaveData)`, and `check(raw, area) -> Check::{Ok, OtherArea, Unreadable}`.
- A host-independent `Storage` interface and source-compatible `read_save`,
  `unreadable`, `write_save`, `clear_save`, `list_saves`, `key` and injected-clock
  `new_slot` helpers. Browser key names stay `save:auto` / `save:hand:*`.

The validated payload consists of a shallow owned object and raw JSON member
spans. Opaque children remain flat strings, preserving unknown top-level and
nested state, including escaped lone UTF-16 surrogates. No replacement characters
or private encodings are introduced. Property names compare as actual UTF-16
code units, so escaped aliases and duplicate keys follow source last-wins rules.
Unchanged raw strings/subtrees survive coordinate or nested car-damage edits.
An area containing an unpaired surrogate remains preserved but cannot match an
ordinary Rust UTF-8 area name. The source checks `jobs.done` and `rep` only as objects; their entry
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
the source SHA-256 and 171 save cases plus 24 storage operations. The ordinary
tests cover all cases, migration, nested malformed fields, numeric boundaries,
unknown progression/vehicle fields, Unicode, round trips, storage quota/permission
failures, partial listing and transactional edits.

The previous lone-UTF-16-surrogate parser gate is closed. It now runs in the ordinary
suite, covering load, edit and re-export, plus opaque car/progression metadata,
distinct unpaired keys, duplicate escaped keys and legitimate private Unicode.
`serde_json`'s approved `raw_value` feature validates these raw tokens without
converting them into Rust strings. A full `Value` remains unavailable for those
inputs by design; the raw save stays usable. `float_roundtrip` retains source
binary64 boundary decisions in optional value views.

## Depth and resource boundaries

`rust-reference-save-depth.mjs` separately audits source parse/upgrade and source
JSON.stringify in Node v24.22.3. The old recursive Value reader accepted extension
nesting through depth 126 and rejected depth 127 at just 546 input bytes. The actual
source accepts all tested depths through 65,536; its largest tested successful
JSON.stringify depth was 4,096, while 8,192 and 65,536 exceeded that engine's stack.
These are separate parser and serializer findings, not an exact browser stack limit.

The new reader uses bounded iterative scans and RawValue's iterative syntax path.
Unknown trees have no recursive Value allocation, traversal or destructor. Tests
decode/clone/patch/export/drop 65,536 extension arrays with a slightly raised limit
on a 128 KiB thread stack; owned Value conversion/rejection at depth 100,000 is also
drained iteratively. No serde recursion-limit flag is disabled. A diagnostic is:

```powershell
node scripts/rust-reference-save-depth.mjs
./scripts/rust.ps1 run -p sop-app --example save_depth_probe --locked --offline
```

Default limits are 16 MiB of input, 65,536 total nested containers and 65,536
materialized object members/array items; patches have at most 64 path segments and
256 edits. Opaque unknown objects/arrays are not materialized. A save containing
65,536 extension arrays plus its outer object exceeds the default depth by one;
`decode_with_limits` can admit it safely. Limit errors are explicit and preserve
stored data. The source-created saves in the depth audit fit the default limits.
This is bounded compatibility, not an unbounded JSON input guarantee.

Native geographic conversion, actual gameplay restoration, asynchronous readiness,
export/import UI, autosave cadence, settings/preferences and browser storage execution
remain separate integration/acceptance work. Native code
must preserve the owned progression payload for systems that are not yet ported.

## Atomic native adapter

On native targets, `persistence::FileStorage::open(directory)` implements `Storage`.
`open_with_limit(directory, bytes)` overrides the default 16 MiB per-file IO budget;
the byte limit is a storage error; decoding has its separately configurable budget.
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

Four real filesystem tests pass on the current Windows environment, including
overwrite, a locked destination failing atomic replacement, staging cleanup,
Unicode/path-like keys, unknown/corrupt saves, byte limits and invalid UTF-8. Opaque
UTF-16 car/progression data also survives a real file load/patch/write cycle. This
does not qualify macOS/Linux or power-loss durability across filesystems; directory
journal flushing and installer/storage location policy remain release work. The
adapter is excluded from Wasm, leaving DTO/slot behavior portable.
