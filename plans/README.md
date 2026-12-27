# Implementation plans

Reviewed 27 December 2026 against `rust-rc` at `7dbbce8f5` and the local working tree.
For the original browser plans through 041, use the historical implementation
and local `main` at `dc5366c3c`. Completion there does not establish Rust parity.
The tables give the latest assessment. Dated results below preserve the original
measurements. DONE IN CODE leaves verification open. Release claims refer only
to recorded releases.

## Completed plans in native and browser Rust

The largest confirmed gaps are in the browser build. This review found no major
gameplay feature clearly absent from native Rust among the completed plans.
It checked code paths and existing evidence. Gameplay, visuals and performance
were not retested. See the [detailed review and suggested checks](rust-parity.md).

| Plan | Native Rust | Browser Rust (Wasm) |
| --- | --- | --- |
| 002 · Money | Paid taxi rides and shared bikes implemented. | Wallet, tickets and inspector present. Shared bike rentals missing. Taxi ordering and fares unconfirmed. |
| 006 · Firefighters | Dispatch, water cannon and firefighter job implemented. | Fire assets present. Dispatch, cannon controls and job integration unconfirmed. |
| 013, 014, 018, 030, 031 · Ground and sports surfaces | Surface layers, court materials and narrow-road rules implemented. | Basic paving and narrow-road rules present. Native ground materials missing. Check courtyard finishes, verges and court colours separately from markings. |
| 017, 026 · Trees and woodland | Woods and simplified shadows implemented. No equivalent found for `?treeShadows=full`. | Native standing-tree setup missing. Check canopy and shadows in play. |
| 023, 027 · Seasons and grass | Season selection and grass drying by surface implemented. | Prague date and saved seasons work in code. No season picker found. Seasonal ground shading lacks the native material pass. |
| 028 · Roofs | Compare atria, parapets, equipment and solar panels against the original. | Roof rendering present. The same visual checks remain open. |
| 032 · Parked cars | City parking implemented. Measure reuse of unchanged car transforms. | Citywide parked-car population missing. The player's parked vehicle has a separate implementation. |
| 033, 034 · Signals and lanes | Changed signal buffers and on-demand lane preparation implemented. | Lane logic shared. Signal display still needs verification. |
| 035, 036 · Streaming and pause | Verify tile selection reuse and zero physics steps during modal pauses. | Same checks pending. |
| 037 · Car reflections | Live street reflections available with the relevant graphics settings. | Area panoramas present. Live street reflections missing. |
| 038 · Bus timetables | Platform departures and scheduled line 227 implemented. | Ordinary buses run. Timed 227 dispatch and scheduled calls on the live board are missing. |
| 040 · Movable furniture | Impacts, kicks, spills and pedestrian avoidance implemented. Check object coverage and police and traffic reactions. | Loose objects excluded from the physics step. |

## Plan status

