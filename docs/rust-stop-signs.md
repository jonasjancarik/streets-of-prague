# Authentic native bus stop signs

## First native integration attempt, 30 November

The initial Centrum run is preserved at local evidence
`rust-departures-smoke/1796073218053-11960`, executable SHA-256
`24e9e9a23c2e50c5de643cf435cee6f84f87d7c5e00b85862546d3f6533e05a4`.
It prepared the actual key70 CPU/GPU bank and placed the sign at
`(-1099.408949361919,704.060680257653)`, tangent `1.3859440023513159`,
from real source-ordered road receipts and carriageway data. This run failed
before walking/captures: a genuine stair work-cap failure in distant tile
`4_10` left 24 of 25 render tiles ready, and the old restore gate waited for all
25. It is not a readability or completed departure-board receipt. Destination
readiness now has a focused regression; the independent geometry failure is
being repaired without changing clipping output or widening limits.

## Prepared source pictures

Functional native receipt `rust-departures-smoke/1796075403521-10800` passes
with binary SHA-256
`48d090703d9c4cf5a6881fe57c78e132c71a5c526e96e8ebd97edced7f6eb543`.
All 25 wanted Centrum tiles load after the stair repair. Ordinary walking enters
the real sign's 9 m selection range; the board shows 194 Florenc at Monday12:08,
trip `194_1056_260330`. Loading the exact Saturday source slot through the real
two-press save menu changes the next departure to12:23,
`194_1067_260330`. Pause freezes player/clock/board, and actual GPU generation0→1
retains the catalogue, placements and CPU owner. Seven TPV/eye/overhead captures
and owned-child cleanup complete; 834 fixed steps retain1/60 timing, without
audio or a performance claim.

The immediately preceding failed capture check
`1796075212196-41560` used a status validator on a draw-metadata document. Its
record is preserved; the corrected harness validates command status and draw
metadata separately and checks their actual Game pose matches.

Visual review found a real remaining defect: diagonal case backing bleeds through
the authored inserts at these map coordinates, although the original Canvas
print is clean. That receipt did not qualify complete sign appearance; the
following camera-relative repair addresses it. The surrounding Centrum
buildings are the current coarse native presentation. Full materials, Czech HUD
glyph coverage, standing-post collision/falling and live bus service remain open.

The repaired native receipt `rust-departures-smoke/1796076857671-38144` passes
with binary SHA-256
`7258b5f20c8040285c9bedf53db0b8deac1d70cd0cd2afcd04bfc92a5f9ac039`.
Reviewed normal TPV, actual close pedestrian eye and normal overhead views show
the original inserts without diagonal backing bleed; the close view retains
the authentic Czech route text. Nine captures include the same Monday/Saturday
menu change and real GPU recovery. Model geometry, UVs and authored panel gaps
remain unchanged. Source world positions stay in lighting/wear, while projection
subtracts the actual eye in f64 and validates the real viewport aspect. The
retained bank is3,601,656 GPU bytes; all25 tiles remain ready. This is a standing
sign/scheduled-board receipt, not live transit, complete district materials,
post collision, localization or native frame-performance qualification.

This slice uses original `src/stopSign.ts`, its actual Three geometry/Canvas paint and the source bus catalog. It provides standing source pictures only: pavement placement/height, scheduled rows, post collision and loose falling furniture remain separate owners/readiness. There are no invented stops, labels or platform letters. `BusStops.build` omits the platform argument for bus signs; GTFS platform IDs identify the stop in metadata, never text on its insert.

Cold pipeline:

1. Run the `sop-world` example `stop_sign_descriptors` with `MAP BUSES.json OUTPUT.json PLATFORM [PLATFORM..]`. Use absolute paths because `scripts/rust.ps1` runs Cargo in `rust/`. The bounded helper calls actual `Routes::decode`, `Stops::prepare` and `Routes::sign_descriptor`, preserving ref/to dedup and four preceding/five following names. It pins the whole source catalog and descriptor hashes. No placement is guessed.
2. `node scripts/rust-generate-stop-signs.mjs INPUT.json OUTPUT.bin` executes the original StopSign constructor, Czech numeric route sorting, geometry and Canvas painting in blank **GPU-disabled** Chrome. Actual Three/Wear modules are served through an allowlisted in-memory route, no game or renderer. Imported post/loose-body functions throw if reached. The exporter records source/generator, browser, font file/metrics, material and texture state; all glyphs are rasterized here, not during play. Code identity permits exact LF/CRLF checkout equivalence only and retains raw hashes too. The source first194 example is `centrum_now`/`U361Z4P`, catalog key70, Malostranské náměstí →194 Florenc.
3. Keep the variable cache and its PNG/JSON records under ignored `.codex-attachments/cache/`. The small shared authentic geometry is `rust/assets/stop-signs-geometry-v1.bin`; source descriptor constants pin it and the exact producer. Public map/assets stay unchanged. `PreparedStopSigns::decode(cache, Expected{catalog_sha256,routes,stops})` verifies that the prepared labels still belong to that actual catalog before owning pixels/resources. The retained wrapper clones immutable ownership, not pixel chains.

The original five geometries total344 vertices/516 indices, with source position/normal/color/UV and a separate material role in a48-byte stream. They retain the actual288-vertex Standard frame (roughness.76/metalness.12),24-vertex authored two-face Lambert inserts, Lambert/worn overhead pole and separate Basic symbol/name faces. Fixed child scales/translations are applied by the actual source objects; the street group's angle+pi/2 remains a runtime pose. Both printed faces retain real UV/index orientation.

Base pixels are raw straight RGBA from the actual Canvas, stored in the explicit native upload row order corresponding to source flipY=true. Source CanvasTexture is sRGB, clamp S/T, linear magnification/linear mip filtering, anisotropy4, generated mipmaps and no premultiplication. Dynamic label/print images are retained with actual descriptor hashes; icon and distant texture are shared. Source name/system-ui and Arial fonts, including Czech glyphs, are recorded rather than replaced by an invented font. CPU Canvas output is not a GPU upload/mipmap or world-view qualification.

Bounds are8 prepared signs,18 base textures,16 MiB encoded cache,256 KiB metadata and32 MiB logical simultaneous CPU preparation. Input/final pixels, fixed geometry, conservative typed JSON allowance and preparation overhead are charged before allocation; there is no generic compressed-image decoder/scratch claim. Complete hashes, source state, counts, dimensions, alpha, indices, geometry role membership and actual descriptor content are checked before Ready. The opaque images preserve alpha255 and the icon keeps original transparency.

The first genuine194 cache is2,692,356 bytes; its retained CPU owner is2,711,335 bytes and base RGBA is2,686,976. Its source mip chains require3,582,600 logical GPU texture bytes: printed320x1024, shared distant320x1024, name256x48 and icon64x64. The retained renderer adds19,056 buffer bytes (source geometry18,576, fixed camera/pose storage448, material32), for3,601,656 logical GPU bytes. The immutable CPU owner is shared with the host; `retained_stop_sign_cpu_bytes()` reports only renderer staging/handles, so the pixels/geometry must be counted once. Cold preparation uploads base pixels and runs34 literal Three previous-mip passes with an additional temporary4-byte uniform. Mip resources and all five material pipelines exist before Ready; no view-turn glyph/resource work occurs.

Prepare after installing the optional SourceScene; the bank checks its exact renderer/model/scene generation and derives actual1/4 samples. The legacy1x path is retained. Host calls:

```rust
let ready = renderer.prepare_stop_signs(&source).await?;
renderer.install_stop_signs(ready, &source)?;
renderer.update_stop_signs(&source, camera, aspect, street, wear, &instances)?;
```

`instances: &[sop_render::stop_signs::Instance]` has `{key:u32, root:[[f64;4];4], angle:f64}`. Supply the actual catalog key, actual unrotated ground root `T(x,height,-y)` and actual placed stop angle; the shader owns the original street angle+pi/2 and overhead child rotations. Never put GTFS/path guesses or a heading in root. Whole packets validate before writes; maximum8 instances, unique keys, finite translation/angle and wear0..1. The fixed readonly storage contains a64-byte zero-translation VP followed by eight48-byte poses. One contiguous prefix write uses64+48N bytes for N>0 (112 for one sign,448 for eight), and zero bytes when empty; changed global wear alone writes32 additional bytes. Compared with the old80N upload, the precise camera header adds32 bytes at N=1 and saves192 at N=8; this is byte accounting, not an FPS claim. No allocation occurs when reordering or changing view/printed state. The original45/55m printed-detail hysteresis resets on omission/overhead; already prepared distant/printed arrays remain resident. Source transparent symbols are sorted far-first and drawn after opaque geometry/glazing, retaining source depth-write behavior; all signs are inside HDR/fog before scene grade/HUD.

