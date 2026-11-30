# Source trunk raster ownership

`sop-world/src/tree_trunks.rs` prepares the source worker's `stampTrunks` result
from its actual Float32 tree matrices, kind counts, existing raw collision cells,
loose-cell owners and a qualified ground provider. It produces fresh unpublished
cells, loose owners, the worker's Float32 breakable-tree records and borrowed
immutable core `Trunk` identities. Failed preparation leaves inputs unchanged and
releases unpublished identity leases.

The original distinctions remain: only a previously clear cell retains a single
trunk identity; another trunk, wall or fixture removes that exemption. Breakable
owners append in source order, fixed trunks clear loose ownership, and shrubs,
young/small broadleaf trees, conifers and large trees retain their exact source
thresholds. Ground is queried only for breakable trees, before their cells are
stamped. No unavailable height is replaced with zero.

Preparation caps are 16 Mi cells, 65,536 trees, 50 million raster loop visits and
128 MiB of conservative map-node/vector capacity accounting, including overlapping
preparation maps and shape scratch. Limits may be tightened. Caller-owned inputs,
allocator overhead/RSS and separately leased core Trunk objects are distinct.
Identity bytes/points stay charged to the shared GraphBudget until their last
alias drops, including retired tiles retained by a car. Equal shapes from a new
build receive distinct identities. Prepared lookups borrow existing objects.

`node scripts/rust-reference-tree-trunks.mjs` extracts the unmodified source
stamper. Its 189 grids cover kind thresholds, three-dimensional Float32 matrix
columns, clipping, overlapping trees, blocked/loose cells and noninteger origins.
All cells, owner lists, Float32 breakable records, 1,473 ordered height queries
and the identities/shapes of 2,843 surviving owned cells match the source.
Twenty thousand prepared identity/shape lookups allocate and free nothing.
The [pinned V8 arithmetic](../rust/third_party/v8/README.md) keeps two- and
three-argument Math.hypot operation order rather than chaining Rust hypot calls.

This preparer does not generate tree placements, stamp furniture, handle fallen
tree mutations, establish cross-tile leases or admit a partial native collision
provider. Complete base-grid readiness and integrated movement remain open.