| Plan | Scope | Status |
| --- | --- | --- |
| [001: Transition to TypeScript](001-transition-to-typescript.md) | Browser `src/`, entry page, compiler gate, documentation | DONE (local) |
| [002: Money](002-money.md) | 10 000 Kč wallet, paid taxis, PID tickets, an inspector who chases you, shared bikes, HUD | DONE |
| [003: Cloudflare deploy](003-cloudflare-deploy.md) | App as a Worker with static assets, map data in R2, mbxp kept alongside | DONE (streetsofprague.com main; beta on mbxp) |
| [004: Missions and factions](004-missions-and-factions.md) | Mission engine and odd jobs, factions with reputation and turf, story missions; several questions still open | PARTIAL · Jobs, saved reputation, district affiliation and reputation gates merged (`919a875e1`, `main:src/factions.ts` and `jobs.ts`). Faction actors and story chains remain open. |
| [005: Roofs and colours from the photo mesh](005-roofs-and-colours-from-the-photo-mesh.md) | Real wall and roof colours and roof materials measured from IPR's photo mesh, mansards with windows, detected roof windows, dormers and chimneys | MOSTLY DONE (in main: `mesh_colours.py`, `roof_details.py`; measured for the whole city on 1 October; wall coverage about 42 %, neighbour-borrowed wall colours, bay-aligned mansards and chimneys, styles by building age and roof clutter merged on 6 October; roof windows re-detected on 7 October with about a third of finds still false; shaded walls stay borrowed) |
| [006: Firefighters](006-firefighters.md) | Fire engines called to burning cars, crews putting out wrecks, blue lights and sirens, traffic giving way, the player's water cannon, a firefighter job | DONE · All four phases merged, including the job in `919a875e1`. Rust also has `sop-core/src/fire_mission.rs`. |
| [013: Fill the beige ground](013-fill-the-beige-ground.md) | Squares' surfaces from OSM, an asphalt-grey pavement palette, and DTM courtyards and green | DONE · Phases 0–3 merged. Phase 4 delivered under 014, with classification limits documented there. |
| [014: Identify courtyard surfaces](014-classify-courtyard-surfaces.md) | Deferred photo classification within DTM courtyard outlines | DONE in main (courtyards classified with the plain ground; the material model is open) |
| [018: Simplify paths and pavements](018-simplify-paths-and-pavements.md) | Remove duplicate walking ribbons while preserving real paths and contrasting surfaces; tidy shapes and use surveyed pavements | DONE IN CODE · All phases merged, including surveyed pavements and tidier paths (`b4b11ee31`). Extra ground layers still need timing and broader visual checks. |
| [019: Move the crowd into a worker](019-move-the-crowd-into-a-worker.md) | Pedestrians walk in a worker of their own; the main thread keeps the roster, collisions and drawing, and scenarios run the same code inline | SHELVED (built on `worktree-crowd-worker`; no gain on the M5 or the Pixel 5) |
| [020: iOS and Android apps](020-ios-and-android-apps.md) | The website's build wrapped with Capacitor for iPhone, folding iPhone, iPad and Android: sound that survives the silent switch, the map streamed with an optional download for offline play, the game and map updating without a store release, frame rate above 60 where allowed | PHASES 1–3 AND ANDROID (6) BUILT on branch `ios-app` (21 commits, unmerged; the result is recorded in the plan on that branch); real-device checks, phases 4, 5, 7 and 8 open |
| [021: Countryside generated in the browser](021-countryside-generated-in-the-browser.md) | Past the edge of the built map, tiles the browser makes itself from OpenStreetMap vector tiles: roads, land, buildings, later hills; joined to the built map without a step in the road | IN PROGRESS: step 1, the prototype (`?countryside`), is in main; steps 2–4 (the join, behaviour past the edge, hills) are in main too, all behind the flag; step 5 (bridges and tunnels) and the credits in the game open |
| [024: The game on play.streetsofprague.com](024-game-on-play-subdomain.md) | The game and its `/api` move to `play.streetsofprague.com`, the homepage in `site/` takes the root as a second Worker, saved games and settings follow the player, old links to the game keep working | DONE (live since 8 October 2026, v0.5.5: the root redirects to `play.`, no handover of saves, homepage offline) |
| [023: Seasons](023-seasons.md) | A fixed game date; seasonal trees, ground, fields, hedges, light, weather and birds; season choices on the start screen | DONE IN CODE · Steps 1–4 released in v0.5.2. Ground timing, tree pool and phone checks remain open. Later features are optional. |
| [037: Cars that mirror the street](037-cars-that-mirror-the-street.md) | Car paint and glass reflect a scene: a reflection shader for every tier, a band of surroundings from Codex-made street panoramas by kind of area, and a reflection probe of the real street on Ultra | DONE (27 October 2026) |
| [038: Bus timetables](038-bus-timetables.md) | Scheduled departures by platform, then a scheduled spawning pilot on line 227 | DONE FOR PILOT · Board `17ac12eb6`, scheduled 227 `0209fc13e`, map release `bee32dda8`, Rust trip progress `cb5476717`. Wider rollout and remaining edge cases are separate. |
| [039: Street detail in first person](039-street-detail-in-first-person.md) | Small objects at eye level from comparing first-person frames with street panoramas: kerbside furniture, wall attachments, paving, street life; phone boxes removed; tiers for each | PARTIAL · Removals, house numbers, mapped furniture and shop details built. Later work includes tactile paving (`d00344804`), lit advertising and roadworks (`47fe0d2bb`). Inferred cabinets and dogs remain unverified. |
| [040: Knockable furniture, own physics](040-knockable-furniture-own-physics.md) | Bins, containers, benches, poster cases, glass bells, bike stands, parking machines and cabinets come loose when hit and tumble as rigid boxes in a small simulation of our own; sounds by material, bins and bells spill; pieces hit cars and each other, traffic and people go round them, kicked on foot | DONE FOR PHASES 1–3 · Merged with additional breakable objects and falling poles. Swinging lids deferred. |
| [041: Knockable furniture with Rapier](041-knockable-furniture-rapier.md) | The same with the Rapier physics engine: a patch of static world built round moving pieces, cars as kinematic proxies, pieces that stack and hit each other | NOT NEEDED FOR NOW (040 was built instead) |
| [042: Complete Rust port](042-rust-engine-port.md) | wgpu, native TPV first: Újezd MVP at Stage 2, native performance at Stage 3; Rapier physics foundation with driving migration later, Physical only; browser Wasm remains secondary with independent gates; [engine architecture](../docs/rust-engine-architecture.md) | IN PROGRESS · Rust replaced TypeScript for native and browser builds (`f1c9c59ad`). See the [milestone ledger](../docs/rust-port-status.md). Full gameplay parity and browser qualification remain unverified. |
| [043 · Rust performance from pavement to skyline](043-rust-city-performance.md) | Frame stalls, pedestrian queries, offline city data, predictive streaming and visibility from street level to helicopter flight | IN PROGRESS · Indexed pedestrian placement measured. Full journeys, memory and browser acceptance remain open. See 045–047 for Windows. |
| [044 · Pedestrians during train journeys](044-train-pedestrians.md) | Avoid train stalls while gradually populating visible streets and upcoming stations | PARTIAL · Station handoff and gradual refill implemented (`157478ddc`). Route-aware population and a matched S9 retest remain open. |
| [045 · Keep driving while background work finishes](045-rust-simulation-waits.md) | Windows simulation waits after the ambient pedestrian fix | PARTIAL · Late parking, collision tracing and patrol retries landed (`ecbfe02fe`, `409f92f24`). Remaining waits and repeat runs continue under 046–047. |
| [046 · Windows native](046-windows-native.md) | Smooth 1080p High play with full simulation | REVIEW CHECKPOINT · R129 tuning stopped. Long sessions, pacing and emergency response checks carry into 047. |
| [047 · Windows simulation readiness](047-windows-simulation-readiness.md) | Which dependencies may block a step · [Wait inventory](047-windows-wait-inventory.md) | DESIGN AND INVENTORY COMPLETE · Redesign and matched R121/R127 comparisons unverified. |
| [048 · Rust port benchmark](048-rust-port-benchmark.md) | Compare matched TypeScript and Rust scenes and account for added work | PROPOSED · No four-configuration comparison found. |
| [049 · One city for every camera](049-one-city-for-every-camera.md) | Choose detail by projected size, share façade layouts across views and preserve overhead readability | PARTIAL · Promoted 25 December. Projected size is used for cars (`e1155ab38`). Shared façade layout, general prop selection and meshlet trial still unverified. |
| [050 · Firing Order in Rust](050-firing-order-in-rust.md) | Live engine sound for the player's car, starting with the Avanta 1.9 D on native Rust | IN PROGRESS · All 27 presets verified offline, native integration next |
| [051 · Walkable Prague metro](051-walkable-metro.md) | Native station interiors, transfers and through journeys · [Research wiki](../docs/metro/README.md) | BUILT, POLISH LEFT (27 December 2026) · all 58 stations walkable on rust-rc, street entrances after photographs at two of them |

