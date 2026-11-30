# Exact default terrain sampling

`terrain::SourceSampler` pairs a prepared index with immutable lattice and terrace
inputs, preserving the source default `plane=false`, `lines=true` profile. Omitted
and false side arguments select automatic dry/terrace ground; true selects water;
numeric labels, including zero, remain explicit. Certified numeric NaNs remain
numeric results and do not represent missing input readiness.

The existing sampler now preserves an explicitly supplied all-zero label array.
The source `heightSampler` still uses step lines with that array, while the binary
reader's separate `pointLabels` logic returns no labels for an all-zero tile.
`HeightGrid::decode` now applies the source Float32 rounding once and that same
all-zero-label test. Step distances use finite V8 hypot arithmetic, degenerate
segments use the source `length || 1` denominator, and line bins preserve numeric
cell-key aliases. There is no tolerance adjustment or geometric epsilon change.

The actual TypeScript default sampler supplies 38,654 queries across 78 cases:
the existing reference map structures, explicit zero labels, degenerate lines,
cell aliases and 64 seeded diagonal/mixed-label cases. All output f64 bits match,
with NaNs compared as NaN. Nine binary decode cases separately match every decoded
Float32 height and the complete optional label array. Every prepared source query
observes zero allocations and deallocations.

Preparation caps lattices at 1,024 square, terraces at 4,096, lines at 65,536,
polygons at 4,096, contours at 16,384, combined vertices at 131,072 and bin inserts
at one million. A shared 128 MiB preparation admission includes visible borrowed
capacities, conservative map nodes and vector/sort growth overlap. Invalid and
late-refused preparation releases all new storage. Query positions and origin
coordinates in the paired source API are finite and within ±1,000,000.

This qualifies default terrain arithmetic and bounded input/index ownership.
Effective same-revision ground selection, the complete TIN/ramps/road/profile/
bridge/kerb composition and the full native movement-world adapter remain gates.
Experimental side-plane sampling is not the source default and is not enabled.

Strict all-target Clippy and shared Wasm checks pass. An actual serialized native
atmosphere-profile session after the decoding changes passed 2,581 control steps
and 12 captures through walking, jumping, entry, driving, exit, phone and pause.
Overhead, third-person and eye-height captures were inspected; existing missing
scene/material families remain visible. The local record is
`docs/evidence/rust-stage8/atmosphere-native/1796027449319-48080/`.
CPU builds overlapped this correctness check; it is not performance evidence.

```text
node scripts/rust-reference-terrain-exact.mjs
scripts/rust.ps1 test -p sop-world --test terrain_exact --test terrain --test readers --locked --offline
```
