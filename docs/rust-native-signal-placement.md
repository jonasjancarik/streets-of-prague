# Native Source signal placement

`native_signal_placement.rs` is a CPU placement/phase input owner. Main and the
renderer are separate integration work. It creates no graph, world, road field,
clock, shader, physical pole, knock response, shadow, glow, flare or mirror.

## Host connection

Create `State::new(source: Arc<sop_world::signals::Source>, index:
&Arc<MapIndex>, graph: &DriveGraph)` only for the actual loaded map and shared
Navigation budget. `Source::owns` and `uses_budget` must both pass. Recreate this
owner with a replacement scene/Navigation; graph serials are process-local.

On each actual Navigation revision call `sync_graph(&navigation.drive,
navigation.revision())`. An unchanged revision does nothing. Changed revisions
forget only registered Arcs no longer pointer-equal to `graph.get(id)`, retaining
unchanged heads in Source arrival order, then register new `graph.edges()` in
actual arrival order. Cold Source arrival after graph loading follows the same
path. No private Navigation receipts or parallel graph are needed. Explicit
`register(graph, &[Arc<DriveEdge>])` / `forget(&[Arc<DriveEdge>])` are also available
for a caller already owning those exact receipt events. Forgotten Arcs retire;
registration errors clear staged owners, and sync errors must be reported before
using this picture. The budget identity check is not an invitation to migrate a
State between separate graphs sharing one budget.

Call `update(graph, index, ground, View { eye, radius, now_ms, clock_t }, emit)`
with actual render-space camera eye, actual Source view radius **+10**, monotonic
Source-style wall milliseconds, and shared `Clock.t`. The borrowed callback sees:

```rust,ignore
Placed {
    root: [[f64; 4]; 4], // columns, Source (x,height,-y), actual Y rotation
    phase: sop_core::signals::Light,
    walk: bool,
    key: HeadKey { edge: u64, walk: bool, ordinal: u32 },
}
```

There are no per-lamp offsets in `root`. Source geometry/lens offsets belong to
the signal-head renderer. `HeadKey::render_key()` checks the injective encoding
`edge * 2^17 + walk * 2^16 + ordinal`; nonzero edge, ordinal <=65,535 and checked
u64 arithmetic are required before registration commits. This admits serials
below 2^47; no hashing, wraparound or registry allocation is used. A replacement
scene must retire its prior picture along with this owner.

## Exact source decisions and explicit pending data

- `Signals.add` skips tunnel edges. Pedestrian points/headings/phase are authored
  table values. Car heading comes from **raw** street points offset by
  `width / 2 + .6`, then the new Polyline at `length - stop`; it does not reuse
  the AI lane path. Surveyed car pole points stay authoritative.
- Unsurveyed fallback uses the actual Source right-normal, .5m carriageway
  samples, 16m scan limit and 4m gap rule. `Ground::road_at(None)` leaves the
  head pending; no unknown query becomes pavement. Geometry is prepared once
  per edge, while missing road retries use retained scalar inputs. The currently
  mapped 19 car heads are surveyed, so that fallback is not invented for them.
- Bridge roots use `Ground::height`; other roots use `terrain_height`. Actual
  `ready` and finite height are required. Missing, retired or changed cached
  support suppresses that root until requalified; never height zero, clamping or
  an outside-map floor. Other ready heads can remain visible.
- Source rectangular gather is centred at `(eye.x, -eye.z)` with
  `R = radius * 1.25 + 40`, strict bounds, cars then walks, maximum800 heads.
  The original <25m / radius / 3000ms cache decisions are preserved. Missing
  road/height retries and changed graph receipts invalidate the native picture.
  Pending unknown positions mean only a partial ready picture is claimed.
- Every admitted phase uses actual `Catalogue::light(junction, phase, Clock.t)`.
  A pedestrian goes on Green directly; there is no second phase inversion.
  Shared physical pole ownership is not ported: the renderer duplicates the
  visual pole per head exactly as Source gather does.

## Bounds and focused evidence

Cold preparation allows <=32,768 signalled edge records, <=65,536 heads,
<=16,384 points in any offset preparation and <=1,000,000 charged input/scan work
per registration/update. Registration copies only bounded scalar head records
plus actual Arc owners, never raw street geometry. Offset/Polyline scratch is
temporary and bounded by the per-edge point cap (under1MiB logical scratch for
the current Vec growth strategy); retained head staging overlaps the active
buffer during atomic registration. Near and output buffers each reserve800.

`retained_bytes()` reports actual Vec capacities plus conservative128bytes per
possible BTree record and inline State, capped32MiB. Those local buffers are
separate from the existing graph-budget allocations: they are **not** falsely
charged through the private core reservation API, and the shared Source/edge
payloads are not counted twice. Steady update/callback work creates no buffers,
bindings, JSON, files or Arc clones. Preparation can allocate only on cold
construction/graph changes; native resource refusal remains explicit.

Two CPU carrier checks pass, including the three genuine first-junction poles
from existing `signals.json.gz`, exact actual `Signals.add` heading/position and
THREE root-matrix probe, real Arc retirement/reload identities, zero allocations
over repeated cached updates, missing-road/height and changed support, bridge
height choice, tunnels, checked keys and pedestrian phase. Fault-injected data
is labelled as such; reference constant height7 is not a Prague survey claim.
The small literal Source probe is retained in lane evidence, not a new corpus.

```powershell
./scripts/rust.ps1 test -p sop-native --test native_signal_placement --locked --offline
./scripts/rust.ps1 clippy -p sop-native --test native_signal_placement --locked --offline -- -D warnings
```

No Main/renderer/device/scene run was performed. The next observable acceptance
is actual mapped car/pedestrian heads at qualified street heights and real
phases, inspected in pedestrian/TPV and overview views by the integration owner.
