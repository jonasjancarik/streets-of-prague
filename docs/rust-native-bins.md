# Mapped bins: source placement and retained presentation

Native streamed startup now uses the catalogue-aware loader with its existing
index owner. It reads the two actual source map-wide inputs once, retains catalogue
errors separately from coarse-world readiness, and carries the same catalogue to
later tile workers. The old shared loader API requests no furniture and retains its
previous behavior. Each tile charges its own receipt bytes; native Cache holds one
RAII CPU reservation for the shared catalogue across residency changes. Status and
capture metadata expose actual prepared rows/errors. GPU state is explicitly null
until the retained render bank is connected; CPU receipt readiness alone does not
qualify a visible bin. Required ground and the existing standing-wire readiness
remain independently available.

This checkpoint prepares one actual street-furniture family, kind 1. It is not
inferred furniture, solid stamping, knock-loose behavior or shadows.
The original source includes an explicit survey-readiness
gate; an absent/rejected catalogue never becomes an enabled empty layer.

`native_bins::Catalogue::decode(index: Arc<MapIndex>, json, lamp_survey)` consumes
the actual map's `street-furniture.json` and `lamps.bin[.gz]` once. It retains
Float32 source coordinate/angle conversion and original global row numbers.
The survey must really decode with finite coordinates before mapped furniture
is enabled. Its encoded SHA and the mapped JSON SHA remain in the catalogue;
no surveyed lamp geometry or fabricated reserved positions are produced.

The additive `TileBytes::build_with_sources_and_coverage_and_bins(index,
sources, coverage, optional_catalogue, cancelled)` uses the existing decoded
JSON and constructed World. All old entry points delegate with no catalogue.
`PreparedTile.bins` distinguishes unrequested `Ok(None)`, an actual prepared
receipt (possibly zero eligible rows), and preparation failure. The separate
`bin_catalogue` field/getter retains the shared owner even on receipt failure,
so later tiles can prepare without reparsing map-wide data.

Eligibility follows the actual source: half-open ownership after Float32
conversion; full polygon rings/holes; vector road + sett + dirt exclusion.
With loaded IPR, a PRESENT `solid` array (including empty) replaces ordinary
building outlines except `noIpr` buildings; otherwise all `minh < 3` buildings
remain. Solid landmarks come from the actual checked TileSources manifest.
This does not use native raster `road_at`, discard holes, infer IPR footprints
from roof triangles or use raw OSM when source `solid` is present. The existing
mappedSpots and furnitureMatrices code is reused through a distinct mapped-only
output type. Source translation is `(x, actual_ground-.04, -y)`.

The current Ujezd 2_1 source rows 905 and 906 survive, at Float32
`(80.5999984741, -206)` and `(81.3000030518, -214.199996948)`. They are near the
ordinary route's east turn `(75,-200)`. Row 826 near spawn `(-6,-158.8)` is covered
by the source road polygons and stays absent. These are existing mapped points,
not added placements. Actual TPV, pedestrian-eye and overhead review belongs to
the host after renderer integration.

`Receipt` exposes its actual tile, source digest, metadata SHA, row/matrix
instances and World/catalogue owner checks. `retained_bytes` counts only its own
storage; `pinned_world_bytes` and `shared_catalogue_bytes` report shared owners
separately. The tile job charges the receipt and conservative preparation
reservation, and does not charge World/catalogue data a second time. Catalogue
map identity is pointer-checked: construct it using the loader's actual index Arc.

Caps: mapped JSON 4 MiB, 65,536 source rows, 256 kind names; lamp survey encoded
1 MiB and decoded `4+65,536*9`; per-tile bins 1,024; raw tile JSON 16 MiB subject
to a stricter 64 MiB combined logical preparation reservation. The existing
100-million-work furniture cap remains. Source input reservations, landmark
copy overlap, input views, mapped output and final instance overlap are charged.
Cancellation is checked before work, at height callbacks and before publication.
These are logical bounds/reservations, not a process-RSS or arbitrary decoder
scratch claim. Current actual 2_1: catalogue 2,144 B, receipt 264 B, preparation
reservation 1,975,808 B, world 665,657 B already owned by PreparedTile.

`models::furniture_bins::PreparedBins` retains the actual original Three r187
`furnitureModels()[1]` and `furnitureOverview()[1]`: 3,984 street vertices (44 B
position/normal/color/UV) and 108 overview vertices (36 B, source has no UV).
The 17,211 B public-derived gzip contains 179,184 B geometry in 180,228 decoded
bytes, exact source/helper/atlas hashes and metadata. No runtime JS/browser/font
or IO is needed. Its distinct ModelIdentity is unrelated to gameplay City IDs.
Regenerate with `node scripts/rust-generate-furniture-bins.mjs` (CPU only).

