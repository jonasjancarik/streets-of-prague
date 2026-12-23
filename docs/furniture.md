---
read_when: Changing inferred benches, bins or courtyard planters, OSM's mapped street furniture, their tile-worker placement, collision or rendering.
---

# Park and courtyard furniture

The game adds sparse wooden benches and green bins beside mapped paths in parks
and gardens, and small stone planters in mapped courtyards. These are plausible
scenery inferred from land use, not a survey of actual furniture. Unmapped gaps,
forests, sports areas, parking and paved squares remain empty of these objects.

`src/map/furniture.ts` generates them once in the land tile worker, after trees.
Every candidate comes from a 14 m map-fixed lattice with its own seeded jitter.
Park/garden candidates have a 45% acceptance chance and need a nearby real
ground-level footway, path or pedestrian route; 22% are bins. Benches are moved to
1.9–2.2 m beyond the mapped path edge, facing the path; bins use a 1.7–2 m setback.
Projected points must stay in the middle 64% of their original lattice cell to
preserve spacing. Half-metre raster cells check the resulting footprint. Courtyards have
a 25% chance and receive only planters, including closed courtyards. All these
chances precede clearance rejection, so actual density is substantially lower.

The padded footprint must remain entirely on its supported surface. Road polygons
and mapped walk lines, all building footprints and landmarks, water, bridge/tunnel
structure outlines, fences, walls, passages, tree crowns and surveyed lamps exclude
placement. Building margins also keep scenery away from unrecorded doors. No point
sampled under the footprint may differ from its centre height by more than 16 cm.
Missing terrain or an unavailable lamp survey disables furniture. The survey fetch
has a three-second deadline and an abort signal; its cached outcome stays unchanged
for every tile in the world, even if a response arrives late. It cannot hold up map
loading indefinitely. Older maps without courtyard/park/path evidence receive no
invented substitutes.

Every square surface, including `square` for paving slabs, excludes furniture even
when it overlaps a park. Grass inside a named square depends on corrected surface
data: the pipeline must trim the general place outline around explicit green and
water, as in surface commit `5efe19e`. The furniture reader cannot distinguish those
outlines from explicit slab paving in the shared `square` field.

Candidates stay 12 m inside their tile, avoiding duplicate placements and overlaps
with tree crowns across seams without consulting neighbouring tiles. This leaves a
visible strip without inferred furniture at tile edges; it is a conservative tradeoff
until the pipeline supplies a stable halo of blockers. Placement is deterministic for
the same tile geometry, tree instances and map projection, regardless of load order.
It is not expected to stay identical across map rebuilds or a different area's origin.

The overhead benches, bins and planters use 108, 36 and 84 triangles. At pedestrian
height the bench has chamfered timber slats on cast supports, the litter basket has a
recessed liner, and individual sprays of leaves rise from the planter. Each kind uses one
draw per populated tile. The survey's standing hydrants and phone boxes are left out: the
standing model looked American, and Prague's hydrants are mostly underground (their
covers are drawn with the street's ironwork); nearly all its phone boxes were removed in
the early 2020s. The kinds have names (`KIND` in `src/map/furniture.ts`). Switching cameras reuses the instance placements. The street models share a
single surface atlas, loaded on first use in the street view.

The worker stamps the solid footprints into the existing collision grid before
parking. `&nofurniture` disables generation and collision for baseline comparisons;
hiding meshes only measures rendering cost.