### Overnight status, 3 October 2026

Plan 018's surface implementation and review fixes (`5efe19e`, `6711199`) passed
focused regressions and matched views. The combined private `centrum` validation
(`187f410`) passed strict assembly for 234 tiles, preserved route and parking inputs,
and checked player movement and furniture placement. This does not activate shared
tiles or complete the deferred shape tidying and DTM pavement phases.

Seasons step 3 (`243aa86`) has full-year CPU checks and 48 matched WebGL/WebGPU
images; its ground-cost comparison remains inconclusive. Step 4 (`6d05bc0`) passed
Prague-date, midnight, URL, save and English/Czech checks, plus desktop and 390 px
menu checks. Bird gains (`2ac779d`) passed full-year, offline and muted runtime
checks. The tree-pool check owed from step 2 and physical-phone validation remain
open; later seasonal features remain deferred in the plan.

These reports describe accepted local work, including the isolated integration
checkout. The accepted source is merged into main and released as v0.5.2 (3 October 2026). Source-map pilots held
for further review remain outside these completion claims. The seasons plan is 023;
the play. subdomain plan was renumbered 024 to avoid the clash.

Plans 001–006 were indexed from `c6b5350`. Check the working tree and each plan's
starting revision before implementation; preserve unrelated changes.

## Further performance work, 25 October 2026

