# Native Source street detail

## Saturday market counters

During the market season, visit Náplavka on Saturday from 08:00 to 14:00.
The produce stalls have enamel dial scales, the baker has paper bags and
the flower stall has a watering can. The chalk prices are illustrative.
These fittings share the original stall draws and appear only at street
level. The overhead tents, shop displays and market collision cells stay
the same.

`node scripts/rust-generate-markets.mjs --check` verifies the offline
Chrome bake. Omit `--check` to regenerate the bank. The four detailed
stalls use `scripts/rust-market-counters.mjs`, which keeps their bounding
boxes fixed and packs the cards under the stall titles. Update the mesh
counts, byte length and digest in `sop-world/src/terraces.rs` after edits.

## Café tables and stop shelters

On summer terraces, approach a table on foot to see a folded menu, a small
terracotta flowerpot and, on some tables, two coffees with saucers and
teaspoons. The pot shares the menu's vertex range. The position of
the parasol determines which tables have cups. The renderer groups the
closest tables by setting and draws a different length of the same mesh
for each group. It reuses the furniture atlas, shadow pass and limit of 24
close tables. Overhead views retain the bare tables. Run
`node scripts/rust-generate-terraces.mjs` to rebuild from the original
chairs and canopy plus `scripts/rust-cafe-settings.mjs`. The generator
checks the original geometry before writing the compressed payload.

The shelter at Na Bělidle, Anděl, shows the slatted seat, steel feet,
backrest and underside of the overhang. The fittings use each mapped
shelter’s local axes and the original seat footprint. The roof projection,
advertising surfaces, posts and breakable pane keep their old shapes.
The extra faces share the existing shelter chunk.

## Baskets, drinking fountains and bollards

The timber baskets on Haštalská have curved red PRAHA plates, brass studs
and slotted cigarette snuffers. The plates and snuffer follow the basket
when it rolls. At U Obecního dvora, look for a blue push button and drain
on the upper drinking fountain and a paw marker above the low dog bowl.
The taps and water are decorative. These are original designs for the game.
The map supplies the furniture locations.

The tile worker checks that each bowl projects onto clear ground beneath
the tap. It skips sites beside obstacles or steep drops. The renderer
draws basket fittings within 24 m and fountain fittings within 34 m, using
up to 48 extra poses from the existing buffer. In a native capture,
`bins.gpu.frame.fittings_visible` lists the basket count first and the
fountain count second. The cast ribs and brass collar on each bollard
share the existing street mesh and draw call. All three fixtures keep
their original collision shapes and overhead models.

## Dirt and wear on the ground

`sop-world/src/ground_relief/cues.rs` bakes one RGBA texel per half metre for each tile: distance to the kerb (and which side), distance to a house wall, people or parked cars against trees, and distance to a lane centre. It takes 1 MB per tile. The renderer keeps all tiles in one read-only storage buffer, because the ground shaders already use the sixteen images a stage may have. Tram, river, GL and browser shaders go without it and get plain ground.

`rust/shaders/street_grime.wgsl` turns the cues into marks, shared by asphalt, setts, mosaic, slabs and road paint:

- asphalt has darker, smoother wheel paths, a few single cracks (some filled with bitumen), rare patches of hairline net cracking under the wheels, and oil under parked cars
- grit, leaves and moss gather at the kerb; damp and moss follow the foot of a wall; gum and spills lie where people wait
- puddles prefer the gutter and the wheel paths
- paint wears off where wheels cross it
- pieces of mosaic are relaid in another tone, or filled with asphalt.

Weeds are real tufts: `ground_relief/weeds.rs` lists places in the joint between kerb and gutter and at the foot of house walls, and the grass near the player plants them, low and dusty, with two added to their tone so that the shader can tell them from lawn.

Each mark fades out before it gets smaller than a pixel. From above only the broad tone, the mends and the wheel paths remain.

