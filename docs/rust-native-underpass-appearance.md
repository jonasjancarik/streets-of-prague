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