Bins, the 1100 l containers, benches, poster cases, glass bells, bike stands, parking
machines and street cabinets can be knocked loose (`KNOCKABLE`, plan 040). For those the worker also notes which grid cells only they
made solid (`looseCells`, cell → what it was and which pieces). On the main thread
`src/looseFurniture.ts` keeps each standing one as a rotated box. A car closing on one
faster than its kind's `tough` frees its cells and throws it, and from then on it's a
rigid box: it tumbles on its eight corners against the ground, bounces off walls, and
sleeps once it's still. It's drawn by rewriting its own instance matrix in the tile's
mesh, so both cameras show it, and it's back in place when its tile loads again. Each
kind has its mass, how hard it's fixed down, its crash sound by material, whether it
rolls on castors and what it spills (`MAKES`); the spill is thrown by `Debris.spill`.
Once loose, a moving piece is tested against the cars near it (`LooseWorld.cars`; a
traffic car counts as immovable) and once a frame against the other pieces. main.ts
puts every loose piece in the obstacle hash as kind `piece` (`looseFurniture.each`):
traffic passes it like a parked car, walkers and officers step round it, and trams
ignore it and shove it aside (`sweep`). Traffic cars shove what they touch (`brush`).
Someone on foot shoves loose pieces and knocks over the kinds with a `kick` speed
(`kick`). The rest of the furniture is static. `scenarios/furniture-knock.ts` and
`scenarios/furniture-aftermath.ts` check it.

Sign posts go over like the lamp posts (`src/signFalls.ts`). The worker writes a traffic
sign's or direction plate's post into the grid under its own owner number in `looseCells`
(`POST_OWNER` and its index in the tile's `signPosts`), and gives each part of the merged
sign mesh its range of vertices (`mergedArrays`: `ranges`, `postParts`). Each post is a
`Post` in `src/posts.ts` with a `reach` of 0.5 m, where the grid stops a car. Knocked
over, it frees its cells (`looseFurniture.release`) and its part of the mesh becomes a
loose body (`looseFurniture.launch`: a box round its vertices, thrown by the blow), whose
pose moves those vertices in the mesh each frame it moves. A gantry's posts stay fixed. A
stop's sign (`src/stopSign.ts`) is a post while it's shown, and knocked over, a body
that moves the whole sign (its matrix). A lamp post (`src/lamps.ts`) is a body the
height of its pole, and the lamp is drawn where it has moved it (`Post.moved`); a tram
wire's pole (`src/wires.ts`) is the same, a 400 kg body whose own mesh follows it, its
span wire gone (`Post.loose` names its body, dropped with the tile). A café's
chalkboard is drawn in its wall's close-up mesh (`map/streetFacade.ts`, `boards`: its
foot and its runs of vertices), and is a light post only while that mesh is shown.
`scenarios/sign-knock.ts` checks all three.

Young and small trees snap the same way (`src/treeFalls.ts`). The worker's `stampTrunks`
picks them (`SNAPS`, `YOUNG`, `SMALL_CONIFER`), notes their trunk cells in `looseCells` as
`TREE_OWNER` and the tree's index, and lists them in `breakableTrees` with the ground,
how hard they are to snap and the reach of their cells. Snapped, a tree's cells are
freed and its instance matrix in the tile's trees is turned about its foot as it falls;
`TreePool.refresh` copies the tile's trees into their pages again (from above, or sorted
again into street trees and far crowns close up). Shrubs are flattened rather than felled
(the last number in `breakableTrees`). `scenarios/tree-snap.ts` checks it.

A stop shelter's glass (`src/shelterGlass.ts`) is the shelter's outline in the grid. The
main thread finds each tile's shelters as the roofs job does (`shelterOf`), and a car
closing on one faster than 3 m/s frees the outline's cells, except round the posts and
the light box, and throws its crumbs (`Debris.spill('glass')`).
`scenarios/shelter-glass.ts` checks it.

## Mapped street furniture