Mends are geometry: `land_use/mends.rs` lays trenches, relaid lanes, pothole squares and a surveyor's spray marks in the street wear layer. Half of the trenches have an arm to a house, crossings are often cut askew and some squares are L-shaped. The one spare value of its vertices holds a tone and the distance to the sawn edge. About half of the mapped manholes on asphalt, fewer on setts, sit in the square cut when their frame was reset. On about a third of the busier two-way streets the dashes of an earlier middle line still show beside the present one, worn pale or blacked out.

The close castings (`street_ironwork/ironwork.wgsl`) are polished where the pattern stands proud, with rust and soil in the hollows. Each cover has its own age from its position, and a gully shows a dark shaft under its bars.

Kerbs (`kerb_stone.wgsl`) are drawn stone by stone: uneven lengths, own tone, split faces, bush-hammered tops, broken arrises, tyre rubber and soil in the joints. Beyond about 3 km from the centre more and more stretches are cast concrete. Slabs, concrete, kerbs, fresh and old asphalt each have their own dry roughness and take up water differently. In front of the kerb many asphalt streets have two courses of setts (`land_use/kerb_row.rs`), in most blocks near Staroměstské náměstí and few on the outskirts. They lie in the street wear layer, whose one spare value then holds their direction and the place across them. Kerbs of tram islands use the same stones, without the broken arrises.

From above, a sheet that is only drawn into the depth buffer hides tunnels under the ground (`land_use/depth.rs`). It follows the surveyed ground everywhere except in squares over a tunnel, which keep the coarser height so that the tube stays hidden; where it stood above the ground it left holes in the paving.

Cellar lights (`land_use/cellar.rs`) lie in the pavement at the foot of about half of the older houses in the inner city: iron bars, a pierced plate or glass prisms, one kind to a house, only where the map has a pavement. They are also part of the street wear layer. They do not know where the doors are, so some may lie in front of one.

Up close each surface is worked out stone by stone in its shader: asphalt has rounded chips of three sizes sunk in bitumen, setts are hewn cushions of speckled granite, each at its own tilt, and mosaic is split cubes in wandering rows, some replaced and a few missing. Slope and gloss come from the same shapes, so low sun and rain pick them out. Joints fade into their mean by the width a pixel has across them, which keeps the distance quiet. That width is measured across each joint, not over the whole pixel: at walking height a pixel is ten times as long as it is wide, so courses and arcs still read at 20 m. Judge changes against the same view rendered at four times the size and scaled down, not by how little moves between frames. Low ground quality leaves out the crystals, hewn outlines and small dirt.

About half of the streets with setts have them in arcs, chosen by the laying angle of the street (`native_setts.wgsl`). The others have straight courses across the road.

## Pavement rubbish

Things people drop lie where they would drop them: cups, cans, napkins, cigarette ends and now and then a pizza box around bins; bottles beside glass containers; tickets and leaflets where people wait for a tram; tied bags near dog-bag posts. A sack or an open carton stands by some paper and plastic containers; at Haštalská, look inside the carton for two uncapped bottles and a folded newspaper. The tile worker tilts each piece to the slope. Knocking a bin over leaves the litter in place. The pieces are decorative and have no collision.

A tile has at most 192 of them and a view draws at most 112. Sacks and cartons disappear beyond 42 metres, small pieces beyond 8 to 18. Overhead views and deep snow hide the whole set. See `sop-world/src/native_bins/rubbish.rs` for placement and `sop-render/src/furniture_bins/rubbish.rs` for the meshes.

## Vegetation

The existing Source atmosphere profile now connects `streetDetail` to all three
street families: retained hedge skins/cards, photographed grass, and curled
broadleaf litter. Base lawn/hedge geometry and every physics/support owner remain
unchanged. The Graphics → Surfaces row uses the same keyboard, controller and
published-pointer commands, writes Source `graphicsCustom.streetDetail` only
after the complete owner is available, and preserves unrelated/unknown settings.
The whole preset, global look, ground spacing and browser detail gates remain open.

