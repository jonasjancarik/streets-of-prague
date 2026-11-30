# Source furniture preparation

The first runnable checkpoint qualifies source kind/footprint classifications,
all twenty furnitureMatrices buckets and explicit disabled-job output. It does
not yet port complete inferred/mapped/grate placement or admit native scenery.

Kinds retain source indices 0..19, including wall post boxes, stolpersteine and
tree grates. `Kind::size` is the actual unpadded source half footprint;
`flat`/`knockable` retain source collision classifications. Final spot indices,
not per-kind matrix offsets, are the tile-local owner indices for solid stamping.
No dynamic actor identity or substitute model is allocated here.

Matrices preserve actual Three.makeRotationY arithmetic, source z-0.04 position
and ground-plane slope shear. The existing Three r187 source hashes/MIT notice
under `rust/third_party/three` cover these operations. Source CPU z/slope NaN and
Infinity remain in the returned arrays and index counts. The separate
`Output::validate_native_data` rejects those values without deleting objects;
success is a data-only check, not a renderer/world-ready flag. Missing source
inputs will be Err(Unready), never NaN or an automatic disabled layer.

The independent `rust-reference-furniture.mjs` oracle executes the actual source
furniture functions, actual worker replacement statements, actual ownership loops
and actual asset decoders. GPU-disabled Chrome paints the complete zone grid,
including genuine Canvas arcs, then records spot order, matrix bits and ordered
height calls. Its 34 cases contain 480 spots, 6,238 height calls and 3,758,828 zone
cells. Separate component cases cover all twenty matrix buckets and the strict
12-metre bench/bin replacement branch at adjacent representable mapped positions.
The 14,453,605 decoded JSON bytes are capped at 64 MiB.

Full placement will initially consume complete recorded zone bytes. Native zone
production remains gated: actual source circles/conics are not represented by
the line kernel, and installed data requires passage strokes up to 35 pixels and
walk clearances up to 42.2 pixels. No analytic-circle/segment-box replacement or
empty collider query is an admitted substitute. Original roads order, reserved
lamps, structures and distinct furnitureBuildings/collision-building inputs remain
explicit source producer contracts; unavailable evidence never silently cuts
density. Source-disabled/ground-absent worker behavior is a separate explicit case.
