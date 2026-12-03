# R1 next boundary: genuine Újezd 2_2 bridge source

This is the first cold producer checkpoint for the ordinary northbound
2_1→2_2 crossing at y=-56.12, then return. It does **not** make 2_2 physics-ready
or qualify that drive. Root owns actual game/device runs; none occurred here.

**3 December correction:** actual Praha53_59 exposed an overly strict capture
gate. Source `ground.ts` uses terrain T where a loaded declared level sample is
NaN. Capture now follows that same geometry producer, including the Source
tile-edge sampler for T; raw level/support queries and missing/corrupt input
validation remain strict. Actual whole53_59 capture passes9 layers/93,495
triangles in a13,433,650B packet. Earlier attempts below remain historical.

Actual 2_2 has no TIN, but has one declared bridge level +1 with three polygons,
an authenticated 322 B level-height file, eight surveyed flights and nineteen
terraces. The roads.bridge polygons cannot be relabelled as level-zero solid
roads. Source groundLayers keeps lower ground separate from actual bridge slab
and deck layers. Cosmetic deck paint remains a separate presentation gap; no
H+.12 support or missing floor is invented to satisfy readiness.

`bridges::slab_with_source` and `World::bridge_mesh_with_source` expose actual
f64 source faces before Float32 upload, including the same winding decision for
fascia, parapets, balusters and rails. Coordinates are map [east, north, height
relative to reference]; World supplies the actual declared level and level-height
wrapper, including Source's explicit T fallback for NaN samples of a genuine
loaded declared level. Missing required level inputs still refuse. Plain default
rendering retains its existing sampler and geometry/material/role ranges.
The requested source path retains one bounded extra f64 drape-point vector;
default draping keeps its old allocations/math. Callback errors stop preparation.

Actual 2_2 CPU results:

| Bridge-only quantity | Result |
| --- | ---: |
| Deck / wall and rail triangles | 2,747 / 8,188 |
| Vertices / authored degenerates retained | 32,805 / 608 |
| Partial IR retained / growth peak | 1,050,816 / 1,296,576 B |
| Prospective existing cook shape reservation | 4,382,192 B |
| Converted inputs | 918,540 B |
| Home shape + bridge-only shape | 37,595,664 B |

These are a **lower bound**, not the complete 2_2 cook or a new Scene admission.
Ground, road, kerb, steps, stairs, buildings and barriers still need their real
complete captured producers. The unchanged 64 MiB Scene, 32 MiB IR,
262,144-vertex input, 384 MiB worker and 96 MiB retained-tile limits still apply.
The diagnostic `Collector::observed_stats` cannot seal or install anything;
`finish` on this partial capture correctly refuses MissingTerrain. The ordinary
`build_r1` producer gate remains closed for structured tiles in this checkpoint.

The focused checks reuse the existing source bridge cases and verify exact
default-versus-observed upload bytes, face positions/axes/winding, complete face
counts and unchanged ranges. They also cover cancellation/refusal and missing
height. The actual 2_2 case uses original native level data and confirms all
10,935 bridge triangles while retaining the partial-world readiness refusal.
No numerical/pixel corpus or solver tuning was added.

Pinned original inputs (Újezd built 2026-11-25):

| Input | SHA256 |
| --- | --- |
| index.json |d908d74d9ab9bdc0ca6be5816a6d41bd8235d0b3992f0fb0087ff4ce7edf7052|
| tiles/2_2.json |cb71ddd0922872b2de9b33c6f55fca3259cfc76a1657fca29c98e197b6821517|
| tiles/2_2.height.bin.gz |e4c7d7398815a3fc494e1c05038c5645ca40c823f2d94337f11e037df1e96aa5|
| tiles/2_2.levels.bin.gz |7f6b17a59e6a115f1bef841b468cbd02f140c74fe2bf48d480ecb638e317c6b5|
| tiles/2_2.ipr.bin.gz |2449b5cd4c3d00ef25896b32c81de0b1fae54974c46003e8c0cf3cd1cf3c370c|