The genuine `public/furniture-surfaces.webp` remains host-loaded: 62,696 encoded
bytes, 512x512 sRGB, source flipY, clamp S/T, linear mip sampling and anisotropy 4.
`furniture_bins::CanonicalBinAtlas::decode` authenticates the exact encoded length
and SHA before decoding the canonical image. It retains 1,048,576 RGBA upload
bytes, including authored alpha, with the source row reversal once. Decoder image
output and expanded upload can overlap by at most 2,097,152 B plus the caller's
62,696 encoded bytes; decoder internals are not described as an arbitrary-input
scratch ceiling. The host retains the encoded and decoded owners separately.

After installing SourceScene, the host calls
`Renderer::prepare_furniture_bins(&PreparedBins, &CanonicalBinAtlas).await`, then
`install_furniture_bins(model, atlas, ready)`. Preparation derives the actual
scene profile and 1x/4x sample count, validates limits/formats, uploads both LODs,
and generates the atlas mip chain through the existing literal Three mip helper.
Real device loss/error scopes and a bounded 30-second submission wait precede
Ready. Renderer/device, generation, scene, lighting, model and atlas owners must
match; a prepared bank from another owner cannot be installed. Browser GPU
admission remains independently unqualified, while the shared crate compiles.

Each window or capture calls
`update_furniture_bins(camera, aspect, street, wear, tiles)` with that actual
camera/aspect and `TileView { ticket, receipt: &Arc<Receipt> }`. Only committed
resident page tickets are accepted. Duplicate tiles/source rows, mixed catalogue
owners, non-source transforms, invalid cameras, invalid wear and capacity
overflow fail before GPU writes or publication. Complete batches use one
contiguous matrix write and a 16-byte options write only when changed. Fixed
storage admits 64 tile views, 65,536 candidate row IDs and 1,024 visible bins;
actual model bounds are conservatively culled against the current camera.
Repeated packing allocates no heap storage. Published receipt Arcs pin the actual
World/catalogue; their underlying data is already charged to streaming, not again
to the renderer's handle/staging bytes.

Street rendering uses actual atlas/vertex colors and source Standard roughness
0.86; overhead uses its original separate geometry/colors and roughness 0.92.
The street wear port uses the source local geometry, derivative face normal,
fine-pattern attenuation and `{foot:.45, grime:.7, streaks:.35, dust:.3,
mottle:.12}`. Wear is explicitly `src/wear.ts`'s `WEAR = { value: 1 }` until an
owned native setting exists. It is not inferred from rain or snow. Both LODs use
the existing actual shared sun/hemi/DFG/cloud and view-depth fog, with a single
output encoding left to SourceScene. This is the current NativeSunHemi profile:
source environment probes, cutaway, local/geometric shadows, collision stamping
and knock-loose behavior remain separate gaps.

Owned GPU bytes are exactly 1,642,836: geometry 179,184; complete atlas mips
1,398,100; matrix capacity 65,536; options 16. The temporary cold mip uniform is
4 B. A replacement can overlap one old and one new bank (3,285,672 logical GPU
bytes, plus that temporary uniform); no resource replacement occurs per frame.
Shared camera/lighting/DFG/cloud/atmosphere resources are counted once elsewhere.
The buffer/texture line items are included in global renderer totals; the GPU
getter must not be added again. `retained_furniture_bin_cpu_bytes` reports only
the bank's retained staging/handles, separately from canonical CPU assets.

`furniture_bins_ready`, `furniture_bin_status` (visible/candidates/culled/tiles,
street, first eight source rows), and split byte getters expose readiness and
usage. DrawStats adds `furniture_bin_draws` and `furniture_bin_instances`.
`begin_streaming` clears published draws, retiring a pinned ticket clears the
batch before the next repack, and SourceScene replacement drops the bank.
`clear_furniture_bin_draws` retains cold resources; `clear_furniture_bins` drops
them. Source-frame camera equality and page liveness are checked before draw
uploads or timestamp mutations. Actual placed TPV/pedestrian-eye/overhead views
and device recreation are still integration-owner acceptance, not CPU test claims.

Focused CPU checks cover both canonical LODs/UVs/owners, source polygon holes,
road exclusion, duplicate retention, ordered fallible heights, caps, cancellation,
foreign map owner, real 2_1 rows/heights and old entry remaining unrequested.

## Connected route check

The existing route observer optionally checks this family. For the actual device
owner, after building the intended binary:

```powershell
node scripts/rust-route-smoke.mjs --bins-check --fast --device-loss --seed-profile=docs/evidence/rust-traffic-smoke/1796071307065-18068/profile
```

`--binary=PATH`, `--facade-cache=DIR` and the existing compatible route flags
remain available. This check requires a genuine noon on-foot Újezd hand:1 seed;
it copies the raw slot into its fresh profile and does not change source data,
place actors, alter the clock or invent furniture. The radio/occupied-restore
branches return before driving the complete route and cannot qualify bins.

