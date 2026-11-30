# Furniture and sign-post collision ownership

`sop_world::solid_stamp` ports the complete source land worker stamping loop
before `stampTrunks`. It accepts the actual ordered solid list, the shared res2
Geo and complete base-grid bytes. It retains source rotation/coordinate order,
the .15 footprint expansion, source hypot arithmetic and the j-then-i scan.

The result owns fresh cells, each loose cell's original value and ordered owners,
and the source Map insertion order after fixed-owner deletions. Shared overlaps
do not invent exemptions: a fixed piece or existing wall permanently removes
loose ownership for that cell. Even source `owners.includes` checking the original
cell value as well as owner IDs is retained. The separate order vector prevents
a sorted native lookup map from silently changing source enumeration.

The admitted domain is the bounded 2,048 m Geo, at most 16 Mi cells and 65,536
solids, finite coordinates/angles within 1e6, source half extents 0..2 m, and fixed
owner -1 or tile-local owners below TREE_OWNER. Current source furniture half
extents are at most .95 m; actual sign posts use .06 m. This is not a generic
arbitrary-footprint or externally supplied-identity admission.

Default caps remain 128 MiB and 50 million checked work units. Output copy and fixed
initialization, candidate visits, owner scans and final order filtering are
charged. The fixed bitmap, cell/order/owner vector capacities, conservative map
node allowance and growing-vector overlap are charged together. The map allowance
also retains an empty root after all loose owners are deleted. Failures discard
unpublished preparation and leave the borrowed base grid unchanged.

`rust-reference-solid-stamp.mjs` extracts the actual source solid-list builder,
loose/fixed declarations and complete stamping loop; it does not reproduce them
in the exporter. All 178 cases / 144,896 cells / 5,681 loose entries match exactly,
including actual source kinds, flat exclusions, post ownership, fixed overlaps,
duplicates, owner 0, original closed-courtyard values and nearby threshold floats.
Source Map order and every owner array are compared without sorting.

Scoped allocator tests exercise success and failure across small byte caps,
verify actual retained/peak allocations fit the admitted allowance and verify
zero leaked owned bytes after drop. Strict Clippy and Wasm compilation are
separate checks; no GPU or native performance result is implied.

Actual furniture/sign placement and effective worker inputs remain required.
The output can feed the existing source trunk stamper, but neither helper by
itself activates the complete live movement world, fallen-object mutations or
the source FollowCamera.
