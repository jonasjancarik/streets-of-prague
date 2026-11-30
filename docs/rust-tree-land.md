# Complete tree land raster preparation

`sop_world::tree_land::prepare` ports the actual `treeInstances` land and young
wood Grid declarations at 1 px/m. Source OPEN=2 covers the entire Canvas, followed
by the exact ordered land classes and PITCH_KINDS, every road group in actual
JavaScript Object.keys order, independent building fills, one combined closed
building stroke at width 2 and one combined wall stroke in FENCE=1. Young woods
retain a separate black/red-255 raster only when the source area is nonempty.
Raw red bytes, including antialiasing intermediate labels, remain unchanged.

The transform retains source f64 `x+ox` and `H-(y+oy)` until Canvas Float32
conversion. It does not derive res1 coordinates from a rounded res2 grid.
`Prepared::raster` borrows both outputs directly through the placement Raster
API; a missing upstream raster cannot be substituted with zero cells.

Preparation validates all consumed world/device coordinates and geometry counts
before Float32 copies. Geometry uses the existing pinned Canvas limits and
bounded 2,048 m Geo domain. Staging capacities, retained land during young-wood
preparation and kernel scratch are charged against 128 MiB; both kernels and
input validation share 100 million work units. Failure discards unpublished work;
no source polygon, wall or cell is removed to satisfy a cap.

`rust-reference-tree-land.mjs` runs the actual unmodified source declarations and
helpers in GPU-disabled Chrome. Its 121 cases include selected real tiles from all
three maps, 43 isolated land/young/unused-class cases and 64 combined synthetic
cases covering all land classes, source order, holes,
thin buildings, wall joins, road groups, fractional dimensions and young woods.
All 1,066,726 land/young bytes match exactly. The independent full tree-instance
fixture contributes 43 cases and 747,606 more exact raster bytes. Its complete
placement arrays and ordered height/room queries are qualified separately.

This corpus found and qualified a source direct-blitter boundary that the first
IR optimization guarded too strictly; see
[path alpha maintenance](rust-canvas-dirty-bounds.md). All prior Canvas byte
corpora remain exact after preserving the source additive/direct distinction.

Input collections must still represent the actual effective tile worker data.
Road groups must preserve the original source object enumeration order: the
existing bounded MVP TileMetadata's sorted roads map is insufficient evidence
for that order. The [road-order helper](rust-road-order.md) now retains original
JSON order; the production worker-input adapter must bind it to the same data.
Raw declared map fixture inputs do not certify landmark/building selection,
upstream land trimming, bridge-room or height readiness. Native tree rendering,
trunk stamping admission and complete movement/camera world activation remain
separate integration gates. These are correctness/resource checks, not timings.