Plans 032–036 cover the five source-review findings at
`546620e027330e2d2f08ebcbaf1f0e3c6c68e8be`. All five were implemented on main on
25–26 October 2026, in this order, each measured against the commit before it (see
each plan's Result and `docs/performance-log.md`). Each removes the work it targeted;
none produced a whole-frame difference this machine could tell from noise.

| Order | Plan | Priority | Effort including checks | Status |
| --- | --- | --- | --- | --- |
| 1 | [032: Reuse parked-car ground samples and transforms](032-cache-parked-car-transforms.md) | P1 | One to two days | DONE (36b50fc): CarPool.render 0.82 → 0.47 ms a frame on the drive; whole frames inconclusive |
| 2 | [033: Update traffic-light buffers when their display changes](033-update-signals-on-change.md) | P2 | Several hours to one day | DONE (53a50d8): Signals.update halved, 3–4 fewer uploads a frame with lights in view; whole frames in the noise |
| 3 | [034: Prepare traffic lane geometry on demand](034-prepare-traffic-lanes-on-demand.md) | P2 | One day | DONE (9fee5cf): Traffic.update 1.32 → 1.14 ms a frame on the drive; traces identical; whole frames in the noise |
| 4 | [035: Reuse tile selections without delaying streaming](035-reuse-tile-selection.md) | P2 | One to two days | DONE (819c3d6): TileWorld.update 0.070 → 0.022 ms standing, 0.100 → 0.088 ms driving; whole frames in the noise |
| 5 | [036: Skip physics steps while game time is paused](036-skip-paused-physics.md) | P2 | Several hours to one day | DONE (aa6e2be): no simulation behind a modal (≈1 ms a frame saved while paused) |

There are no technical dependencies between these plans. The order tests parked-car
CPU savings and the smaller demonstrated signal-buffer waste first. Implement and
measure each against its immediately preceding baseline; do not add independent
speedups together. Plans 032/035 share `tiles.ts`, and 032/036 share `main.ts`, so
reconcile those edits. The plans do not authorize subagents, branch changes, pushes,
deployment, map rebuilding or visual-quality reductions.

Each plan specifies current-code excerpts, scope, steps, existing and proposed
checks, done criteria and stop conditions. An inconclusive timing comparison must
be reported as such even when operation counts improve. Plan 036 targets paused
CPU work, not normal-play FPS. Run focused checks for each implementation; a full
scenario suite or build is not claimed by this planning pass.

Considered but excluded from this new set:

- Signal/graph retirement already exists (`Signals.forget` is called from
  `world.onForget`); there is no confirmed signal-retention leak to fix here.
- Plan 017 already covers simpler tree shadows/crowns on phones; retain that plan
  rather than duplicating it. Plan 032 develops the previously deferred parked-car
  transform idea and does not replace completed per-instance paint work (015).
- The crowd-worker experiment (019) showed no gain; incremental resting-car
  collisions (012 B) still need convincing timing evidence. Neither is enabled or
  relaunched by these plans.
- Persistent car slots, broad pooling, movement-quantized tile caching, on-demand
  rendering and offline map-generation/server performance remain outside scope.

## Fewer objects and draw calls

Planned on 1 October 2026 at `1b5756cdf775c7fbde3e5522fb57de5658664bcf` from reading
the code, after plans 007–012 showed no general frame-rate gain. Buildings and ground
have few triangles; the aim here is fewer objects and draw calls, since the main
thread limits the frame on WebGPU. Each plan starts with a counting step and a stop
condition to establish how much of the frame the proposed change affects.

| Plan | Scope | Priority | Estimated effort | Status |
| --- | --- | --- | --- | --- |
| [015: Paint cars per instance](015-paint-cars-per-instance.md) | One retained mesh per car type, with the paint as a per-instance colour | P1 | One to two days | DONE (local; draw reduction verified, timing benefit provisional) |
| [016: Draw only nearby tiles](016-draw-only-nearby-tiles.md) | Keep collisions, graphs and parking out to 300 m; make a tile's meshes only near the view | P1 | Three to five days | DONE, merged into main on 5 October 2026 (not deployed; steady-state gain 1–3 %, the gain is in tile arrival work; re-fitted to main's furniture, guard rails, countryside tiles and parking, not measured again) |
| [017: Cheaper trees on phones](017-cheaper-trees-on-phones.md) | Measure whether a Pixel 5 is limited by tree vertices; then a simpler shadow crown, a simpler crown on low tiers, or smaller pages | P3 | Half a day to measure, two to three days after | DONE FOR OPTION A · Simpler shadows default at every tier (`676698edf`). `?treeShadows=full` restores the originals. Route/desktop timing follow-ups remain open. |

