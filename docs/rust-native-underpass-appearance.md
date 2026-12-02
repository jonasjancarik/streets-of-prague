# Native western underpass ground picture

This is a render-only correction for actual Praha tile `51_61`, not a new
portal, excavation, tree removal or change to support/collision/IR. The existing
western ordinary walking observer supplies Eye and normal overhead pictures.
Device qualification remains pending.

## One actual recorded view

The saved `1796178296826-28032/r1-western-underpass-eye` view has eye
`[-4482.1746955,58.6480809,-2348.4791444]`, target
`[-4482.2604979,58.6480809,-2347.4828322]`, FOV55 and960×640 extent. The walker
has genuine level−1 support at56.8974. Source TIN and level samplers at the
mapped edge start give upper61.03505645 and floor56.86528737, matching the
previous native whole-tile qualification.

The eastern authored floor polygon is about27.55m long and6m wide; the actual
tunnel-tagged walk edge is only3.5410874m. Source `map/tunnelInterior.ts` limits
roof/lining to that edge's covered interval. Beyond it, actual terrain can still
be3.3–3.6m above the floor, but the Source constructor intentionally leaves the
approach open. Extending the roof over the floor polygon would change Source.

A single cold comparison ran canonical `groundLayers` with actual TIN/lattice,
terraces, level polygon/heights and drive-then-walk edges, at fine2m. Canvas-only
level and kerb raster commands were executed in blank GPU-disabled Chrome and
returned to the unchanged Node geometry producer; no game/GPU rendering ran.
The resulting39 layers contain678,048 triangles. The actual native requested-
standing `build_r1` yields128chunks and26,271,433 CPU bytes; neither probe adds
geometry to the live scene. Nine camera rays checked the current visible ground
ranges, Source material sidedness and native published chunk sidedness.

| Pixel | Source first ground hit | Native prior picture | Native diagnostic two-sided |
|---|---|---|---|
|320,360;400,300;400,350|none|none|none|
|480,350|side wall12.077m|side wall12.077m|same|
|560,350|side wall12.192m|side wall12.192m|same|
|620,290|side wall12.408m|side wall12.408m|same|
|740,400|side wall7.624m|side wall7.624m|same|
|480,450|floor9.622m|floor9.622m|same|
|220,400|double-sided lawn8.398m|far wall24.014m|authentic GroundBase8.335m|

The large central opening therefore also exists in current Source/data; it is
not a proved missing native closure. This records the visible limitation rather
than inventing enclosing faces. The left slope does expose a native culling
difference: Source `surface.ts` renders ordinary visible ground DoubleSide,
while native previously culled that existing GroundBase underside. Different
native/source surface tessellations are not adjusted by this correction.

## Narrow correction and observable proof

Only actual street+underground `world_view` selects the existing double-sided
GroundBase picture pipeline. Both the optional land-use base and ordinary base
follow this rule. Original chunk sidedness otherwise stays exact. Explicitly
one-sided walls, portal covers, all other render roles and ordinary overhead/
above-ground views remain unchanged. The existing `earth_bore`/`above_only`
visibility test runs first, so hidden tunnel earth is not resurrected. Source's
FrontSide `TUNNEL_TOP_DEPTH` policy is not replaced with a global culling switch
or a new native depth pass.

No mesh words, normals, indices, world owners, buffers, textures, uniforms or
per-frame allocations are added. Existing double-sided shading flips the back
normal as the Source Lambert material does. `capture_draw.underground_ground_base_draws` counts actual submitted base draws that use this
narrow override; it does not claim per-pixel raster coverage.

The existing `rust-rapier-praha-smoke.mjs --western-check` scenario captures the
same ordinary underpass Eye/third/top views, then returns through the real
portal. Its Eye requires the actual override count; normal100m overhead requires
zero. The returned receipt explicitly keeps central closure unqualified. Root
must review the left slope and existing top view on the next compatible binary;
no standalone release, pixel-identity or performance claim is made.

The additive Main call is
`Renderer::world_view_with_ground_picture(render_detail, actual_support_level<0,
render_life_size)`, shared by capture and live output. Actual street picture is
separate from detail: tilted Photo may request detailed assets, but its actual
`render_life_size` is false and cannot activate this override. The old two-argument
`world_view` API preserves its previous culling behavior. Existing bore visibility
continues using its existing detail input. The counter serializes through the
existing DrawStats capture path.
Focused policy test, affected Render library strict Clippy and the existing R1
observer CPU self-test pass. The actual probe logs remain local working evidence;
no new committed numeric fixture corpus is introduced.


## Short local visual-only observer

`scripts/rust-underpass-picture-smoke.mjs --binary=FROZEN_EXE` checks the same
left-slope picture without replaying the roughly900m western R1 journey. It is
explicitly a local supported visual diagnostic, not full ordinary traversal,
Rapier contact, portal closure, audio or performance qualification. No Rust,
world, renderer, camera policy or old runner is changed by this observer.

The actual authored north portal from `westernPlan` gives outside
`[-4479.0384695,2365.2693884]` and inside`[-4479.2147653,2363.0263058]`.
The script cold-starts with matching`--tile51_61` and that real`--at` point,
checks actual native Walker five-cell clearance and the actual Hatch's origin,
body center/corners using read-only complete surface queries, and makes a
native manual hand1 save. Only that isolated save's clock becomes noon; the
original bytes/hash and Source validator receipt are recorded. The next fresh
child resumes it WITHOUT`--at` and requires unchanged geography.

From the real portal it uses ordinary Eye controls over17.154m via inside to
actual tunnel edge start`[-4482.18,2348.42]`, requiring natural level−1 support.
The underpass passes beneath4sampled upper-plane Source solid/building points:
those outlines cannot certify or reject level−1 access. The script instead
requires actual native level−1 ready/finite/clear surface receipts across the
local path and keeps live support/collision/camera checks on every real step.
No flat height, forced level, fake clear cell or invented walking connector.

At the destination it looks south along the reverse authored edge bearing
−1.64995rad, within0.02rad of the recorded−1.6567 defect direction. This keeps
the meaningful left slope in view rather than opposite-facing tunnel scenery.
It captures only Eye and normal100m top, checking actual submitted
`underground_ground_base_draws >0 / ==0` respectively. These counters prove
pipeline submission, not pixel identity or central closure. Root must review
the images. The whole observer has1500fixed1/60-step and300s limits, two owned
children/clean exits, bounded source/log/result/capture files and the existing
exclusive game lock. There is no extra GPU recovery/full route replay.

CPU-only input/argument/source-direction check:
`node scripts/rust-underpass-picture-smoke.mjs --self-test`.
Syntax and this actual-data check pass.

## Connected local appearance acceptance, 2 December

Root receipt `1796186849752-34996` on frozen `ccb189db` passes the short observer
with two clean child exits. Both pictures were reviewed: the left-slope underside
is present, with157 actual GroundBase override draws in Eye and zero in normal
100m overhead. Ordinary portal access takes547 fixed steps (9.12 simulated
seconds,1.49 command seconds). The central opening, visible trees and rough
surroundings remain; the actual Source comparison identifies the same opening.
This accepts the narrow culling repair, not full underpass appearance or another
full R1 traversal. Earlier accepted western functional evidence is reused.