Along the streets the furniture is OpenStreetMap's, where it stands on the map:
litter bins, benches, bike stands, pay-and-display machines, bollards, post boxes,
recycling containers, street cabinets, advertising columns, poster cases, drinking
fountains and Stolpersteine (`pipeline/build_street_furniture.py` → `street-furniture.json`,
about 64,000 items in `praha`; `src/mappedFurniture.ts`). Inferred park benches and bins
within 12 m of a mapped one of the same kind are left out. Stolpersteine lie flat and
stop nobody (`FLAT_FURNITURE`). A bike stand of `capacity` n becomes a row of
n/2 inverted Us; a collection point one container per kind it takes, in Prague's
colours (green and white glass bells, blue paper, yellow plastic, orange cartons, grey
metal); a mapped row of bollards one every 1.6 m. The pipeline turns each item square to
the nearest mapped way, its local +z towards it. The main thread loads the file with the
lamp survey's three-second deadline and hands each tile the items whose points are in
it; the land worker leaves out those inside a building or on the game's carriageway
(`mappedSpots`, `src/map/furniture.ts`). A post box mapped within 1.2 m of a building
hangs on its wall instead of standing on a post. They share the furniture kinds'
instancing, collision and overhead blocks; the models are in `src/furnitureModels.ts`.
Without the file a map has only the inferred furniture.

A surveyed tree standing in paving (no mapped green under it, and a road within 7 m or a
paved square round it) gets a flat cast-iron grate round its foot (`treeGrates`), tilted to the pavement's slope.
The native game goes further (`Paved` in `furniture_placement/placement.rs`): a scrap of
surveyed green up to 12 m² is the hole a street tree stands in, not a lawn, and trees in a
mapped pavement or in the carriageway's edge count too, about 21,000 in all. The grate lies square
to the hole or the kerb, is up to 1.6 m wide as the hole is, and stops at the kerb. Its
model, rings of slots in a square frame, is `assets/furniture/grate.py`. Beside a kerb it
stays behind the stone: it moves up to 30 cm off the trunk or is smaller, and a tree with no
room even for that has none. No grass or bare roots grow over it.

The traffic signs, including the one-way streets', are `docs/traffic-signs.md`.

### Street props in the Rust game

`sop-world/src/native_bins/street_props.rs` places citylights, advertising columns,
roadworks, skips, shared scooters, household bins and scaffolding where the survey has
none, and hangs painted adverts and hoardings on bare gables that the building shell
reports. It walks the kerbs of a tile, measures the free pavement behind them, and lets
each family pick one place in a cell of its own size; chances fall with the distance from
the centre. Everything stays 9 m from the ends of a street, 5 m from crossings and clear of
other furniture, lamps and trees. Larger pieces stand on the standing raster and in physics
as `Kind::StreetProp`.

Mapped cafés and pubs put out tables for two and a chalked menu (`Placer::terrace`). Their
places come from the close walls (`Wall::frontages`). The row stands along the kerb, so the
door and at least a metre and a half of pavement stay free; where that doesn't fit, there is
none. These pieces are only drawn. Empty kegs wait at the kerb in front of houses that sell beer.

Drawn stop shelters are dressed from the same bank (`street_props/shelter.rs`): frames, glass
and roof in bays of about 1.5 m, stretched to the surveyed length, with a bench, timetable,
departure board and a lit poster where the old lightbox stood. `stop_shelters` still owns the
place, the collider and the breaking glass; `Receipt::shattered` hides the panes of a shelter
that was hit. Its own plain parts are drawn only where no furniture is prepared.

Cabinets, parking machines and free-standing post boxes can be knocked over, so
`furniture_benches` keeps their poses. `furniture_bins/solids.rs` picks a make and a level for
each and draws them from the props' bank.

`street_props/estate.rs` puts carpet-beating frames and washing lines on mapped lawns and
yards beside houses that people live in, and concrete tables, sandpits and climbing domes
between blocks of six floors and more. They stay 9 m from streets and off the paths. The
washing, the frame's rug and all small print (timetables, plates, tags, torn notices) are the
cells of `assets/street-ads/details.py`, the lower half of the second poster sheet.