Next in the same lane: complete actual ground/level/kerb capture and measure the
whole 2_2 under current caps; then held atomic resident-source upgrades and
retirement of unneeded collider chunks. Old World/chunk owners stay charged
until replacement is ready; required unsealed support holds before the 8 m
footprint. Home sleeping-bin support remains pinned. TIN/full Praha is subsequent
required work, not an alternative flat-terrain path.

## Whole-tile producer attempt and retained refusal

The next source-only attempt accepts authenticated, non-TIN Bridge level inputs
and captures the deck, fascia and rails at their actual declared positive level.
Tunnel producers remain unsupported. Missing, unexpected, oversized or malformed
level bytes refuse before decoding/cooking. Aggregate level samples are bounded
to 65,536, at most sixteen real levels; this means at most 512 KiB grid values
plus 4 MiB of half-metre masks. The decoded byte buffer is at most 128 KiB and is
actually dropped before geometry capture. These fit inside the existing 48 MiB
input/metadata and 32 MiB clipping/raster categories; no worker allowance changes.

The lower Source kerb recipe includes the real bridge inputs. `roads.bridge`
remains lower visual-shadow metadata, excluded from level-zero road solids and
terrain subtraction. The actual level slab is the bridge's collision surface;
cosmetic `H+.12` deck paint is not fabricated as support. The default unrequested
builder still has its original geometry, fallback and render roles.

The first whole-tile attempt reached the existing 100M clip-work limit while
rebuilding later-road/kerb/stair footprint indices at pavement-asphalt polygon26
(prior work 98,876,142). Conservative AABB exclusion now avoids constructing
unrelated footprints for each actual input component. Bounds include touching
and the existing 1e-7 clipping tolerance, and all scan work stays charged. The
actual three asphalt-pavement input cases retain exactly the same 6,133 f64
output faces, heights, winding and sequence as the full contributor-mask
reference, removing 2,509,992 irrelevant counted operations in those cases.
This is a cold work diagnostic, not an FPS result.

The next genuine refusal is **geometry count**, during an actual fence/barrier:

| State at refusal | Result |
| --- | ---: |
| Captured layers | 6 |
| Vertices / faces | 262,143 / 87,381 |
| IR retained / growth peak | 10,517,952 / 11,102,400 B |
| Collector work | 658,254 |

The next triangle would exceed the unchanged 262,144-vertex input cap. The
bridge has not yet been appended at this point. No partial tile/receipt/collider
is published and 2_2 remains unavailable to R1. This is not a successful whole
2_2 cook or a crossing qualification. Home 2_1 still produces exactly its prior
248,886 vertices, 82,962 faces, 11,200,704 B IR and 20,088,068 B CPU tile.

Checks: 77 existing/new World unit checks pass (two existing optional local
asset checks remain ignored), native all-target Clippy with `rapier-physics`
passes, and app/render Wasm check passes. The partial bridge-only MissingTerrain
regression remains. No game, GPU, performance or additional numerical corpus ran.

Next representation decision is required before neighbor upgrade: preserve every
source face while exact-indexing repeated source vertices and sequencing normal
chunk partition, inside the same IR/worker/tile/Scene caps. Until that is agreed
and measured, the typed refusal is the result; no geometry is omitted to pass.
## Exact indexed storage and complete CPU cook

The approved storage follow-on addresses that refusal without removing source
faces. `Collector::with_indexed_vertices` shares only bit-identical f64 positions
within the SAME provenance/level/role layer. Signed zero, one-ULP differences,
seams between layers, winding and authored degenerate triangles remain distinct.
The 262,144 vertex unit now means **unique indexed positions**, whereas the old
limit counted unindexed corners. This is an explicit representation/admission
change, not a claim that the old count gate passed. The old refusal above and
its checked commit remain historical evidence. Triangle cap 262,144, processed
corner bound 786,432, source work 32M and all byte limits remain. A fixed 4 MiB
lookup is charged inside the32 MiB source budget, included in peak, and actually
dropped before the sealed receipt. Stats now expose the storage mode and raw
processed corners (their extra 16 B also explains the diagnostic header change).

