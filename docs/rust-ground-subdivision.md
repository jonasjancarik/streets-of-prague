# Source ground subdivision

`ground_subdivision::prepare` implements `ground.ts::subdivide` over owned,
unpublished render positions, triangle indices and optional per-vertex values.
It preserves all edge decisions before midpoint creation, shared undirected
midpoints, source triangle order, y=0 for new midpoints, extra interpolation and
the original twelve-pass cutoff. Length tests short circuit the optional fallible
refinement callback in the exact source order. Certified nonfinite extra values
remain numeric for later geometry admission.

An independent oracle extracts and executes the original TypeScript function.
All 113 cases match 10,334 output vertices, 1,624,452 indices and 56,296 ordered
refinement calls, including f64 bits, signed zero, shared/reversed edges,
nonfinite extra values and the twelve-pass source return. It does not replace
the source cutoff with a final edge-length error or remove degenerate triangles.
The fixture records the source hash and occupies 9,681,439 decoded bytes.

One 128 MiB / 100 million work budget covers all twelve passes, complete input
capacities, both live index generations, geometric buffer growth and the
midpoint lookup table. New and old allocations overlap in accounting during
growth. Every hash probe, rehash scan, copied element and output element is
metered. Explicit caps are 1,048,576 vertices and 6,291,456 indices. Allocation
and provider failures discard unpublished staging; they do not become an empty
ready mesh. The source numeric midpoint key is exact within this vertex domain.

Across every oracle case, scoped requested heap stays below its declared logical
buffer peak and returns to zero after drop. The largest observed peak is
33,816,576 bytes and maximum charged work is 7,978,720. Exact work/byte replay,
one-unit refusal, late failure, malformed shapes and provider refusal pass.
Fixed scalar stack workspace, caller-owned refinement data and process/allocator
reservation are separate from that logical buffer accounting.

This is the subdivision primitive. Source bend caching, road/raster refinement,
step cuts, edge conformity and the complete effective ground-layer builder must
be composed and qualified before native adaptive ground can be enabled. The old
native draping path is unchanged; these checks establish correctness/resource
admission, not a triangle-count or performance improvement in the running game.

```text
node scripts/rust-reference-ground-subdivision.mjs --check
scripts/rust.ps1 test -p sop-world --test ground_subdivision --locked --offline
```
