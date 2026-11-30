# Source traffic and direction asset reader

`sign_placement::raw::decode_source` executes the data semantics of
`src/map/signs.ts::loadTrafficSigns` and `src/map/directions.ts::readDirections`.
It returns `Ok(None)` for the source JSON/schema/coercion refusal, and a separate
resource error for bounded admission failure. Transport, HTTP status, aborts and
the timeout race remain host responsibilities. No native provider is activated.

The immutable source receipt owns every accepted Float32 point row, original
name ordering, fixed atlas columns, first-insertion turn-key ordering, all turn
rows and Float64 direction records. Strings retain UTF16 units, including lone
surrogates; nonfinite numbers and signed zero remain CPU data. Duplicate JSON
keys use the last value. UTF8 replacement and the initial BOM match `Response.json`.
The flat token arena borrows the input during preparation and retains no input
or graph reference afterward. Depth is bounded before lexical JSON validation;
the existing `serde_json::RawValue` validator accepts source overflow tokens and
lone surrogate escapes without converting them through `serde_json::Value`.

Coercions use the actual source order: names become `String`, sign array-property
lookup precedes strict finite-coordinate checks, `(degrees || 0)` precedes angle
conversion, and Float32 construction follows turn coercion. Turn keys become
strings, headings become `Number`, and only string lane records are retained.
Direction readers keep their nullish string defaults, exact split/ECMAScript
trim rules, `Number(value) || 0`, colour test, panel filter and final angle order.
An own noncallable `toString` can cause the whole source read to refuse the asset.
The supported realm is vanilla parsed JSON with the pinned Node24/Chromium158
Array/Object builtins, not a monkeypatched JavaScript realm.

Recognised direction colours retain the original JSON value in the source.
Consequently `['green']` is not silently converted to `'green'`. The receipt
encodes a colour name plus its exact single-element-array nesting depth; no
other parsed-JSON structure can stringify to one of the four recognised names.
Unrecognised colours become the source literal `'blue'`.

JavaScript numeric string conversion uses the already installed `serde_json`
Ryu shortest formatter through a fixed stack writer, then ECMAScript's decimal
and exponent layout. Rust `Display` is unsuitable: binary64
`0x430bd8eb3ada3362` is exactly `979791148435052.25`; Rust chooses shortest `.3`
where JavaScript chooses `.2`. The source oracle includes this regression,
negative values, exponent boundaries, subnormals, large rounded integers and
16,384 deterministic finite binary64 bit-pattern probes. String-to-number uses
the source-qualified, allocation-free core `money::number_from_string` helper.

`admit_native` projects the complete receipt into the existing UTF8 catalogue,
points, turns and direction DTOs. Unsupported UTF16, nonfinite or out-of-domain
numbers, invalid point indices, non-string colours and unsupported gantry bounds
refuse the entire projection. Fractional gantry lane counts and panel indices
remain exact Float64 values, supported by the existing layout/placement consumers.
The raw receipt remains available. No row
is dropped, repaired or given a fallback. This validates native data representation;
it does not qualify atlas pixels, geometry, streaming or renderer readiness.
Global asset rows remain separate from the existing local placement limits.
Dedicated `AdmissionLimits` cap names at 4,096, native text at 16 MiB, staged
bytes at 128 MiB and work at 100 million; they do not reuse unrelated local
point/direction/post limits. Every Praha projection retains all 69,812 rows.

The hard reader limits are 64 MiB input, depth 64, two million token nodes,
262,144 names/point rows/turn rows, 65,536 directions, 262,144 branches/panels,
16 Mi cumulative normalized UTF16 units, 128 MiB staged capacity and 100 million
charged work units. Callers may lower these limits and cannot raise them. Every
token/row, lexical/coercion visit, hash probe/comparison and buffer movement is
charged. The source turn Map uses a bounded fallibly allocated index while
retaining first-key insertion order. Input bytes, nested capacities and temporary
old/new allocation overlap share one budget. Rejected mapped-panel capacities
remain conservatively charged, matching their source map-before-filter lifetime.
The native projection additionally charges the still-owned source receipt and
its new buffers. Errors publish no partial output or mutable global catalogue.

`scripts/rust-reference-sign-reader.mjs` source-extracts and executes the actual
unmodified reader functions. It includes all three complete installed assets
(2,523 / 9,790 / 69,812 rows), schema/refusal and coercion cases, all vanilla
prototype property names, duplicate keys, UTF16/UTF8 boundaries, original colour
arrays, nonfinite values, fractional source gantries and numeric conversions.
The gzip fixture has a 64 MiB inflation bound. Tests compare every accepted
field/row and refusal, exercise exact byte/work admission frontiers, retain raw
receipts after native rejection and count scoped allocations through success,
resource refusal and source refusal. Complete Praha preparation uses a
33,295,924-byte conservative staging charge versus a 26,716,902-byte measured
new-allocation peak; its native projection adds 2,293,671 bytes. These are CPU
correctness/allocation checks, not device performance measurements.

Paid-parking generation and effective tile-input preparation remain the next
separate checkpoint. They require the actual ordered graph-batch objects,
complete effective parking sections/crossings and an identity/revision-bound
catalogue candidate. No native/main/ground ownership or renderer wiring changes
are included in this reader checkpoint.