Completed captured ground components use existing full-attribute Chunk indexing,
including exact signed-zero bits, then release their raw Mesh. The default
`chunks::partition` keeps its historical zero normalization. Only the private
captured builder returns `(World, IprSpan, RenderParts)`: `World.mesh` there is
remaining structures/IPR scratch, not a complete display world. Its ONLY caller,
TileJob, charges the staged parts through authenticated fine-IPR replacement and
finishes all parts plus remaining scratch into ONE immutable final ChunkArc.
All public/default World builders still return their complete original Mesh.
The native cooker never reads that Mesh; it consumes only the sealed source IR.
Prepared triangle counters, source support, roles, materials, UVs and sidedness
are preserved; no captured consumer can ignore a hidden partial-ground result.

The first component partitions run after actual f64 clip/coverage/kerb-line
scratch and its index are dropped. Their128 MiB transient bound reuses the two
released32 MiB categories beside the original 64 MiB publication category:
48 MiB input/metadata +64 MiB IR/growth +32 MiB stairs +64 MiB other Mesh owners
+128 MiB publication =336 MiB. Conservative640 B/rawcorner plus existing staged
payload and chunk-record growth is checked before allocation. Final partition
subtracts all live World/IR/index/encoded/metadata/facade/typed owners from the
SAME 384 MiB worker permit. Retained normal parts remain bounded64 MiB, final tile
96 MiB, Scene64 MiB including records, cache768 MiB, jobs2 and GPU512 MiB unchanged.
These are logical buffers/reservations, not opaque backend heap or RSS claims.

| Actual CPU result | Home 2_1 | Neighbor 2_2 |
| --- | ---: | ---: |
| Source layers | 7 | 9 |
| Unique indexed positions | 65,855 | 76,909 |
| Processed corners / triangles | 248,886 /82,962 | 314,625 /104,875 |
| Authored degenerates | 16 | 629 |
| Retained IR / peak including lookup | 3,827,920 /8,071,376 B | 4,184,272 /8,476,880 B |
| Actual CPU tile, no fine cache | 12,826,164 B | 16,098,661 B |
| Normal chunks: one-partition reference → component path | 106→106 | 109→109 |
| Cook shape reservation | 24,427,984 B | 30,576,496 B |

Both actual cooked tiles install together at 55,004,480 B shapes, below 63 MiB,
leaving the existing 1 MiB owner-record allowance within 64 MiB. A real CPU step
retains Home bin support and permits retiring the unneeded neighbor collider
without evicting its still-owned World. This is not streamed crossing proof.
Neighbor normal GPU payload is 5,702,060 B; no actual device/draw/performance run
occurred. Chunk counts have zero delta; visibility-dependent draw counts are for
Root's later real scenario.

Tests observe every actual source triangle BEFORE lookup, then require exact
expanded layer coordinates and source sequence AFTER indexing. Every captured
render component is likewise checked against its expanded chunks for all 11
attribute words, policy/role/material/sidedness, winding, duplicates and gaps.
Actual 2_2 declared-level deck samples and lower kerb support agree; ordinary
unrequested geometry remains on its original path. Focused negative cases cover
signed zero, adjacent f64 values, separate layers, processing/triangle limits and
poisoned refusal. Existing source fixtures are reused, with no new pixel corpus.

The genuine compact 15-parent cache still passes with identical physical faces
and support: final tile 56,983,934 B, normal GPU 4,217,356 B, typed GPU 18,138,296 B,
all 77,618 primary facade triangles retained. This changes storage costs; it does
not retroactively change the historical 106,586,526 B directed-cache refusal or
qualify more fine content. Atomic resident-neighbor upgrade, source-owner pin
transfer and an ordinary 2_1→2_2 crossing remain the next integration checkpoint.
TIN/full Praha, tunnels, driving migration and full R1 remain open.
Fine-IPR visual output retains its separate existing 3,000,000-normal-vertex
plan cap and phase preflight; it never enters collider triangle statistics.
Follow-on checks: 79 World unit checks pass (two existing optional local checks
remain ignored), the genuine compact-cache check passes explicitly, real
Home+neighbor cook/install/retirement passes, strict native all-target Clippy
with rapier-physics passes, and app/render Wasm check passes. None is a live
crossing, visual, GPU-recovery or performance acceptance for the new storage.
