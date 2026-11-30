# Metered source terrain triangulation

The existing Earcut port now uses the same internal `Budget` as adaptive ground
preparation. Its internal `triangulate_in` accepts the caller's cumulative work,
peak and retained bytes. The caller charges its owned input buffers; returned
index capacity stays charged. All scratch drops on success or failure. The old
expanded MVP wrapper uses this kernel with its own eight-million-work envelope;
it does not establish a complete layer budget.

Arena nodes, hole ordering scratch and triangle output grow fallibly, charging
old/new allocation overlap and actual capacities before copying. A bounded stable
merge preserves the source hole comparator and ties without hidden sort scratch.
Validation, ring traversal, sorting, bridge searches, splitting, ear checks and
output writes consume work. Inputs are capped at 65,536 vertices, the node arena
at 262,144 nodes and recursive depth at 128. Logical buffer charges exclude the
allocator's bookkeeping, process RSS and stack bytes; recursion is separately
bounded. This is an internal worker primitive, not a per-frame query API.

The direct reference executes Three187's actual bundled Earcut3.0.2. Its 76 cases
retain all 4,505 vertices and 13,191 ordered indices, including concavity,
opposite windings, large-coordinate translations, multiple holes, repeated
points, a Steiner point, touching holes and stable comparator ties. The fixture
contains 210,064 decoded bytes and pins the actual source SHA256. All output
indices match exactly. The complete recorded terrain cutter's 216 source jobs
also continue to match after the kernel change.

Tests check exact byte/work frontiers, carried prior charges, overlapping retained
outputs, invalid inputs and output limits. An actual allocator trace for the
two-ring case peaks at 1,408 requested heap bytes within its 1,512-byte logical
charge. All five allocation failure sites return `Allocation` and retire every
partial buffer. These numbers describe that fixture, not arbitrary city jobs.

Arrangement and outline joining now have fallible internal boundaries too;
see [terrain cuts](rust-ground-cut.md). Grouping and final indexed output must
still compose all kernels under the same cumulative job budget. This does not admit
the recorded cutter, complete native ground layers or cancellation/publication.

```text
node scripts/rust-reference-ground-triangulation.mjs --check
scripts/rust.ps1 test -p sop-world --lib terrain_cut::earcut --locked --offline
scripts/rust.ps1 test -p sop-world --lib terrain_triangulation_allocations --locked --offline
```
