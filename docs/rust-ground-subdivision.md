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

`prepare_bent` now additionally composes the original bend/road refinement
components with that same subdivision budget. Endpoint sides and height triplets
are cached per vertex; the first oriented query of each undirected edge determines
its cached decision, as in the source. Samples occur at 1/2, 1/4 and 3/4 in order,
with strict 0.03 m tests over terrain, street depth and on-street depth. Road-box
refinement retains its 2 m threshold, overlap checks and source short circuit.
Absent side lookup delivers false; present lookup preserves numeric zero, water
label one and other u8 labels. Source NaN/Infinity arithmetic remains numeric.

The independent observer executes the actual `bender`, `refineRoad` and `subdivide`
functions in isolation. All 220 cases match 13,852 vertices, 100,374 indices and
45,819 ordered side/height-triplet calls exactly, including signed-zero query
coordinates, the source 2/8 and 4/8 fine/flat settings, quarter-only bends and both
adjacent f64 values around the strict tolerance. The source and quality file
hashes are recorded; the decoded fixture occupies 4,486,136 bytes.

Vertex caches, persistent edge decisions, midpoint maps, box scans and all kernel
buffers share one budget. The scoped maximum requested heap is 76,288 bytes and
charged work 46,404 for this corpus. Exact replay, one-unit refusal and first/late
provider failures release all staging. Provider-owned effective height/kerb data
and query work still need a complete host admission. Step-crossing refinement
must precede the bend callback in its original short-circuit order where enabled;
cuts, raster-road refinement, conformity and final draping remain separate gates.
This component composition does not certify a complete native ground layer.

The complete step/raster/road/bend subdivision predicates are now additionally
qualified together under the same kernel budget; see
[combined refinement](rust-ground-refinement.md). Arrangement cuts, final
draping and complete native layer publication remain gates.

```text
node scripts/rust-reference-ground-subdivision.mjs --check
scripts/rust.ps1 test -p sop-world --test ground_subdivision --locked --offline
node scripts/rust-reference-ground-bending.mjs --check
scripts/rust.ps1 test -p sop-world --test ground_bending --locked --offline
```
