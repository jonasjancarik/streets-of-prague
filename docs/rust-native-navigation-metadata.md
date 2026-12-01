# Native navigation metadata ownership

Navigation metadata can be prepared independently of rendered World tiles. It
feeds the existing `Navigation.drive` and `Navigation.walk`, using their shared
128 MiB `GraphBudget`. It creates no World, terrain, collision support, GPU
resources, actor population, movement, or RNG state. This is a source graph-input
receipt, not a claim that the corresponding native world is playable.

The source input is the actual modern `tiles/i_j.json`: coordinates and box must
match the retained `MapIndex`, and **both** `drive` and `walk` arrays must be
present. Explicit empty arrays are valid; missing fields are unavailable. The
metadata reader uses the same `roads::Street::graph_edge` converter and graph
admission as the existing full-tile `navigation::Input::prepare`. It preserves
raw edge order and fields; unrelated tile geometry is not decoded. Actual
installed Praha endpoint data is checked against the full-tile path.

## Application handoff

Root owns the bounded corridor selection and IO scheduling. Read-only
`DriveRoute` queries remain side-effect free.

1. `reconcile_metadata(index: Arc<MapIndex>, epoch: u64, wanted: &[TileId])`
   validates the complete set (at most 128 declared, unique tiles) before changing
   ownership. The same index allocation is required for metadata and overlapping
   World receipts. A new map owner requires a new `Navigation`.
2. `next_metadata_work() -> Result<Option<MetadataWork>>` reserves a single work
   slot and 64 MiB staging from that same graph budget. `None` can mean budget
   backpressure; it does not certify readiness. Work exposes `key()`, `tile()`,
   `path()`, `read_limit()` (512 KiB), and `cancel_flag()`.
3. Perform at most one bounded actual file read. Check the shared cancellation
   flag before and after the await. Move the Work into CPU preparation via
   `work.prepare(encoded)`; on IO refusal use `work.fetch_failed(error)`.
   The encoded Vec's capacity must be at most `2 * read_limit + 1024`.
4. `complete_metadata(finished)` validates the private owner/epoch/serial and
   atomically admits the real drive/walk pair. The Finished owns the staging
   charge through input admission/drop. Retain the Copy `work.key()` before moving
   into a worker; joined panic/cancellation uses
   `metadata_worker_failed(key, error)` to acknowledge only that exact job.
5. Pump the next job after completion, independently of redraw cadence. Await
   `metadata_ready()` before treating a route query as an authoritative result
   over the current wanted corridor. It requires every wanted actual receipt
   and no failed preparation; empty demand is ready. `metadata_status()` exposes
   wanted/ready tiles, pending job, cancellation, bounded errors and backpressure.

Cancelled work remains counted until completion or exact-key failure
acknowledgement; it cannot free a slot for overlapping work prematurely. A stale
completion or old panic cannot acknowledge a newer job. A failed tile is parked
for the current demand epoch; there is no automatic failure retry loop. A
changed epoch is an explicit retry boundary. `cancel_metadata()` and owner drop
cancel outstanding work, without erasing its still-owned staging charge.

## World overlap and retirement

There is **one** registered batch pair per actual source tile, with independent
World Ticket and metadata demand owners. World and metadata joining compare the
canonical complete ordered graph inputs (existing SHA-256 fingerprint helper);
neither adds duplicate graph refs. World generations keep their original cache
Ticket validation. Canonical serialization is bounded to 8 MiB data / 16 MiB
staging and is used only during cold receipt installation.

Retiring a World Ticket keeps a demanded metadata receipt, and retiring metadata
demand keeps an actual World owner. Only the last owner releases the pair.
Existing held route/actor edge Arcs continue to charge the same GraphBudget until
their real retirement. Metadata retains the index Arc and graph batches, never
an Arc<World> or cloned World chunks. A source mismatch is an explicit failure,
not an override of a different generation's data or an invented empty receipt.

## Bounds

The lazy metadata/ownership/error tables conservatively reserve 512 KiB from the
same graph budget before wanted-set allocation. One worker reserves 64 MiB,
covering bounded raw read, borrowed-row count pass, decoded Street DTOs, retained
graph inputs (at most 16 MiB), fingerprint scratch, and their overlap through
admission. These are conservative temporary reservations, not extra allowances.
The existing graph limits still bound text, points, edge counts and admission;
budget refusal remains observable backpressure. World installation separately
reserves its cloned-input plus fingerprint staging and retains the queued Ticket
if memory is temporarily busy. Diagnostics allocate only on explicit status
requests. No new per-step graph scans or read-only query side effects are added.

CPU checks cover actual failed-fare endpoint/corridor data, shared World batch
identity across cache generations and device reset, input mismatch/foreign map
refusal, last-owner retirement and retained-edge charges, cancellation, stale
panic acknowledgement, and bounded admission rollback. Live fare completion and
Streaming/Main scheduling are separate integration checks.
