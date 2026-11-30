# Bounded indexed terrain cuts

`ground_subdivision::prepare_cut` now composes the complete source indexed cut
under one 128 MiB / 100M-work budget. It consumes unpublished `Prepared` geometry
and owned outlines, carries prior work/peak, builds the step index, groups labels,
joins outlines, assigns holes, triangulates and emits indexed geometry/side/alpha
arrays. Its `Cut` result can pass `prepared` and `Some(sides)` to conformity and
then final draping. It is a numeric worker result, not native tile readiness.

All variable buffers grow fallibly. The output identity map uses bounded open
addressing; original vertices remain distinct by original ID and label, while
generated vertices use source rounded coordinates, label and Float32 alpha-key
aliases. Source label zero, signed zero, NaN/Inf alpha and optional empty alpha
remain distinct where the source preserves them. Fixed index Arc control blocks
retain the standard allocator's OOM behavior; this is not a general fallible
allocator or process-RSS guarantee.

The complete preparation matches all 216 actual source jobs, 3,386 output
vertices, 10,971 indices and 3,576 ordered label queries exactly. Every job passes
its exact byte/work frontier and refuses one unit less. Every provider-call
failure releases partial state. The reference corpus's largest actual requested
heap is 19,128 bytes within a 19,928-byte charge. A separate 1,000-repeated-cut
test peaks at 226,320 requested bytes within 227,048 charged bytes, consuming
674,590 work units; temporary buffers retire between triangles. Plain-grid hash
growth, spare input capacities, malformed input and optional empty alpha are
also checked. These fixture numbers do not predict full-city performance.

The native application still uses the older expanded MVP path. Effective
same-revision source/provider ownership, complete layer
composition/publication and actual moving-play/device qualification remain gates.
No coarse surface is hidden by this preparation API.

`prepare_cut_controlled` additionally retains a shared atomic cancellation owner.
Every variable-buffer growth, each 1,024-metered-work boundary and the final
result handoff check it; cancellation drops the entire unpublished candidate.
The shared index, clipping, outline and Earcut kernels inherit this control.
Tests cancel at all 3,576 source-query boundaries, including the last query, with
zero retained partial allocation. Pre-cancelled jobs make no provider query.
The optional control-block reservation is separately charged. Provider-internal
execution is not interrupted or included in a wall-clock guarantee, and the host
must still check generation/cancellation at actual tile publication.

```text
scripts/rust.ps1 test -p sop-world --test ground_cut --locked --offline
```

The following references qualify the component arithmetic and source ordering.

The native MVP's `terrain_cut::Index::cut` currently returns expanded triangles.
Its older step fixtures compare reordered faces with a numeric tolerance. That
does not qualify the original `cutTerrainSteps` indexed arrays, vertex identity,
alpha deduplication, query order or a cumulative adaptive-ground resource bound.

`scripts/rust-reference-ground-cut.mjs` now executes the complete original
`TerrainStepIndex`, `stepSides` and `cutTerrainSteps`, with no substitute cutter
or triangulator. Its reference contains 108 cases and 216 consecutive tile-layer
jobs, 3,386 output vertices, 10,971 indices and 3,576 ordered label queries.
All indexed positions, labels and optional alpha are retained. Source index
segments/cells and actual near-query order are also observed, including an
explicit private stamp-rollover state. The same actual index is then reused by
both complete jobs. The fixture decodes to 261,297 bytes.

Cases include enclosed/narrow terraces, holes, touching cells, multiple labels,
overlap, remote/border-only outlines, negative spatial cells and rounded keys.
Repeated and reversed triangles and distinct original vertices with identical
coordinates preserve source identity. Nonfinite alpha and signed zero remain
numeric reference values. Source/Three/Earcut hashes are recorded.

The test-only `terrain_cut::recorded_source` path now reproduces every recorded
index segment/cell, near-query order, complete indexed output and label query bit
for bit. Original vertex identity is retained separately from generated-point
keys, including the source's Float32 alpha-key aliases. Source rounding and the
source hypot arithmetic replace the older approximate key/length operations.
The native MVP continues to use expanded triangles rather than this indexed
identity contract; shared internal kernels do not promote it to complete ground.

The recorded cutter now consumes the bounded segment/cell index directly; all
216 source jobs and stamp/query observations remain exact. Its retained-result
ownership and cumulative resource checks are described in
[step index](rust-ground-step-index.md). The complete `prepare_cut` composition
now also meters arrangement, triangulation, grouping and output together.
The Earcut kernel now accepts that same cumulative budget and fallibly meters
its own scratch/output, with a separate exact source corpus; see
[triangulation](rust-ground-triangulation.md).

Supporting-line clipping now uses a shared flat arrangement kernel in both the
expanded MVP and the recorded indexed adapter. Its internal `arrange_in` accepts
the same cumulative budget; flat vertex/span buffers and distance scratch grow
fallibly, account overlapping generations and release retired intermediates.
All 96 direct source cases match every intermediate part, vertex identity and
alpha, as do the complete recorded indexed jobs. Exact byte/work frontiers and
ten allocator failure sites pass. The representative allocation peak is 2,176
requested bytes within a 2,296-byte logical charge. This is not a full-city bound.
The older MVP adapter still starts separate per-triangle budgets; its label/output
copies remain outside them. It is separate from the complete `prepare_cut` path.

Outline joining now also has a shared `outline_in` budget boundary. Fallible
canonical entries, ordered edge slots, traversal scratch and flat rings preserve
source Map insertion, overwrite, cancellation and reinsertion semantics. Every
lookup, turn candidate, simplification scan and removed-vertex move consumes
work. Linear probes use no hidden map/tree allocations; pathological input
refuses at the shared work limit. This is not a claim of optimal join complexity.

Its 168 direct source cases preserve 180 rings and 732 ordered vertices,
including canonical identity/alpha after erase/reinsert, touching pieces, holes,
duplicates, rounded keys and opposite windings. Twelve source open-outline
failures return an atomic error. Exact resource frontiers pass; all six allocation
failure sites retire partial state. A representative holed join peaks at 4,864
requested bytes within its 4,936-byte charge. Returned rings remain charged until
their caller retires them. `prepare_cut` composes these internal boundaries with
grouping/output and overlapping input/output generations under one budget.

```text
node scripts/rust-reference-ground-arrangement.mjs --check
node scripts/rust-reference-ground-outline.mjs --check
scripts/rust.ps1 test -p sop-world --lib arrangement --locked --offline
```

The test-only recorded path remains a separate reference implementation. The
bounded numeric preparation must still join actual source refinement, conformity,
final array handoff and tile-generation ownership before native ground can be
admitted. Expanded MVP triangles are not relabelled as that implementation.

```text
node scripts/rust-reference-ground-cut.mjs --check
scripts/rust.ps1 test -p sop-world --lib complete_recorded_source_indexed_cut_arrays_and_query_order --locked --offline
```
