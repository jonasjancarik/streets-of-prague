# Source collision-grid finishing

`tile_grid::finish` takes a fresh owned raw-red paint result, the source Geo,
actual step edges and street seeds. It preserves the source `tileGrid` ordering:
red >100 becomes solid 255, step edges stamp into that raster, street seeds flood
only free cells, and unvisited free cells become courtyard 254. Mark-on-push DFS
and left/right/up/down traversal order remain unchanged. Source zero-length seed
interpolation may produce NaN; those invalid typed-array indices reach no cell.
Prepared finite-point Grid queries retain source row orientation, edge conventions
and outside value 255.

The shared `raster::Geo` retains the actual `(H - (y + oy)) * 2` operation order,
which differs from the structure mask's `(y1 - y) * 2`. Tree stamping reexports
this same Geo type; all 189 trunk fixtures remain exact after that extraction.

The function consumes unpublished paint ownership, returning a Grid only after
all finishing succeeds. A failure discards that work; a world owner must retain
its previous published tile. Source paint, effective building/landmark inputs,
step generation, seed generation, tree/furniture mutation and native provider
admission are distinct prerequisites. This component does not certify them.

Input limits are 16 Mi cells, one million seeds and 131,072 step edges. Dimensions
come from validated Geo (at most 4096 each). Checked work is capped at 100 million
units; the moved paint capacity plus fixed seen/u32-stack storage is capped at
128 MiB. All dimensions/step work are checked before scratch preparation. Flood
work exhaustion still discards unpublished output. There is no truncation or
fallback to open terrain. Point lookups borrow prepared cells.

`node scripts/rust-reference-grid-flood.mjs` executes the unmodified source
tileGrid post-paint body, actual Geo/Grid and actual stampEdges. Its constructor
boundary supplies known raw-red pixels instead of rerunning painting, which has
separate Canvas byte oracles. All 141 grids /739,104 cells and 18,894 finite-point
queries match exactly. Cases cover 99/100/101 thresholds, isolated courtyards,
no/duplicate/outside/nonfinite seeds, fractional origins and all 13 existing
source step cases. Native world/camera switching and performance remain open.

## Complete worker paint recipe

`tile_grid::paint(&PaintInput)` now assembles the exact source opaque recipe:
water white, all wall polylines in one 1.8-pixel butt-cap stroke, bridge areas/roads
black only for the explicitly non-leveled profile, building and shed footprints
white, then each passage in its own black square-cap stroke. Coordinates retain
source Geo order until Float32 Canvas conversion. Shed corners retain source
Double cos/sin and transform order. `prepare` additionally applies the finishing
stage above. All input shapes are counted/validated before device copies; kernel
scratch and caller-owned input storage remain distinct.

`rust-reference-tile-grid.mjs` observes raw red before the unmodified source
tileGrid threshold/stamp/flood body completes. Its 92 cases contain 28 installed
map/profile cases and 64 synthetic mixtures. All 6,806,460 raw pixels and final
cells match through the actual Rust recipe. The 38,821,378-byte decoded fixture
stays below its 64 MiB cap. Real fixtures use explicit declared-land inputs;
upstream effective grounded/IPR/landmark selection is deliberately not certified.
Seeds are supplied fixture inputs; native street ownership/generation is still
the caller's separate responsibility.

The dense Praha 73_46 case (501×500, 240 buildings) initially exhausted the
unchanged 100 million raster-work cap. Qualified
[path-bounded alpha maintenance](rust-canvas-dirty-bounds.md) preserves every
reference byte, with 946,306 total charged operations on that case and 2,267,788
at the corpus maximum. These are algorithmic work counts, not measured speedups.
No input geometry, source labels, thresholds or resource limits were reduced.
Native still uses its earlier collision provider until the complete effective
inputs, vegetation/furniture and moving-world leases are qualified.
