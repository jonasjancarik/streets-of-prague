# Complete indexed terrain-cut reference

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
[step index](rust-ground-step-index.md). Arrangement, triangulation and output
storage still need a shared metered job budget before native admission.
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
The MVP adapter still starts a separate per-triangle budget, and subsequent
label grouping and indexed output remain outside this bound.
They must join one cumulative layer job before native adaptive-ground admission.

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
their caller retires them. Native adapters still use per-triangle envelopes and
copy label/output collections outside these boundaries; complete layer admission
must compose them rather than add independent budgets.

```text
node scripts/rust-reference-ground-arrangement.mjs --check
node scripts/rust-reference-ground-outline.mjs --check
scripts/rust.ps1 test -p sop-world --lib arrangement --locked --offline
```

This is still a reference checkpoint only. The test-only path's collection
allocations do not establish a cumulative native job bound. Its production
fallible allocation/work/retirement qualification remains required. It must join
the existing source refinement, conformity and final array handoff before a
complete native adaptive-ground layer can be admitted. Expanded MVP triangles
are not silently relabelled as that implementation.

```text
node scripts/rust-reference-ground-cut.mjs --check
scripts/rust.ps1 test -p sop-world --lib complete_recorded_source_indexed_cut_arrays_and_query_order --locked --offline
```