## Genuine producer and view

The pure World generators port `src/streetGrass.ts` and `src/streetLitter.ts`:
6m grass cells, 1,656 attempts, 24m reach/40m forget, the exact private per-cell
stream and 32-attempt yields; 3,600 leaves, 22m reach/4m refill, independent Source
mulberry32 per candidate, grouped broadleaf selection and the 17-point heart/maple
fans. Native uses the same 1ms/.75ms wall-time slices only at actual picture
preparation, never accelerated fixed steps. Source season.turn, park palette,
weather, visual time and normalized wind feed the receiver shaders. Eye/TPV and
tilted Photo use the existing street predicate; overhead and underground do not
show the family. Source grass/litter receive sun/moon/lamp/cloud light and fog;
they do not cast shadows, matching the authored meshes.

Queries consume current playable, exact-map World/sound/grid/fence/water inputs.
Cross-tile standing fence queries retain the Source .1m plus .4m hedge test.
Unknown indexed floor/context pauses without consuming a grass attempt; leaf
seeds are independent. Known absent positions stay blocked, and an absent edge
height rejects that cosmetic candidate without fabricating a floor. Invalid
Source/authentication errors remain explicit. No gameplay random state, actor,
collider, navigation path or second movement loop is introduced.

The existing accepted Zborovská/shrub route reaches
[-52.403986013534166,-257.16448549121236]. Actual 2_1 has three nearby lawn offers,
three dtm_green offers and five nearby raw tree offers; actual grouped standing,
footing/grid and sampler receipts still decide placement. The unchanged
`grass-blades.webp` is 229,754B, SHA256
`a776c916de5b5e3132164435ecfdb449f350dcc3295be7f4b2c54bf5e475ed2b`,
1024×512 RGBA with a complete 2,796,204B sRGB mip chain.

## Ownership and invoices

Each actual map Cache prepays a 16MiB cold photo/decode/upload ceiling and the
explicit shader/handle/Native record/49 Weak-World invoice. After real decode and
GPU acknowledgement, the SAME exclusive CPU loan shrinks to actual retained mip
capacities plus128B ownership; recovery reuses those pixels without re-decoding.
Weak witnesses retain no deep World geometry and their possible inline World
allocations are charged. Actual scene epoch replacement clears the old family;
ordinary same-scene GPU recreation retains accepted deterministic recipes.

Grass retains exact 80B rows: shared centre/blade, four final f32 corners, and two
final U coordinates. Fixed quad indices and44B vertices are expanded directly into
a mapped GPU buffer. A full cell is132,480B retained card heap instead of311,328B
vertex/index heap. The conservative225-cell bound retains29,808,000B, versus
70,048,800B; no Source cards or cells are clipped. Litter retains224B per leaf,
including its original f64 parameters and19 accepted real heights:806,400B maximum
instead of4,147,200B vertices. The exact Source normal/f32-cast order is regenerated
without ground queries, using one fixed18-vertex stack chunk. There is no full
CPU upload/repack Vec. Existing pure sampler checks compare the complete expanded
byte/order stream with the former deindexed producer inside cfg(test).

Before optional new CPU admission, the existing actual Source worker recipe is
kept free (subtracting only the real already-funded idle/lent loan). Required
Source work cancels unpublished fills; accepted visible detail is retained.
Empty findings invalidate on Source revision; accepted nonempty grass retains its
sampled heights until Source's forget distance. Stale/distant litter is hidden
while refilling, with its old bank and charges retained until replacement.

