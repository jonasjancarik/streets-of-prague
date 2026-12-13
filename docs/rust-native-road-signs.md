# Native standing traffic signs

The Native Source path now consumes genuine traffic-sign, paid-parking and
ordered direction inputs. The existing sign decoder, catalogue, parking-neighbor
query, post placement, primitive geometry and wall-mount rules produce one
same-ticket receipt. Requested missing inputs or changed source identities refuse;
there is no placeholder icon, missing-neighbor fallback or second car mover.

The original assets contain Ujezd 44 names / 2,523 points / 23 directions,
Centrum 61 / 9,790 / 89 and Praha 100 / 69,812 / 960. The authenticated art bank
contains 396 images: original traffic base/emissive pairs plus complete direction
recipes. It retains all actual parking names, original catalogue append order,
cutoff and column count. Checked live-name UV indirection uses the genuine art.
The 23 Ujezd directions lie outside its actual 25-tile city domain, so empty tiles
do not acquire invented direction signs.

`rust-generate-road-signs.mjs` runs original Source Canvas drawing functions in a
blank sandboxed Chrome process with GPU and software rasterizer disabled, without
loading the game or network. Source declarations and actual map/index/raw-input
hashes authenticate the generated 5,636,042-byte pixel bank and 25,368-byte metadata
bank. The reader checks encoded hashes, image ranges/dimensions, gzip completion,
pixel hashes and cancellation before publication. This does not claim identical
font antialiasing for every live catalogue permutation.

All standing meshes draw independently of local physical capacity. The existing
32-prop union selects genuine post groups and fixed gantry legs, preserving every
selected/retained/support obligation or refusing the complete union. There is no
R1 duplicate. Normal posts use Source 25/60 kg, 3.5/4.5 fixing thresholds and
.06/.12 give; fixed gantries never detach or issue fall callbacks. Same-body
Rapier readback drives the same rendered vertices in main, reflected and sun-shadow
passes. The actual effective chassis mass participates in the launch response.
No physical pose is copied into a second simulation.

The original solid stamp supplies current walk cells and immutable pristine
parking cells. A genuine consumed fixing event releases only its group's cells;
base buildings and overlapping live owners remain blocked. Live parking witnesses
include the sign revision. Fresh candidate parking must use the original stamp,
not an older scene's down bits. Semantic scene reset restores standing state;
GPU recovery retains the CPU owner and body state. Post audio uses the existing
crash stream at Source speed/mass, with no new clock or gameplay RNG draw.

Native initial seed, paid streaming workers and R1 replacement requests all carry
the same source request. Publication checks map/tile/JSON/IPR/graph/catalogue and
GPU owner identities. Complete page, atlas and selected-body uploads are acknowledged
before atomic publication. Incomplete work retains the previous presentation and
reports actual readiness instead of exposing a partial frame. `traffic_signs`
status and draw counters expose requested pages, source counts, selected bodies,
current resource credit and refusal details.

The Source atlas pair costs 25,165,800 GPU bytes for Ujezd/Centrum and 34,253,432
for Praha, including every mip. Conservative old + candidate + queued upload
bounds are 75,497,400 and 102,760,296 bytes respectively, before actual geometry
and direction images. Same-cache GPU loans fund candidate/upload overlap before
allocation; no global or tile cap changes. Cold page work is bounded at 128 MiB,
with exact geometry/table terms admitted before allocation. The renderer's typed
128 KiB coordinator ceiling and Native page/descriptor credits cover logical CPU
owners; opaque backend RSS and whole-renderer fit remain separate qualification.
Each admitted prop prepays 2,048 shape bytes. The measured typed sign tables are
25,456 record bytes and 90,992 construction bytes; each fixed descriptor is 328
bytes before its exact selected vertex/leg backing. Scene inline storage is
205,280 bytes in this checked graph and is included once by the existing invoice. The Scene remains 144 MiB / 19 MiB records / 125 MiB
shapes. A local union refusal is not a global density bound.

Focused checks compile production World/App/Render/shared Physics and Native
feature/default declarations, plus affected unit/external test declarations. The
Home World ownership, same-body Scene, fixed gantry, union limit and shader
checks passed together in R426.
`rust-route-smoke.mjs --standing-signs-check --seed-profile=<actual Home Foot seed>`
extends the ordinary route with an authenticated public footway facing the real
crossing plate, eye/third/overhead views and existing GPU recovery. Route bytes,
source identities and draw witnesses are retained by the existing evidence path.

## Full Prague sign inputs and recovery

The native shell now supplies OSM walls and roofs. The mount input checks the
current tile and OSM owner. Missing required roof geometry still refuses a mount.
The [R333 Home run](evidence/rust-rapier-r2-smoke/1797082152211-17836/result.json)
covered Rain and Snow on High. The local check `.codex-attachments/r334-owners.cjs` compared both pairs of eye captures.

| Tile | Generation | OSM buildings | OSM chunks | Mounted traffic parts |
| --- | ---: | ---: | ---: | ---: |
| 51_64 | 173 | 2 | 3 | 1 |
| 52_64 | 157 | 6 | 5 | 2 |

The sign and building tickets matched on each tile before and after GPU
recreation. Each pair kept 94 shell draws and five roof clutter draws.
Rain kept 27 road sign draws and Snow kept 26. The images matched within each
pair. All 13 visible close façade records also matched on 52_61, which had
zero OSM extrusions.

## Which surface supports a sign?

On [51_64](evidence/rust-rapier-r2-smoke/1797158179333-7296/result.json),
both arms of the one-way sign hit survey triangle 6244 and missed OSM.
R423 matched all 120 positions to Source. On
[51_53](evidence/rust-road-signs/r427-mixed-mount/result.json), both arms
of main road sign 19702 missed the survey and hit OSM triangle 44 on
way/30626077 at 1.4074703272574134 m. The post moved 7.47 mm.
The nearby parking pair hit the same wall within the 5 mm tolerance and
stayed put. Another pair moved 9.13 mm on the survey.

R427 compared all 960 positions across six mounts exactly and repeated the
Source mounting operation without further movement. The Source extrusions
used measured native corner heights. The offline terrain comparison lacked
the kerb layer and differed by one floating-point step on the ray distance.
The [R428 terrain comparison](evidence/rust-road-signs/r428-ground/result.json)
resolved this difference on 51_53. With Source's actual Canvas kerb recipe,
the complete 1000 × 1001 drop raster and 268 × 268 tunnel fade matched
byte for byte. Source sampled its own TIN and kerbs at 30 footprint corners
and six native worker post coordinates. All 36 heights matched exactly
before rounding, and both rays and all six mounts retained the R427 results.
This covers those coordinates on one tile. Run both mixed-tile
tests in `tile_facades` with `SOP_ACTUAL_PRAHA` pointing to the full map
and the test filter `mixed_tile --ignored`.

## Native presentation and impact

The [Home route](evidence/rust-playable-route/1797161839615-32800/result.json)
showed the crossing sign at eye height and in third person with 13 sign
draws in each view and zero overhead. The route continued through GPU
recreation. In the [impact run](evidence/rust-playable-route/1797162791328-18284/result.json)
the hatch struck post 935 at step 699. Damage increased by 0.102.
At step 751 the fallen post kept its body, pose and identical captured
pixels across device recreation. These checks cover standing signs on the
tested native paths. They do not establish citywide readability or performance.
