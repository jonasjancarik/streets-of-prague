# Native route metadata interest

`native_route_interest::Planner` prepares a metadata-only corridor for a real
`Interest { epoch, from, goal }`. Root supplies the actual map's immutable
`Coverage` and the real mission endpoint coordinates. This leaf neither loads
tiles nor changes collision/render demand, vehicle motion, a route or a mission.
It is a prerequisite for the actual Praha delivery whose pickup succeeded but
whose navigation graph receipts ended at render residency.

`Planner::new()`, `reconcile(&Coverage, Option<Interest>)`, `tiles()`, `epoch()`
and `status()` are the whole host ABI. `reconcile` returns true exactly when the
ordered published tile slice changes. An accepted new epoch is available through
`epoch()` even if the tile slice stays identical. `None` clears the interest.
Root must replace the planner when replacing the map: a planner belongs to one
immutable Coverage, constructed from the already validated map index.

On a new `(epoch, from tile, goal tile)` key, both actual endpoints must belong to
available Coverage. The actual segment is sampled at no more than 125 m intervals,
including both endpoints (one sample for a zero-length segment). Each sample must
also belong to Coverage. `Coverage::around(point, 500m)` supplies the actual
available tiles in its existing stable Source order; the first occurrence of an
ID wins across successive samples. For the existing 250 m maps this includes the
ordinary 200 m endpoint candidates plus a modest corridor around the segment. It
does not prove a drivable connection or guarantee that 500 m covers every detour.

The entire output is refused if it would exceed 128 unique tiles, 1,025 samples
(128 km of straight segment), or the existing nearby-query guard. Nonfinite,
outside and sampled missing-tile cases are typed refusals. A refusal clears the
published slice and epoch: Root must cancel its old metadata interest and expose
the unavailable reason rather than using a partial or stale route. A failed key
is retained only to avoid repeating the same cold work each frame. `None` or a
changed key permits another attempt.

Wanted and staging storage are fixed 128-entry arrays. Existing `NearbyTiles`
scratch is allocated once at construction with capacity 128. There is no growing
history, graph/tile lease or file I/O. Queries enumerate at most 25 cells on the
actual 250 m maps; membership uses Coverage's indexed set. Dedup work compares at
most 128 IDs per query entry. Constructor allocation follows the existing
`NearbyTiles` allocator/OOM policy; this is not a recoverable-OOM claim.
`status.cpu_bytes` counts the complete inline owner and actual scratch capacity.
The unchanged key path validates and looks up the two endpoints only; it performs
no nearby query, tile scan, buffer copy or allocation. Subtile movement deliberately
retains the last accepted corridor until an endpoint crosses a tile boundary.

Root owns Main/navigation/streaming installation, metadata receipt lifetime and
the next ordinary full-Praha fare run. No gameplay or GPU qualification is implied
by this CPU leaf.

Focused CPU checks:

```powershell
$env:SOP_ROUTE_INDEX = "$PWD/public/data/praha_now/index.json"
cargo test --manifest-path rust/Cargo.toml -p sop-native --test native_route_interest --locked --offline -- --include-ignored --nocapture
cargo clippy --manifest-path rust/Cargo.toml -p sop-native --test native_route_interest --locked --offline -- -D warnings
```

The carrier covers complete/stable corridor membership, both 200 m endpoint sets,
zero-length and missing-middle cases, overflow without stale publication, reset,
epoch changes and 600 unchanged-key calls with zero allocations/queries. The one
real-data probe uses the actual Source named Vyšehrad→Letná coordinates projected
by the real Praha index, including its endpoint candidates. It loads no ground,
navigation graph, renderer, game or network resource.

The focused run on the read-only `praha_now` index
(`72930072310bf5abf64e0d103c6220e07510b0f34168966f73287c5b1153a1be`)
passes all five checks, including the real corridor. Its projected endpoints are
`[-3264.916322547959, 596.0781283935568]` and
`[-2904.9564909178066, 4210.866940459093]`: 98 tiles, 31 samples/queries and
4,200 retained bytes. The first test run rejected the synthetic fixture's missing
third tile-index value; the valid three-value fixture passes without a planner
change. Both logs remain local lane evidence, not a gameplay/FPS receipt.
Strict component Clippy (`-D warnings`), formatting and staged whitespace checks
also pass. No Main, navigation, streaming, Core or GPU changes accompany this leaf.