The SAME World512MiB GPU admission prepays6,326,904B for the texture, immutable
367,200B leaf fan index and48B weather frame, including cold/recovery staging.
Each real geometry candidate separately prepays target plus mapped/Queue overlap
while old accepted resources remain charged. Full grass upload is311,328B;
full litter upload is4,147,200B, below the existing4MiB actual-picture bound.
At most one geometry publication occurs per picture. Device scopes pop LIFO;
publication follows actual acknowledgement. Failure keeps old banks; an
unacknowledged device is destroyed before its candidate loan can release.
Recovery adds its real staging loan and restores the retained geometry. The
World admission is not a claim of an overall renderer/driver memory cap.

## Focused checks and practical route

Lane checks: affected Rust parser, Node syntax, actual authored-photo hash and
actual Home raw-data preflight. The unchanged Source generators were executed
CPU-only for the same two bounded sampler cases:1,656 grass cards and935 leaves.
Their ordered float-byte FNV64 values are d6e98a7128e781f8 and002ddc0f5ca42909;
these are Source receipts, not a cross-platform floating-point promise.

Root owns actual Rust declarations/unit/Naga/device/performance checks. Focused
filters: World `street_vegetation::tests`, App `street_detail_`, Render
`authentic_receiver_only_street_family_validates` and the explicitly ignored
`actual_source_grass_photograph_has_complete_authenticated_mips` actual asset case.
The ordinary extension is:

```
node scripts/rust-standing-variants-smoke.mjs --street-detail --binary=PATH
```

It reuses the real walking/contact route and Eye/TPV/top pictures, toggles the
actual Surfaces chip through published pointer rectangles, proves off draws and
Source persistence without moving paused bodies, and checks grass/litter draws
and retained recipes through its existing paused GPU recreation. It adds no
lifecycle framework or new position injection. Actual device appearance and
alpha/per-pixel cost are unqualified until Root's serialized run/review.

Required follow-ons remain prepared ground_fine/ground_flat replacement,
remaining global look and dry tread/sheen consumers, full quality/population,
Auto and browser counterparts. This family does not unlock whole presets.


## R71 actual litter station correction

Failed ordinary receipt1796460914449-7808 is preserved. Its shrub endpoint had healthy complete grass, no error/hold/refusal, Source day339 (turn1) and a completed empty litter bank. The old audit labelled all nearby raw trees as broadleaf; the five nearby mapped offers are actually raw Source kind1 conifers. They do not prove litter readiness. The nearest bounded prepared rows at that endpoint are shrubs/conifers; the runtime must be permitted to produce zero leaves there.

The same existing route now visits the real southern service footway1295555724>1295555726>0 beside actual2_0 deciduous offer[-48.3,-311.2]. Its authenticated nearest point is[-48.76794289083743,-307.1704054051474],4.06m from that offer. This raw offer alone still proves nothing about admitted litter: the existing World standing case now prepares the same2_1/2_0 pair, checks genuine grouped matrices/yearly and actual occupancy/water/finite-curvature floor, and requires positive accepted leaves at the station. Actual execution remains pending Root.

The ordinary --street-detail route requires that actual prepared deciduous row, positive current litter, true draws at Eye/TPV and top exclusion, ordinary pointer off/on persistence and the single paused positive-litter GPU recovery there. It then uses ordinary walking back to the original grassy shrub endpoint, keeps real contact/flattened views and grass assertions, and accepts legitimate zero litter under conifers. The unchanged standalone shrub mode keeps its original flattened-tree recovery. No production vegetation/season/ground/RNG change is made; device/appearance and the positive-station claim remain pending Root's execution. No new corpus or lifecycle framework.


## Reviewed bounded runtime phase, 5 December

The separate `docs/evidence/rust-native-street-detail-accepted-phase-20261205.json` records eight reviewed Eye/TPV/top/off/recovered views, genuine1122 leaves, grass/hedges, ordinary off/on Source preferences and held GPU recreation. Parent1796466164510-22728 remains failed on the later ordinary return-walk obstruction; no whole-case pass is claimed. Recorded bright service-kerb appearance remains under investigation; the CPU ownership ray is diagnostic, not appearance acceptance.
