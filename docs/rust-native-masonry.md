# Native Source masonry material

This slice connects existing source kind0 fine-facade geometry to its actual
masonry material. It does not rebuild buildings, change collision/support,
replace coarse overview geometry, or claim complete native visual parity.
Previously kind0 was retained as the ordinary 44-byte FlatLit fallback, so the
Source facade, detail and sky inputs could not reach its material.

## Source and installed data

The existing directed Ujezd caches contain 53,201 kind0 triangles on tile2_1 and
52,813 on tile2_2. The worker now partitions those into FacadeFamily::Masonry,
retaining each genuine 44-byte vertex, 36-byte facade/detail/sky sidecar and
source triangle winding through the existing stable spatial partition. Every
primary triangle still has exactly one fine path.
Coarse geometry and overhead visibility are unchanged. Extra sidecars for those
two tiles total11,449,512 bytes; the actual prepared chunk payloads are13,406,652
and13,308,876 bytes, including their ordinary vertices/indices.

The material specializes src/webgpu/buildings.ts streetWallColor to kind0:
actual facadeModules and tables, RED opening/GREEN row mask, real-scale plaster,
modern brick/slab finish, conditional dirt, contact and wet darkening, plaster
R grain and GB normal relief, sky AO and existing Lambert/cloud/fog resources.
It borrows the current native window atlas/tables, plaster, atmosphere and
StoneFrame/transform buffers. It allocates no second copy of those resources.
Existing native lighting limitations (including full source local lamps/shadows)
remain explicit; there is no cross-backend pixel-identity claim.

The separately authenticated public/street-facade-masks.webp is137,560 bytes,
384x3072 RGB, SHA256
3f46f289c279adb554ddcb06f527f7ce706a0d9b7f29fe01565d1539254abbf8.
It is not the larger facades-mask.webp used as window-atlas alpha. Source raw
NoColorSpace, flipY=false and independent RED/GREEN channels are preserved.
The material uses clamp-to-edge linear/trilinear sampling with anisotropy4 and
12 retained mip levels. The portable optional facade asset closure includes it.

## Ownership and bounds

The canonical decoder validates exact bytes/hash before decoder allocation.
Measured cold requested heap peak8,257,536 bytes plus137,560 borrowed encoded
bytes fits its separate10MiB envelope; warm decode is checked too. Retained
RGBA pixels use4,718,592 bytes (4,718,616 including the Vec owner). That envelope
is for this authenticated payload, not arbitrary WebP or process RSS. A decoded
old/new overlap adds an old owner's retained bytes; ordinary GPU recreation
instead reuses one cached immutable Arc and performs no second decode.

The mask GPU mip payload is6,291,448 bytes. Cold upload/mip logical overlap is
11,010,044 bytes (mips, base upload, one4-byte mip uniform), capped separately at
12MiB. Driver/compiler/binding-object overhead is not represented as an exact
application byte guarantee. No existing global budget was widened. Pipelines,
bindings and mips are prepared before SourceScene; frame draws only bind retained
resources and reuse the exact current StoneFrame. Owner/generation checks happen
before writes. A missing/failed optional material keeps genuine FlatLit geometry
and exposes the error/fallback count rather than removing walls.

Native startup prepares the mask only with the existing facade-cache plus
Source-atmosphere path and ready window/display/stone resources. The immutable
CPU owner survives GPU recreation, which prepares a new device-owned kit.
Status/capture masonry_material reports requested, ready, error, cpu_bytes,
gpu_bytes and chunks. DrawStats separately reports world_masonry_draws and
world_masonry_fallback_draws; total texture accounting includes the mask once.

## Focused checks and pending pictures

CPU checks use the actual canonical image, Naga shader validation and existing
2_1/2_2 route caches, with no generated precision corpus or device execution.

```powershell
cargo test --manifest-path rust/Cargo.toml -p sop-render --test masonry_mask --locked --offline -- --nocapture
$env:SOP_FACADE_CACHE='ABSOLUTE_EXISTING_DIRECTED_ROUTE_CACHE'
cargo test --manifest-path rust/Cargo.toml -p sop-world --test facade_route --test tile_facades --test masonry_route --locked --offline -- --include-ignored --nocapture
```

Root's serialized visual check uses the ordinary established route:

```powershell
node scripts/rust-route-smoke.mjs --binary=ABSOLUTE_QUALIFIED_EXE --fast --masonry-check --device-loss --seed-profile=ABSOLUTE_GENUINE_NOON_FOOT_PROFILE --facade-cache=ABSOLUTE_EXISTING_DIRECTED_ROUTE_CACHE
```

The bounded observer derives a nearby eye-height target from actual cached kind0
triangles, looks normally without moving/teleporting the player, and captures
TPV, actual pedestrian eye and normal100m overview. It requires real material
draws without fallback, overview exclusion, and retained material/draw readiness
after the existing GPU-loss route. The route continues ordinary walking,
Physical driving and streamed-boundary checks. No lane GPU/game/performance run
has occurred. Visible seams, normals, lighting and readable texture scale still
require Root's image review; no performance/release qualification is implied.

The first real material run, receipt1796145289368-30240 on frozen3a55e522,
remains failed: the raw mask destination was RGBA8Unorm while the copied mip
pipeline still targeted RGBA8UnormSrgb. Geometry remained present through the
explicit FlatLit fallback. MASK_FORMAT now binds capability checks, texture
allocation and mip-pipeline output to the same Source NoColorSpace format. CPU
checks cannot replace the subsequent real device preparation and image review.

The second receipt1796145663608-16204 on4abd7102 is separately retained as
a failed whole route: material readiness/pictures passed, but eye-look turned the
real walker and the observer returned to TPV without restoring that heading. The
observer now retains the original heading, restores it using actual foot-eye
orbit plus ordinary steps, and asserts both heading and position before the
established forward-walk/boarding route. It never writes an actor pose.

## Connected visual and playable qualification, 1 December

Receipt `docs/evidence/rust-playable-route/1796145834201-46044` completes on
the same immutable `4abd7102` executable (source `653889da`), with the corrected
heading observer. Actual kind0 walls render in TPV and at pedestrian Eye height:
the Eye capture submits9 masonry draws and0 fallback draws. Normal100m overhead
submits0 fine masonry draws. The source bank reports81 resident chunks,
4,718,616 retained CPU bytes and6,291,448 mask GPU bytes, with no material error.

GPU recreation retains the same CPU source and reinstalls the material before
the next reviewed street view. Ordinary walking, timed Hatch entry, the Physical
drive across2_1/2_2, return/exit, F10 settings, save and fresh-process resume all
complete with zero route collisions. Eight selected material TPV/Eye/overhead,
GPU-recreated, driving, return and resumed views were reviewed. Close wall
modules, texture scale and relief are readable without missing walls or visible
material seams in these views. Far coarse facades, incomplete local lamps/
shadows and the existing close Hatch cockpit framing remain explicit limits;
this bounded slice does not close full visual parity.

The native feature/all-target Clippy command exits0, with its existing unused
optional-Rapier manifest warning while Main has no live R1 consumer. Default
release build and shared App/Render Wasm checks pass. Fixed1/60s commands cover
212.35 simulated seconds in22.651 command-wall seconds (about9.4×), excluding
startup/capture overhead. Muted correctness does not qualify audio, frame times,
other devices or Rapier. Both earlier failed receipts remain unchanged.

The subsequent observer-evidence-only commit retains the source audit, observer
hash and returned heading/position receipt in future result/last JSON. It was
not part of this already-completed run; the individual capture metadata above
is the retained material/draw proof for this receipt.
