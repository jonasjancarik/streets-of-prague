# Bounded source terrain-step index

`ground_subdivision::StepIndex` prepares the original `TerrainStepIndex` segment
set and cell walk with fallible flat buffers. It is a worker mesh-preparation
primitive, not the allocation-free player/world query API or a native tile-ready
receipt. The complete indexed cutter and effective tile producer remain gates.

Segments preserve source insertion order, first orientation, exact endpoint
coordinates and source hypot normals. Deduplication uses the original rounded
endpoint equivalence, including negative half ties and signed-zero keys. A
bounded open-address set replaces allocating tree nodes. Cell entries sort by
cell and original segment ID using a metered in-place heapsort. Queries walk
x then y, each cell's original segment order, source seen/stamp deduplication and
the original inclusive segment-box test. Sorted storage does not change that walk.

Defaults permit 262,144 outline points/segments, four million spatial entries
and four million visited cells per query, under the existing 128 MiB / 100M-work
hard ceilings. Native-domain inputs are finite within +/-1,000,000, with source
segment-length admission at 100,000. Counts are independent ceilings, not a
promise that all maxima fit simultaneously. Lower limits are accepted; larger
limits refuse. Borrowed visible headers and nested input capacities are charged
during construction, along with all prepared/temporary buffers, hash probes,
sorting, copies and old/new growth overlap. The caller must additionally account
for any outer input allocation beyond the supplied slice and its complete job.

Preparation and subsequent query work share one cumulative index counter.
Queries can allocate only a bounded list of IDs. Each result retains the exact
immutable segment/cell owner, so it remains usable after its mutable index or
input tile retires. Outstanding result buffers remain charged atomically until
their last owning result drops, including across threads. Foreign-owner tests
cannot authorize another result. Index/result retained-byte methods are
conservative; a host may deduplicate shared data only by actual owner identity.
The host's own result-container capacities remain its responsibility.

The new index matches all 108 source index records and 324 observed ordered
near queries in the complete cutter fixture. Source segment bits and all result
IDs match exactly. A separate private-state test reproduces source u32 stamp
rollover and seen clearing. Constructor/query capacities, exact byte/work
frontiers, one-unit refusals, malformed input, live-result pressure, foreign
identity and cross-thread retirement pass. The source corpus peaks at 2,944
requested heap bytes; failed staging releases all measured allocation. Strict
world Clippy and shared Wasm compilation pass on the recorded toolchain.

The test-only indexed cutter now uses this bounded index, with exact complete
source jobs. Internal `new_in` and `near_in` entry points additionally accept the
whole preparation budget: borrowed outlines overlap existing buffers during
construction, only the index remains charged afterwards, and query result
capacities stay charged until actual retirement. Prior work/peak and live results
cannot be reset to admit another query. Shared constructor/query exact frontiers
and explicit lost-work/lost-result-charge refusals pass alongside the original
three integration tests.

Composing this index and the bounded arrangement/join/triangulation kernels with
grouping/output, earlier refinement and later conformity/packing is required for
native ground
publication. Whole-job cancellation and effective same-revision source inputs
also belong to that integration; this primitive does not infer those facts.

```text
scripts/rust.ps1 test -p sop-world --test ground_step_index --locked --offline
scripts/rust.ps1 test -p sop-world --lib actual_source_stamp_wrap_clears_seen_before_reusing_one --locked --offline
```