`assets/street-props/build.py` builds the meshes in Blender: one indexed bank of 20-byte
vertices, with a full, a middle and a plain level for each model (small ones have no middle).
`assets/street-ads` builds the two poster sheets, and `materials.py` packs the CC0 scans
(coated steel, zinc, brushed steel, plastic, rubber, timber, rust, sand, granite, concrete, cloth, card,
chipboard) into two more: colour and roughness, relief and shade.
`sop-render/src/furniture_bins/props.rs` draws the bank with one draw per model and level.
A vertex carries a print's slot or a material; `props.wgsl` lays that material's scan over
the piece from three sides at its true size, then adds dust, sun and scuffs that differ from
piece to piece. `eye_relative.wgsl` works out depth from the eye, because a plain matrix
loses centimetres 5 km from the middle of the map and thin parts would show through.

`compress.py` then packs these sheets and three older furniture finishes into
`rust/assets/furniture-sheets.bc`, a quarter of the memory; run it after `materials.py` or
`street-ads/build.py`. Cards that can't read blocks, and the web, get the pictures at half
size (`furniture_bins/sheets.rs`).

Lit posters add their light to the lamp bank after the trams'. So do the windows of the
mapped shops (`ShopLight`), each in its trade's colour until its shopfront goes dark: the
nearest 160 within 150 m light the pavement, the walls, cars and people. Anything new that lights the
street needs a name in `PoolFamily`, so that the lamplight shadows walk its list as well.

To look at a model without the game, run `uv run --with wgpu --with numpy --with pillow
python assets/street-props/preview.py out.png Skip --night`. It uses the game's own shader.
`build.py --draft DIR` writes the bank to a folder that `preview.py --draft DIR` reads.

Family houses have street fences (`villa_fences.rs`). The survey
has almost none of them, so they are planned from the plots of family houses: the part of a
plot's edge that faces a street with no house, path or other plot in between, with a gate where
the map has one. `QUARTERS` lists the villa quarters built between the wars and what each one
leans to; everywhere else there are welded steel panels, wire, split concrete blocks with planks
and some of the older kinds, and about a quarter of the streets keep only what the map has. Laths on brick, clinker,
concrete or marlstone suit the garden colonies, wrought iron between rendered posts suits
Bubeneč, Troja and Hřebenka, and bars or woven wire suit Baba and Barrandov. Kind, paint and age
are made up; most neighbours within about 110 m share a kind. Bays are 2.6 m, stretched to fit, stand level and climb a
slope in steps. A hedge that the map has on the plot's edge moves 0.6 m into the garden, and a
mapped fence there is left out. The models (`assets/street-props/fence.py`) stand over plain
walls and posts that belong to the tile, which are what stops people and cars and what shows
further off. Their gates stay open and they don't break. A letter box hangs beside the gate.

`street_props/planting.rs` plants the front gardens behind those fences: borders in four kinds
along the inside, rows of arborvitae, ivy or roses over some bays, and a rockery or a large
rhododendron on some lawns. About a quarter of the gardens keep a bare lawn. Older fences come
with roses and perennials, later ones with conifers. All of it is made up. The models
(`assets/street-props/planting.py`) are cards cut out of the plant pictures in the last third of
`street-ads-b.webp` (slots 104 to 119), which `assets/street-ads/plants.py` packs. Flower colours
come from the piece's design number, the season from the calendar. The lawn's own grass stays off
the dug earth (`bed_at`).

`street_props/garden.rs` puts a modelled shed over every surveyed one, stretched to its size,
and a greenhouse, trampoline, pool, firewood, beds or washing on the grass of some family
gardens, at least 9 m from a street. Those are made up. `assets/street-props/garden.py` has the
models. Painted timber, brickwork and rubble are materials 22 to 24 of `props.wgsl`.

`assets/review` makes a catalogue of the newest pieces that opens in a browser: `export.py`
takes the models out of the game's banks, `pieces.py` adds texts and pictures.

Run `node scripts/check-furniture.mjs` for deterministic placement, seams, clearance,
slopes and density. With Vite running, `node scripts/check-furniture-browser.mjs
http://localhost:5203/` exercises real raster exclusions, land-worker transfer,
collision, shared models and instance disposal in Chrome. The usual typecheck/build
remain applicable. The camera and map
provenance of the initial visual check are in the local working records (`docs/evidence/`).
