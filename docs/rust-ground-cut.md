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

This is a reference checkpoint only. The complete indexed Rust cutter and its
fallible allocation/work/retirement qualification remain required. It must join
the existing source refinement, conformity and final array handoff before a
complete native adaptive-ground layer can be admitted. Expanded MVP triangles
are not silently relabelled as that implementation.

```text
node scripts/rust-reference-ground-cut.mjs --check
```