The three are independent. 015 is the smallest and most contained. If 016 goes
ahead, repeat 017's measurement after it.

## Driving stutter

These six steps were planned through source inspection at
`5162c1fcf11e51df8ceda46049cac217fc7a12cd` on 30 September 2026. No implementation,
asset conversion, runtime check or new measurement was performed while writing them.
Each file is a self-contained handoff with current-code excerpts, scope, ordered
implementation steps, regression cases, future verification commands and stop conditions.

| Step | Plan | Priority | Estimated effort | Status |
| --- | --- | --- | --- | --- |
| 1 | [007: Share building and lighting shader graphs](007-share-building-shader-graphs.md) | P1 | About a day | DONE (main; timing benefit inconclusive) |
| 2 | [008: Prepare and retain car meshes](008-prepare-car-meshes.md) | P1 | One to two days | DONE (main; timing benefit inconclusive) |
| 3 | [009: Reuse spatial tree batches](009-reuse-tree-batches.md) | P1 | Several days | DONE (main; timing inconclusive) |
| 4 | [010: Bake landmark colour adjustments into assets](010-prebake-landmark-colours.md) | P2 | One to two days plus asset checks | DONE (main code; warmed landmarks switched on and checked in `night-landmarks`'s cloned data; shared data and upload pending) |
| 5 | [011: Reuse spawn weights and pavement-traffic lookups](011-reuse-spawn-sampling.md) | P2 | About a day | DONE (main; timing benefit inconclusive) |
| 6 | [012: Schedule streaming and update parked-car collisions](012-schedule-streaming-and-update-collisions.md) | P2 | Several days | BUILT · A merged. B remains opt-in on `main` (`?resting=incremental`, `src/main.ts`), with no demonstrated speedup. |

### Order and dependencies

Execute in the order shown. These are not strict functional dependencies: each
optimization can be understood and implemented independently. The order puts
smaller shader-related changes before tree ownership changes, then addresses
location-specific loads and remaining simulation/streaming work. Compare each step
with the state immediately before it, so improvements from earlier steps do not
hide a later regression.

Several plans edit `src/main.ts` or `src/tiles.ts`; do not apply their excerpts as
whole-file replacements. In particular, retain the current tram-driving and fare
work. Plan 007's shared lamp-light wrapper affects later rendering checks. Plan 010
must reconcile any implementation of plan 005's colour work, and it has a separate
asset-migration outcome: code completion does not mean shared or deployed map data
has been converted. Plan 012 has two separately verified parts, streaming then the
resting-car index.

The plans do not authorize delegation. If work is explicitly assigned to separate
people or agents, give each the corresponding plan and coordinate shared-file edits.
No new dependencies, renderer downgrade, visual-quality reduction or deployment is
part of this sequence.

### Verification and status

Runtime commands in the plans are for later authorized implementation. They were
checked against the repository's scripts by reading them, not executed. Commands
for new regression scripts are explicitly labelled as proposed implementation
work. The package currently has `typecheck` and `build`, but no general npm test,
lint or docs-list script.

Use the existing performance skill for stable snapshots, alternating comparisons,
Chrome/WebGPU checks and generated-data handling. Inspect images and console errors
before trusting a faster frame: a missing object is not an optimization. Report
shader-build/operation counts separately from observed timing changes, and do not
claim a timing benefit when the comparison is inconclusive.

Executors should update their row to IN PROGRESS, DONE, or BLOCKED with a short
reason. Record the implementation revision, exact verification commands, relevant
device/settings, results, visual checks and residual limitations in the plan's
Result section. For plan 010 also state whether assets are only staged, active in
shared local data, or deployed. Commit/branch/push/deploy actions still require the
operator's separate authorization.

### Considered and deferred

- **Auto graphics material disposal:** it refreshes stale shadow-texture bindings.
  Removing it is not a safe optimization without a verified replacement; these
  plans retain it and use fixed graphics tiers for comparisons.
- **Police route searches:** conditional on pursuits, with existing retry limits;
  investigate if residual pauses correlate with chases rather than general driving.
- **Street graph pruning:** relevant to long sessions, but must preserve active
  routes and is outside this six-step effort.
- **Moving parking into workers:** previous repository results found relatively
  little main-thread cost; it is not a leading target for these hitches.
- **Lower tree density or simpler surface/roof shaders:** changes the look and is
  not required to remove repeated setup work.
- **Per-instance car paint, parked-car render-transform caching, broad object
  pooling and offline sky baking:** possible follow-ups, not part of this scope.
- **Staggering the life tick:** reconsider only if the narrower step-5 changes leave
  a measured burst; scheduling changes must not alter population or accounting.

Merge findings for plans 007–012 are recorded in
[the summary](../docs/optimisation-findings-007-012.md). Implementation completion
does not imply that every experiment is recommended for main.

## Closer to the aerial photos

Planned on 4 October 2026 at `364e7f3cac31a9aedb4a64f8c0b1ac9563258990` from ten random
250 m squares of the local `praha` map, each looked at from straight above and set
beside IPR's 2024 aerial photo of the same square (ČÚZK's for the two squares past the
city limits). Streets, footprints and roof shapes inside the city matched well; what
differed was what lies between the buildings, and everything past IPR's data. All
procedural, nothing authored per place. Each plan starts with a counting step;
nothing was built or measured while planning.

