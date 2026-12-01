# Mapped bins: cold source data and geometry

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
inferred furniture, solid stamping, knock-loose behavior, shadows or GPU-ready
material admission. The original source includes an explicit survey-readiness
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
No texture pixels, GPU kit or active renderer installation is claimed here.
The first retained renderer will keep source overhead/street LODs and the shared
current NativeSunHemi/fog profile; full source environment/material acceptance
remains separate from having the authored geometry and placements.

Focused CPU checks cover both canonical LODs/UVs/owners, source polygon holes,
road exclusion, duplicate retention, ordered fallible heights, caps, cancellation,
foreign map owner, real 2_1 rows/heights and old entry remaining unrequested.
