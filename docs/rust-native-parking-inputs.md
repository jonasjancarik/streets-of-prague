# Cold parking inputs

`TileBytes::build_with_sources` now prepares `PreparedTile.parking` from that
job's actual validated JSON and shared map index. The additive
`TileMetadata::prepare_parking_inputs` method leaves the existing metadata
struct and geometry decoder unchanged. Unsupported/malformed parking inputs
remain an error alongside the usable collision/render tile.

The immutable receipt preserves ordered lots, paid sections, drives, rails and
passages. Optional `lots` distinguishes source fallback to `areas.parking` from
an explicitly empty lot list. Source scalar fractions, geometry and strings are
retained without rounding, sorting, choosing a car class or consuming RNG.
It binds exact decoded JSON SHA-256, tile coordinates/bounds and the actual
immutable `Arc<MapIndex>` owner/revision. A newly cloned equivalent index is a
foreign owner. Receipts cannot be cloned away from cache accounting; a weak
lifetime observation permits checking retirement without retaining payload.

This is cold input readiness only. The receipt always reports missing Land,
Posts, NoParking, NeighborInputs and ShadeReceipt. Source shade callback absence
must eventually be certified separately from unavailable shade data. No car,
city ID, vacancy proof, spawn or placement output is produced.

Parsing reuses existing cold JSON limits (16 MiB, depth64,262,144containers),
existing graph record/point/text bounds and the tile job's256MiB decoded budget.
The conservative16x metadata staging allowance remains; every retained vector
capacity, nested ring/point/string allocation and owner allocation is added to
`cpu_budget_bytes`. Shared map-index storage is accounted map-wide as for World.
Failed work is unpublished; stale jobs and retirement retain the existing cache
contract. There is no per-step parsing, scanning or allocation.

The focused checks decode complete unchanged Újezd2_2 data (15lots,15sections,
6rails), verify identity/schema/resource refusals and fractional/optional fields,
then run the actual cold job and cache retirement path. The next producer still
needs the ordered3x3halo graph/buildings, full final land/trunk cells, stair/aisle
obstacles, bus-stop zones, real lamp/wire posts and the actual height recipe.
`scripts/offline-city.mjs` omits some of those inputs and is not an admission
source. Natural ordinary walk/E mounting remains unimplemented by this slice.
