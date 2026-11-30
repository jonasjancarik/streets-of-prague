# Prepared sound surface queries

`sop_world::sound_surface` ports source footing, tyre material and passage/snow
query rules. It is a worker-prepared CPU slice; it does not wire the native
builder, publish new collision/support authority or admit sound playback.
Native audio/worker integration and complete roof coverage remain separate gates.

## Worker input and source overrides

Decode `SoundTile` from the original source tile bytes, then call
`PreparedTile::prepare(tile, EffectiveSource { bridge_preview, hus_memorial })`.
Areas, roads, buildings and box are required. Optional passages, patches and
plots use the source's actual absent-field semantics. Do not manufacture this
input from `TileMetadata`: that DTO may have discarded building IDs, plots,
passages and patches. Original tile identity/format admission remains the
owning world's job.

The supplied tile must be the effective `TileWorld.make` source **after** any
bridge preview and Hus memorial-lawn transforms, **before** `withPatches`.
`Override::Pending` prevents preparation. `CheckedNotAffected` requires checking
the actual preview selection/data and landmark list/tile membership; it is not
a default proof that raw JSON is equivalent. `Applied` means the corresponding
transformation already materialized in the supplied tile. This slice does not
invent memorial polygon differences, preview data, or absent landmark coverage.

Preparation reproduces the sound-relevant `withPatches`: patch paving plus
generated house patios append to square paving, patch beds append to worn
earth, and a present pool patch **replaces** `areas.pool`, including an empty
array. Plot dry/lush shading is immaterial to the actual footing group list.
Patios use the source UTF-16 hash, last matching building ID, gate-away wall
selection, dimensions, five plot probes and other-building exclusion. The
26 patios in the real Centrum capture have bit-exact source vertices.

`footSurfaces` groups retain source order: tram ballast first, paved roads and
paths, dirt, parking/squares, pitches with reversed `PITCH_LOOKS`, then the
remaining mapped/imagery vegetation and bare surfaces. Polygon holes and edge
inequalities match `onPolygons`. A path through grass remains hard and higher
paint groups retain precedence even where lower polygons overlap.

## Allocation-free queries and readiness

`PreparedTile::foot_surface(x,y,level,support_ready)` uses the owning tile and an
already qualified actual actor layer. It does not choose a level or infer
support. Unknown support rejects. Nonzero levels or source passages return
hard; known-complete ground that matches no group returns the actual source hard
fallback. Source itself also returns hard for missing tiles; native admission
must expose `Missing::Tile` instead of treating that fallback as evidence. No
`PreparedTile` exists until its required source inputs and overrides are ready.
Half-open tile bounds prevent querying an adjoining tile through this object.

`passage_at` preserves source `inPassage` strict segment distance with the 0.5 m
padding, OR polygons of buildings with `minh >= 3`, retaining holes. It uses no
inferred building roof height, grid blockage, render visibility or player level.

`tyre_surface(x,y,coverage_ready, edges)` borrows actual admitted `DriveEdge`
references. The owning world must provide the same source `edgesNear(...,20)`
candidate order: sorted `around` tiles, then each tile's graph receipt order.
It does not rebuild lanes, offset geometry, reorder/deduplicate graph receipts
or clone graph ownership. It calls the shared source `network::project` on each
edge's actual path, subtracts `width/2 + abs(laneOffset)`, retains the first edge
when distances tie, and uses strict `bestD < 1`. It deliberately does **not**
filter by actor layer because `main.surfaceUnder` does not. Untagged street
material maps to source asphalt; a known-complete candidate set without a nearby
edge maps to pavement. Missing graph or radius coverage rejects before reading
any candidate. It cannot silently become an empty street/pavement result.
The owning host also preserves the source 0.2-second material refresh interval.

`PassageCache::sample(PassageSample { x,y,mesh_y,joined }, passage, roof)`
reproduces `main.passageSound`. The head is actual mesh Y + 1.75; a sample is
reused only for matching joined revision, altitude movement strictly below 0.6 m
and horizontal movement strictly below 0.65 m. It tests source passage presence,
then central rooftop above head + 0.25, then four rooftop probes 3 m away. The
amount is 0.5 plus 0.125 per enclosed side. A known false passage returns actual
zero without a roof query. A failed dependency is not cached as clear shelter.
Reset the cache when the owning application invalidates that context, and make
revision changes reflect the source geometry being queried.

The injected roof callback must qualify **all** source rooftop representations
and tileAt's 3×3 roof-ownership neighborhood, including whole buildings owned by
adjacent tiles, generated roofs/details and landmarks. IPR-only support is not
complete evidence. Known absence (`-Infinity`) differs from unknown coverage:
return `Missing::RoofCoverage` for missing/partial inputs. This module bounds
the call count to five; the owning roof provider must bound its spatial work.