On the eastbound Petrinska segment, actual Physical controls brake before the
corner. Captures `bins-road-third`/`bins-road-top` inspect both source LODs. A
normal timed E exit records its real door anchor; ordinary steering/throttle
then walk across the clear road to `(78,-211)`. The current raw 2_1 metadata
places this point outside all grounded building rings and inside the road;
runtime World support and collision feedback remain authoritative. The observer
fails on an obstructed or stalled walk instead of substituting a position.
The Walker turns toward the actual Float32 row 906 and uses ordinary look input
for `bins-close-third`, `bins-pedestrian-eye` and `bins-close-top`. Eye is genuinely
on foot, at the actual supported 1.5–1.95 m height with its existing 55-degree
lens. It returns to the copied exit anchor, completes ordinary timed remount of
the original Hatch and continues the existing >450 m drive, pause, save and
fresh-process resume. A real saved-games menu reload is also checked; optional
`--device-loss` reuses the existing cold reconstruction scenario before any of
these near-bin views.

CPU receipt checks require genuine eligible rows 905/906 and rejection of row
826. Source JSON, survey, tile/height, authored geometry/metadata, atlas and
observer hashes plus raw/Float32 mapped rows are recorded. Catalogue totals
are separate from visible instances. Every captured bin view checks actual
draw counters and the selected street/overview mode, with no global draw
requirement at cold cameras that can legitimately face away. The status exposes
only eight sampled visible row IDs: when the visible cohort is at most eight,
906 must be present; for a larger cohort, `target_row_in_sample` and
`row_sample_complete` explicitly preserve that diagnostic limit. Images still
need TPV, pedestrian-Eye and normal-overhead review; a truncated ID sample is
not a complete target-visibility proof. GPU/source/view/tile errors fail the run.
No timing, full furniture inference, collision stamping or shadow qualification
is implied.

The script-only CPU checks need no native binary, scene or GPU:

```powershell
node --check scripts/rust-route-smoke.mjs
node scripts/rust-route-smoke.mjs --self-test-bins
```

The first device attempt at `rust-playable-route/1796101080748-23240` retains all
five authentic bin captures but failed its return walk; it is not a completed
route receipt. Its unchanged body heading and nonzero sideways velocity exposed
an observer mistake: street `Game::on_foot_controls` makes steer a strafe axis.
The corrected controller projects the target into real forward/back/strafe
speeds, and uses ordinary orbit/look to turn the body while checking that it
does not translate. The CPU check includes the actual failed return pose. No
runtime, geometry, placement, save or original failure evidence was changed.

## Installed native check, 1 December

Native source loading, retained rendering and independent capture updates are
connected. Executable
`42f4bcff1f10c66a16ffc5b87073d2f2997f507a04c0e30d62e8cc106a14aaf2`
passes `docs/evidence/rust-playable-route/1796102150865-4868` with `--bins-check`,
ordinary walking/Physical driving, wires, cockpit, Czech sound settings, menu/fresh
reload and GPU recovery. The observer stops on the real road, exits through GetIn,
walks to the audited review point, turns through look controls, captures row 906
at actual eye height, returns to the real door and completes timed remount.
All five close/road TPV/eye/overhead views were reviewed; geometry, atlas, wear,
normal appearance and simple overhead representation are present.

Actual startup has 106 mapped bin rows and 78 eligible instances across 20 resident
tiles, without preparation errors. The bank retains 1,642,836 GPU bytes and issues
one instanced draw for its visible cohort. Row 906 appears in complete small
visibility cohorts; the first-eight-row diagnostic is only a sample when more
than eight bins are visible. It is not proof of per-ID raster coverage. The Van
regression `1796100751675-43072` separately passes on the earlier `aa4edad6` bank
executable, including actual GPU recreation/menu/fresh loads.

Optional `--fast-control-batch=6` receipt `1796103060487-22588` also passes on the
same `42f4` executable. It holds cruise feedback for at most 0.1 s while every physics,
camera, audio and readiness callback still runs at 1/60 s. Close controls/turns,
walking, boarding and inspections remain single-step. These muted checks do not
qualify frame rate, sound, collision/knock behavior or the remaining furniture.


## Neighbor support during cold admission, 3 December

The actual Anděl51_57 Home contains thirteen eligible mapped-bin rows. The
first row's full support footprint also needs50_57. A typed Scene Support
refusal now holds readiness and keeps that real neighbor required across pin
refreshes. The already cooked Home and complete row intention remain intact;
no unsupported body is inserted, and all other admission errors remain errors.
The pending tile is reported as bin_support_wait and clears after all unchanged
Home rows admit. The Option record is included in the existing State invoice.

Focused actual-Source State check
actual_andel_bin_neighbor_support_holds_cooked_home_and_rows passes against
existing R26 dependencies: repeated holds keep the same Home ticket, zero
steps, unchanged rows/poses and unchanged cache charge. The subsequent genuine
50_57 Source preparation separately refuses the historical tunnel temporary
bound; this check does not claim the full Anděl gameplay route has passed.
The original R26b startup failure and private full-continuation refusal remain
preserved. Native/GPU acceptance belongs to the next combined candidate.