Materials use literal Basic/Lambert and the current Native Standard closure for the original frame, with source wear only on the overhead pole. Current Native lighting lacks full source reflections, local lamps and geometric shadows; standing signs have no post collision/falling-body integration here. The bank rejects stale/foreign owners, scene replacement or actual device loss; GPU recreation prepares from the retained CPU owner without glyphs/cache reads on a render frame. `stop_signs_ready()`, `stop_sign_status()` and `DrawStats.stop_sign_{draws,transparent_draws,instances,printed_instances}` expose readiness/picture counts. The native integration owner supplies actual source pavement placement/ground and must inspect TPV/eye/normal overhead plus actual GPU recreation before declaring the visible sign complete.

At the actual Centrum stop, multiplying absolute f32 world coordinates by the absolute f32 VP caused broad backing triangles through the inserts. The renderer now calls the actual f64 `Camera::matrices(aspect)` once, removes only view translation for the shared VP, and subtracts the actual eye from each f64 stop translation before f32 packing. The vertex shader projects local geometry plus that relative translation; absolute world coordinates remain the lighting/wear inputs. Authored geometry, UVs and1/1.5mm insert gaps, depth format/comparison, culling and material ordering stay unchanged. Camera80/shared lighting layouts stay unchanged. The source path compares the complete prepared Camera80 VP/eye bytes before draw writes; a mismatched aspect/camera is an explicit error. Native window and independent capture updates must supply their actual aspect and preserve f64 stop x/height/-y rather than casting the root first. CPU regression uses the actual observed camera and existing authored geometry, preserves front/back depth ordering and checks zero-allocation reordering, exact storage/upload sizes and shader layouts. Actual close TPV/eye/top recapture remains the device owner's visible acceptance check; this is not a backend pixel-parity claim.

CPU checks: `cargo test -p sop-world --lib stop_signs`; actual cache checks use `SOP_STOP_SIGNS_CACHE` and `SOP_STOP_SIGNS_BUSES`, then `cargo test -p sop-world --test stop_signs -- --ignored`. They cover genuine194/Czech/source inputs, corruption/wrong data, shared-owner lifetime and bounds. Actual500x501 source-carriageway placement belongs to the departures/ground lane, not to this asset decoder.

Renderer checks: `cargo test -p sop-render --lib stop_signs` validates legacy/both source shader profiles with Naga, exact48-byte vertex/pose and448-byte camera/pose-storage layouts, real view thresholds, rejection preserving the previous packet and zero-allocation repeated/reordered updates. With the same explicit cache/catalog environment, `cargo test -p sop-render --test stop_signs -- --ignored` checks complete actual194 mip/upload accounting and texture/storage/stride refusals. These CPU checks do not qualify hardware rendering or world readability.

The device owner can run `node scripts/rust-departures-smoke.mjs --departures=DIR --stop-sign-cache=FILE --seed-profile=DIR [--binary=FILE]`. It copies only authentic Mon12 `hand:1` and Sat12 `hand:2` into a fresh evidence profile, starts via existing `--resume hand:1`, walks from the qualified pavement approach into the source9m range, checks actual194 Florenc tuples against the supplied timetable, captures TPV/eye/overhead submitted sign draws, checks pause, loads Saturday through the real two-press Saved Games menu, then destroys/recreates the actual device. It uses exclusive ownership, binary/data hashes, a dynamic confirmed child port, fixed1/60 fast correctness, bounded phase/session/log/output records and cleanup; no clock/placement mutation, live ETA, audio or performance claim. The seed profiles must come from the genuine source-stop placement probe; the script never manufactures them. `--self-test` only checks source-row assertions on CPU, without a child/device. The harness must be run and its actual views inspected before claiming sign readability.
