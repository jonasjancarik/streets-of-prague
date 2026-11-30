# Native representative source facades

`scripts/rust-prepare-facade-route.mjs` executes the existing source IPR loader,
facade fitting, skyView and complete buildStreetWall offline in Node. It preserves
the original IPR triangle numbers through source splitting. Source and data SHA256,
map reference, tile identity, runtime, route selection and explicit missing mapped
frontages/optional ground layers are recorded. This is a derived data pipeline,
not a JS dependency in the native game. Public map data remains unchanged.

Generate local ignored route data:

```powershell
node scripts/rust-prepare-facade-route.mjs --tile 2_1 --tile 2_2 --point 1,-179 --point -1,-56 --point -1,42 --point -62,40 --point -62,-96 --point -1,-96
```

Defaults: 16MiB geometry budget per tile, 24 source groups, 84m route-point reach.
Closest complete groups are selected; an oversized/omitted/unsupported group keeps
its whole original coarse parent. Split parents are indivisible, including pieces
not packed by the source. Groups retain all 17 primary kinds and auxiliary arrays.

Cache root defaults to `.codex-attachments/cache/facade-route`; native optional
asset reads use `tiles/{i}_{j}.facades.bin`. Copying generated data into a separate
derived-cache root is host-owned. No generated map data is committed.

Binary v1: 64-byte header: `SOPFACA1`, version u32@8, metadata length@12,
group count@16, original IPR triangle count@20, body bytes@24, reserved zero@28,
SHA256(body)@32. Body begins with UTF8 JSON metadata (<=64KiB), zero aligned4.
Each group has 64-byte header: parent count, twelve f32 element counts, twelve
reserved zero bytes; then ascending unique original parent u32s and the twelve
raw LE source Float32 arrays: position, normal, color, facade, sky, detail,
footShade, steps, plateMounts, plaqueMounts, doorPlates, boards. Board vertex ranges
are adjusted only when joining source groups sharing an original parent.

`facade_route::prepare(bytes,index,tile,decoded_ipr)` checks payload and original
IPR SHA, map/build/bounds/reference identity, all offsets/counts, finite typed
source fields, parent disjointness and bounded work/preparation. `apply` accepts
only a pristine Mesh::ipr and swaps after preparation succeeds. Original replaced
parents remain above_only for overhead; all fine primaries are street_only.
Kinds2–4 use separate indexed44+36-byte StoneChunks, all remaining kinds use
existing FlatLit. If material preparation fails, the stone44B streams still draw
through FlatLit. No parent becomes visible before both upload paths are ready.
Auxiliary fixtures are retained CPU inputs but not yet separate native draws.

Limits: encoded64MiB, metadata64KiB, groups4096, original parents1M,
per-group131070 vertices/64MiB scratch/20M work, shared tile256MiB peak,
192MiB retained admission/200M work. Reported prepared retained includes an8x
metadata envelope and actual source/vector capacities. Encoded bytes overlap
preparation but are not retained. CPU owner, normal mesh/chunks, stone chunks and
GPU uploads are separate live-streaming charges; do not count them as one buffer.

Run CPU validation/accounting with `facade_route_check DATA_ROOT CACHE_ROOT TILE`
(all paths absolute because rust.ps1 runs Cargo from rust). The cache has no
whole-material exactness claim. Existing frozen backend precision failures remain
diagnostic; playable visual review is TPV, pedestrian eye and normal overhead.
