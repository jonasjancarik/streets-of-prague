# Immutable Source collider accounting, 2–3 December

## Revised admission, 3 December

The earlier figures below are historical getter-only evidence. The unchanged
two-triangle regression exposed Parry's minimum BVH allocation: its special
one/two-leaf constructor pushes into empty node and parent vectors, whose
pinned Rust minimum capacity is four for these element sizes. Each layer now
preflights the greater of the original variable bound and converted arrays plus
the fixed TriMesh and four node, parent and optional-index entries, followed by
the same 4,096-byte bookkeeping allowance. The construction ceiling stays 64 MiB.

Pinned Parry 0.31.1's leaf getter charges eight bytes per slot, while the actual
`Vec<Option<BvhNodeIndex>>` occupies sixteen. The immutable empty-flags producer
reserves dense triangle keys exactly once through VecMap::reserve_len. There
is no public leaf capacity getter. The separate conservative missing-storage
invoice uses `8 * max(triangle_count, 4)` for that pinned producer. This is a
documented capacity bound, not exact allocator or RSS measurement. Dependency
source and Cargo caches remain unchanged.

The same four tiles add 3,236,000 bytes to the historical getter invoice:
75,785,296 bytes of static shapes, or 75,789,520 with the existing 4,224-byte
primitive reservation. Their real largest-source old/new overlap is 97,925,624
bytes; adding both worst tree banks and current actor primitives forecasts
98,797,944, above 94 MiB. The failed getter-correction receipt stays failed.

Unbacked installs keep the full old/new overlap guard. The common Source-world
replacement can borrow a nonconstructible capability from its checked reserved
Cache publication token. It proves exact old/next tickets and old payload
identity. Native State checks its cache against the actual 96 MiB Scene charge.
Conservative available staging subtracts BOTH live candidate and old payload
bytes from the real held worker permit. Conversion plus the complete 64 MiB
cook envelope must fit that remainder. No future old-destruction credit is
spent. Published Scene shapes still fit the unchanged 94 MiB cap.

The Cache token is prepared first. Scene retains the borrowed backing through
synchronous old-collider removal; Cache then publishes/transfers its payload
charge and destroys the old payload. The borrow prevents dropping, shrinking
or publishing the backing token first. Early next-phase checks borrow the same
typed proof without publishing. Foreign cache, missing Scene charge, stale
owner, insufficient real credit and cancellation preserve old ownership.
Regular non-IR neighbor replacement keeps its optional Scene consumer.
For a cold uncaptured tile, early preflight uses current required demand and
the checked cache ticket/map/digest, since neither old nor next Scene ticket
exists yet. The publisher still creates the real next expectation only at its
final GPU-ready boundary; direct installs still require their existing ticket.

The affected real four-tile case uses an explicitly tighter legal shape limit
at the old/new boundary to prove unbacked refusal and backed success with the
SAME geometry. Abandoning a backed token preserves original handles and the
actual sleeping bin. The test restores 94 MiB before the same Scene's first
real R2 step. No synthetic tree or extra actor is introduced. The tiny case
also passes. Native strict/default checks and the combined live route remain
recorded separately at integration; no GPU or Cargo dependency build ran here.

## Historical getter-only qualification, 2 December

The R18 police route `rust-police-smoke/1796250184646-2020` remains failed.
After genuine Source crime and arrest arrival, its held fixed-step prefix needed
Praha 52_59 beside retained 52_61, 52_62 and 52_60. All required map tiles were
present, with 176,402,988 bytes of cache headroom. The refusal was Scene shape
admission: the three installed tiles, actual tree and primitives were invoiced
at 95,761,424 bytes of the unchanged 98,566,144-byte (94 MiB) limit. The complete
four-tile estimate was 122,634,832 bytes. It was not a download timeout.

The original `48 * vertices + 256 * triangles + 4096 * layers` estimate remains
the conservative cold-construction bound, exposed separately in CookStats. It
is no longer used as the indefinitely retained immutable TriMesh invoice.
Pinned Parry 0.31.1 `TriMesh::total_memory_size` includes the inline shape and
capacities of vertices, indices, optional pseudonormals/topology/components and
BVH nodes, parents, leaf indices and free-node arrays. The BVH optimization
state contains two inline u32 values, with no omitted heap owner. Native Source
static shapes retain empty flags and are never mutated after construction.

The retained invoice uses that getter plus the existing conservative 4,096-byte
per-layer allowance for Collider/Arc/handle/vector and allocation bookkeeping.
A compile assertion checks the principal inline Collider, Arc header and handle
against that allowance. This is logical reservation accounting, not allocator
or RSS measurement, a memory reduction or a performance result. Vertices,
triangles, ordering, flags, transforms, friction and restitution are unchanged.
There is no welding, regional cut, omitted collider or second authority.

| Actual Praha source | Original construction bound | Retained invoice |
| --- | ---: | ---: |
| 52_61 | 32,441,888 B | 19,256,784 B |
| 52_62 | 35,695,568 B | 21,187,704 B |
| 52_60 | 27,294,368 B | 16,179,476 B |
| 52_59 | 26,873,408 B | 15,925,332 B |
| Four sources | 122,305,232 B | 72,549,296 B |

All four sources, a simultaneous replacement of the largest source, both worst
reserved tree banks (863,104 bytes), and the unchanged primitive reservation
(8,704 bytes) total 94,608,808 bytes, below 98,566,144. Scene installation still
charges old/new overlap and fails closed before atomic publication. The 2 MiB
records / 94 MiB shapes / 96 MiB Scene / 768 MiB cache partition is unchanged.

Sealed-source cooking keeps conversion and construction credit separate from
retained Scene capacity. The existing 384 MiB shared worker permit is reused
only if it covers the actual escaping tile pin, converted input and the original
64 MiB construction allowance. A fresh fallback charges that same complete sum.
Its real ownership survives cancellation/stale completion until acknowledgement;
optional work cannot reuse escaping credit. Remaining retained shape headroom
is not passed as a misleading construction-scratch limit. Upgrade failures now
report their exact ticket, live Scene reservation and candidate CookStats.

Focused CPU checks use the already linked immutable dependency graph, with no
Cargo dependency build or GPU run:

- Actual four-tile Source case: every emitted vertex and triangle equals its
  authoritative layer exactly; all four sources install within the retained
  budget. The genuine mapped sleeping bin pins its source. Abandoning a prepared
  replacement preserves old handles, ticket and support; atomic replacement
  removes only that source's old static handles. The same Scene/body then passes
  its first fixed step and contact-batch acknowledgement.
- Sealed construction credit, actual northern boundary, actual western
  conversion/retirement/stale completion, and shared-credit foreign-cache/
  cancellation checks pass. Historical construction-estimate refusals remain
  asserted separately.
- Native Main including test declarations passes strict metadata checks with
  Rapier and the default configuration. A coherent native build and the smallest
  affected actual police continuation remain Root integration qualification.

The old estimates and failed gameplay receipts are preserved. This correction
does not close global-density physics, finite police handoff, or other remaining
playable-port scope.