| Plan | Scope | Priority | Estimated effort | Status |
| --- | --- | --- | --- | --- |
| [025: Gardens divided into plots](025-gardens-divided-into-plots.md) | Garden blocks split into a plot per house; hedges, fences and gates; trees where the surface model has them; a paved strip, sheds, pools | P1 | One to two weeks | PARTIAL · Plots, drives, fences, pools and sheds merged (`9f02d8693`, `dc8d23efc`). Corner gaps, drive conflicts, crown placement and phone checks remain. |
| [026: Woods with a closed canopy](026-woods-with-a-closed-canopy.md) | A dark woodland floor, holes in the canopy filled, uneven heights, conifers in stands, a ragged edge | P2 | Three to five days | DONE IN CODE · Clearings and tile borders merged (`4a53baa17`), young woods refined (`39545044f`). Check shrub fringes at tile edges and phone performance. |
| [027: Summer grass that differs by place, and worn paths](027-summer-dry-grass-and-worn-paths.md) | Meadows and estate lawns dry out in summer while gardens and pitches stay green; trodden lines across estate grass | P2 | Four to eight days | DONE IN CODE · Verges, real entrances and footfall routing merged (`39545044f`). Dry-season verge views and wider map checks remain. |
| [028: Roofs on buildings without IPR data](028-roofs-on-buildings-without-ipr-data.md) | Flat or pitched by kind and size, a wider roof palette past the city limits; parapets, lift houses, vents and solar panels on flat roofs; the roofed-over school atria | P2 (flat-roof details P3) | About a week | DONE IN CODE · Roof rules, atria and flat-roof details merged. Street grouping added (`4a53baa17`). Check rebuilt atria and detail cost. |
| [029: Parking where the map has no car park](029-parking-on-unmapped-ground.md) | Bays on paved yards and unmapped estate car parks, a car on the drive of family houses | P2 | About a week | PARTIAL BY DESIGN · A and C merged. B dropped after review of 14 estates. Paved strips and second garage cars arrived in `9f02d8693`. Estate collision cost and drive clearance still need checks. |
| [030: Sports grounds in their own colours](030-sports-grounds-in-their-own-colours.md) | Tartan, clay, artificial grass and hard courts from OSM's `sport` and `surface`, with each sport's lines | P3 | One to two days | DONE · Merged. Later line-width and view checks recorded in `docs/performance-log.md`. |
| [031: Narrower lanes outside the city](031-narrower-lanes-outside-the-city.md) | Street widths past the technical map from the room between the plots and from the setting, verges; the grey hectare at Nad Vinicemi | P2 | Two to four days | DONE IN CODE · Setting and clearance rules, single lanes, gravel shoulders and verge pass merged (`2a5178e25`, `39545044f`). Check unmapped village squares. |

Historical deployment snapshot, 5 October 2026. At that point the live map was
rebuilt on 5 October 2026 with the young woods, worn paths, inferred car parks, drive
cars, pitch looks and shoulders in it; the city's IPR buildings were not all re-run
(plan 028's atria).

025 comes first: it changes the most, and 029's driveway cars need its plots. 030 is
the smallest and stands alone. 028 and 031 share their rules with plan 021's
countryside tiles.