The caller retains the source FPV/on-foot/flight guards. The existing main loop
calls `sound.footfall` during gait advancement **before** `sound.update` refreshes
`Sound.shelter`; the contact consumes the previous shelter latch. `Sound.update`
refreshes shelter before the audio-context/on guard, including muted/held
updates. Do not reorder that into a fresh per-contact shelter sample. TPV has no
source footfall producer in this parity slice. Positive passage shelter still
requires the separately unimplemented audio reflections; a geometry answer does
not qualify those effects.

`snow_footing` preserves the strict 0.48 threshold and hard-surface clearing
factor. `contact_footing` preserves the source perch >0.25 hard override and
snow-exposure test against actual `rainSurface = max(rooftopAt, below(Infinity).h)`
and mesh Y + 1. Weather is required rather than an invented dry default. Exposure
is required only when source cover >0.48 would evaluate it. The caller owns the
actual support and weather producers; this helper does not make a missing base
surface or missing ceiling ready.

## Resource boundaries

The existing encoded/unpack cap applies, followed by a 16 MiB decoded sound JSON
limit, 262144 containers and depth 64 before serde allocates pointer-rich DTOs.
Braces in strings do not count. This is bounded generated-map parsing, not a
claim of universal `JSON.parse`/save-document acceptance. UTF-8/serde string
rules remain distinct from the lossless save reader. Sound preparation accepts
at most 1048576 points and spatial references per index, bounds polygon/text
fields and patio probe work, and rejects retained query storage beyond 64 MiB.
The shared unpack buffer and raw worker DTO are separate temporary allocations;
the retained bound is not a peak-worker-memory claim.

Footing and passage indices use 16 m bins and preserve candidate insertion order.
Each lookup permits at most 65536 polygon/segment work units, including actual
ring vertices checked; tyre projection spends the same bounded path-point
budget. Dense or malformed inputs return `Error::Limit` rather than truncate
the candidate set into a plausible material. There is no query-time allocation,
free, geometry rebuild or graph mutation. `retained_bytes` reports owned query
storage with conservative B-tree bookkeeping for the root's residency budget.

## Source evidence

```powershell
node scripts/rust-reference-sound-surface.mjs
./scripts/rust.ps1 test -p sop-world --lib sound_surface --locked --offline
./scripts/rust.ps1 test -p sop-world --test sound_surface --locked --offline
./scripts/rust.ps1 check -p sop-world --target wasm32-unknown-unknown --locked --offline
```

The exporter executes actual extracted `footSurfaces`, `withPatches`, `patios`,
`inPassage`, `TileWorld.footSurface/passageAt`, main's `surfaceUnder`,
`passageSound` and contact block, plus actual `DriveGraph/project`. Source hashes
are stored in `rust/tests/fixtures/sound-surface.json`. Cases include:

- 53 sound tiles with 5480 footing/passage points and 826 tyre points, covering
  every paint group's priority, holes, patch replacement, raised parts, degenerate
  passage segments, first-wins graph ties, different road levels and the exact
  one-metre tyre threshold.
- Complete sound-relevant records from Centrum `0_0` and Újezd `1_2`/`3_3`, with
  provenance hashes and explicit preview/landmark test profiles. The Centrum
  landmark list excludes Hus from `0_0`; the Újezd source file is absent and its
  test profile follows the source loader's explicit empty-list fallback. These
  profile checks do not qualify unrelated native landmark/roof coverage.
- 26 exact generated patio polygons, 30 passage-cache steps, 36 snow helper
  thresholds and 108 actual main contact decisions, including adjacent floating
  values at strict thresholds.

One private patio test and five focused integration tests pass. They additionally
check missing evidence, support/weather/roof gates, no failed-query cache entry,
decode/spatial/query limits and zero allocations **and frees** across repeated
footing/passage/graph/cache lookups. Native all-target world Clippy with warnings
denied, rustfmt and the world Wasm check pass. No GPU, game, sound device or
performance measurement ran. Full native worker/residency wiring, qualified
world roof/exposure producers, passage reflections, ANC/global compression and
the remaining Stage 8 acceptance remain open.

The subsequent [effective tile input integration](rust-effective-tile-inputs.md)
now prepares these queries on native tile workers, charges their retained memory,
and checks actual footing/passage answers and independent readiness in real
native fault/reload scenes. Affected Hus transforms, qualified roof/exposure
producers and full live FPV/audio admission remain gates.
