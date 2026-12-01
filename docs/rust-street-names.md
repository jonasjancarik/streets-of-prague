# Source street names for pedestrian contacts

`sop_core::street_names::StreetNames<'a>::prepare(&GraphBudget, ordered, Limits)`
borrows actual `RawStreetEdge` names and points. The caller must supply complete
drive then walk graph raw records in actual insertion order and pin those graphs
through the synchronous foot-plan call. Equal ids are not identity: deduplication
uses reference identity, preserving the first occurrence. Unnamed records are
seen/deduplicated but contribute no segments, exactly as Source.

The immutable index implements `network.ts` StreetNames: 20 m cells sampled with
`ceil(hypot(dx,dy)/20)+1` and inclusive `k=0..n`, in the original arithmetic order.
For a finite straight segment each sampled coordinate is monotone, so a cell can
only repeat consecutively; removing consecutive duplicate cells equals Source's
ordered Set. Cell entries retain original segment order. `at(x,y,max_d)` visits
the ordered nine cells (i outer, j inner), computes actual Source segment distance
plus four for footway/steps, and replaces only on strict improvement. A 35 m
request still visits those nine cells; this is not a generic nearest-road search.

`at` returns a borrowed `Option<&str>` only after complete evaluation. Invalid,
missing admission and resource-limit outcomes are errors, never fabricated no
name. There is no add/remove lifecycle, graph copy, I/O or frame owner. Build the
snapshot only while creating an actual foot-contact plan; discard it afterwards.
The caller's actual missing-edge/ground checks remain separate prerequisites.

Default hard limits: 250,000 input references (including duplicates), 1,000,000
segments, 2,000,000 cell entries, 96 MiB of owned buffers including cold overlap,
256,000,000 build-work units, 2,000,256 query-work units and finite coordinates
within ±10 million metres. Callers may reduce, never widen, those limits. Query
radius must be finite/nonnegative. Refusals publish no partial index.

The shared GraphBudget reserves a cold input buffer of `edges*sizeof(Input)`
(4,000,000 bytes at default limits on current 64-bit native), then actual exact
segment/entry capacities before allocation. Both coexist under the byte limit;
the scratch buffer and its reservation retire before return. Retained capacity
is `segments*sizeof(Segment)+cell_entries*sizeof(Entry)` (40/16 bytes on current
64-bit native); borrowed strings/points stay charged to their existing owners.
`retained_bytes()` and `stats()` expose actual retained bytes/counts. In-place
heapsorts charge comparisons/swaps before work and allocate no hidden hash table
or sorting scratch. Sampling, scans, dedup and query work are also charged.
Queries use only binary cell lookup and bounded scans, with no allocation.

`node scripts/rust-reference-street-names.mjs` executes the real Source class.
The small committed fixture covers rank/strict boundaries, first ties, nine-cell
order, repeated references versus same-id distinct objects, negative/diagonal/
degenerate samples and the actual Újezd 2_1 drive-then-walk inputs. Twenty queries
and exact segment/cell-entry counts are checked. Budget/failure tests also prove
retirement and distinguish query exhaustion from genuine None. This qualifies
the shared name lookup only, not native world coverage or a complete handoff.
