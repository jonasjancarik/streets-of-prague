# To do

## Rust Windows preview, 19 December 2026

- [x] Port main's standing-obstacle lane merge. See R44 controller measurements.
- [x] Pass the unchanged police restore worker case on December 19 and verify R44 native ground through step 60.
- [x] Load December 19 tile 52_61 in real Rust Chrome with Rapier, traffic and support-only terrain. Check low CPU refusal.
- [x] Verify 52_62 directly as the Rust Chrome traffic home with collision and measured CPU/GPU charges. See dense-neighbor78b.
- [x] Test swept driving support, pose hints and adaptive page capacity on Wilsonova. R78 reduced holds but took longer. Keep all three off by default.
- [x] Drive Wilsonova with real-time physics and audio without scripted batches. See R79 including the failed adaptive drive.
- [x] Measure live crowd cost and bound standing fence queries across native and browser. See R80–81.
- [ ] Reproduce phase80on step 4045 with R81 vehicle diagnostics. Preserve collision requirements and diagnose the exact admission gate.
- [x] Trace fence81on step 2300 and range83on ticket 212. Test selective capture retirement and isolated tree-query rejection in R84.
- [ ] Trace browser camera page retirements at 52_61 and 52_62. R87 smaller optional loans increased memory without sustained scenery.
- [x] R86 reclaim stale tile origins, test bounded turnover and drive Wilsonova with reuse.
- [x] Repeat lane86returns, compare controls and check fixed-input placement through step 1062. R88–89.
- [x] Reserve distant mounted riders, test slot 85 and repeat both live Wilsonova drives. See R92.
- [ ] Reproduce the actual lane88reuse collision and test dense rider and courier capacity under pressure.
- [x] Verify compact terrain lookups against all ordered lists on 11 tiles and recheck night lighting on Wilsonova. See R98.
- [x] Trace light98base step 2393 and test ordered worker overlap on Wilsonova. R99 mixed settings remain opt-in.
- [x] Reuse collision inputs from startup street builds and repeat the drive in reverse build order. See R107.
- [x] Predict queued collision capture for 60_66 and compare with a 3072 MiB CPU cap. See R108.
- [x] Test startup retention through 59_65, 3072 MiB CPU and the turn to Pobřežní. R109 experimental, mixed results.
- [x] Measure direct cook overlap, optional pair deferral and steady CPU costs on both routes. R110 experimental.
- [ ] Separate optional deferral from direct cook admission. Address low-memory waits and 63_67 on turns.
- [x] Skip unpublished tour starts on unavailable floors. Limit rail picture waits to riders and selected bodies.
- [ ] Force device recovery and delayed uploads with and without riders.
- [x] Verify R105 on Wilsonova and both December Chrome collision fixtures with low-memory refusal.
- [x] Trace Scene demand to active vehicle footprints and isolate sealed patrol birth holds.
- [ ] Reduce held time on one-star drives without losing vehicle ground or imminent contacts.
- [x] Let new parked cars arrive without holding the road. Compare park103a/b.
- [ ] Force a parked-space conflict and ticket replacement while the worker runs.
- [x] Use available ground for far ambient placement. Zero placement waits on both R102 drives.
- [ ] Replay a live medical dispatch with retirement pressure.
- [x] Diagnose mixed100breuse step 3095 medical service stall on 59_67. Keep the failed deadline.
- [x] Trace missing reuse for 64_65, 64_66 and 65_65 in pair99reuse. Further cache trials and parity checks parked at user request.
- [ ] Identify the non-crowd caller behind the one-draw shift at steps 942–944 of the R93 controls. Check the direction of actor 1240 after step 2929 and retain failed distance receipts.
- [x] Keep night lights through authenticated simulation waits and verify an in-wait capture, R90–91.
- [x] Remove ambient placement waits on Wilsonova. R105 had zero in both repeats.
- [ ] Reproduce both selective fallbacks live. Check the repeated 295 m edge in local84on at steps 2332 and 2487 and ordinary later demand for 64_65. Verify actor parity and a single-step replay before enabling private support.
- [ ] Verify contiguous browser scenery around 52_61 with traffic and the reduced-budget police request for 52_62. Keep the 11/12 failed browser receipts.
- [x] Replay 252,908 native queries through private placement and fresh R1 cache admission with pressure, cancellation and stale completions.
- [x] Verify private fence history after a Rapier break and a kicked container through staged scene replacement on 52_61. Restore falls on accepted native tile completion.
- [ ] Preserve physics-owned fence falls and publication-dependent furniture across a live promotion.
- [x] Preserve normal queue pairing and compare logical floor support on the station restore. R54 matched 10,560 sampled poses in both orders.
- [x] Drive Wilsonova with both R54 settings and isolate parking gates. Both boarded. R54 private placement regressed the drive and changed poses. R55 failed to repeat. See integration report.
- [x] Replay 4302 Wilsonova steps with identical controls and 425 matched car samples. See R57.
- [x] Measure retired tile reuse on 61_66 and adjacent retries. R59 saved 11 builds with no demonstrated journey gain. Keep it disabled.
- [x] Repair 59_56 rail geometry and check the December offline fixture, R2 step 60 and native GPU upload.
- [x] Compare R57/R59 initial choices and revisions and measure R60 on Wilsonova. The first paired run reused 61_66 three times.
- [x] Reconstruct retry graph membership, serial order and prefix. R63 kept 60_59 in place across an upgrade.
- [x] Match initial choices and poses on three station starts and a full Wilsonova drive in R64.
- [x] Separate the step 3210 parking hold from people and repeat Wilsonova on Auto and fixed High. See R65.
- [x] Trace Auto retirements and Scene upgrades on Wilsonova. R66 collision priority remains opt-in after two slower trial drives.
- [x] R67 removed unused triangulation from private placement. Five pages from 2687053835>4949262951>0 improved 28.7% offline. End-to-end waits remain.
- [x] Trace 59_65 at placement67retry step 3006 and test richer roof reuse. See R68. Keep reuse opt-in.
- [x] Trial deferring quality-only work for installed Rapier sources while required collision or live parking waits. See R69 through R72. Keep both switches opt-in.
- [x] Fit native HDR targets to budget at 1440p, check 4x High and automatic Medium through the station drive. See R74.
- [ ] Check live resize and manual AA switching with a scaled target. Verify feedback capture.
- [ ] Check the retaining sides and complete tunnel traversal at Wilsonova before considering the R75 service ramp experiment. See ts75smooth5 and pilot75on.
- [ ] Reproduce roof68first step 3000 with Low and check pressure, donors, manual rollback and recovery.
- [ ] Preserve ordinary support triangle count failure on dc3bde726. Investigate park65solo presentation failure and distant step 1 streets. Keep R60 and R62 through R64 opt-in. Verify ordinary reuse, mutable blockers, pressure and browser rail coverage.
- [ ] Reconcile the R63 Prague geometry counts and Ujezd production sign catalogue against matched fixtures. Keep existing assertions. R56 parking overlap reduced its own gate time but lost end to end.
- [ ] Keep R54 opt-in. Check higher frame p95, graph revision timing, moving route, boarding, and full promotion with memory pressure.
- [ ] Verify native support-only promotion before using it on live pedestrian jobs. Keep native controls and traffic replay comparisons.

- R43 checked the dense police tile in native gameplay. Keep parking experiments off pending repeatable reductions in total holds. See docs/rust-dec19-integration.md.

- [x] Measure driving cache retention on Na Louži. R42 avoided two repeated
  builds in both trials. Keep opt-in pending consistent actor replay.
- [ ] Investigate parking credit waits behind two active tile workers,
  including the 65_50 and 67_50 pair. Keep the job and CPU limits.
- [ ] Compare direction changes, late starts and distant placement outcomes
  on the same actor order before broadening startup retention.
- [ ] Plan 043 driving. R41 matched zero of 16 dispatched tiles on Na Louži.
  Measure outer view overlap, actual reorder count and required ground gaps
  before enabling road prediction. Keep flight diversion and pressure gates.

- [x] Restore police and transit at both December starts. The old rail sign
  bank rejected the new route order and R45. Verified movement, manual save,
  autosave and normal exit. See docs/rust-dec19-integration.md.
- [x] Log slow gameplay frames and simulation progress in the Windows preview.
  A controlled 220 ms delay produced a 221.3 ms entry. Compare the simulation
  clock and consumer_wait with frame intervals when investigating a freeze.
- [x] R3 shows tile progress when loading a distant save. See the two
  Wilsonova trials in docs/rust-dec19-integration.md.
- [x] Measure early collision preparation at Wilsonova. R4 warmed the four
  placement tiles and avoided the second 60_61 IPR fetch. Total load time
  remains variable. See docs/rust-dec19-integration.md for all six trials.
- [x] Reuse CPU street data during destination population. R5 had zero
  repeat tile builds before scene 2 in three Wilsonova loads. Compared
  step 60 with R4 and matched R3 scripted movement. See the R5 report.
- [x] R6 prepares independent destination models on the funded collision
  build. The second 60_62 geometry fetch disappeared in all three trials.
- [x] Integrated eea9ee1b1 and batched connected paint centre checks.
- [x] Make graphics levels, surfaces and MSAA directly clickable in the
  pause menu. Retain the arrow shortcuts. See the R7 checks.
- [ ] Reduce the time to apply a preset and profile foliage aliasing
  separately from physical MSAA sample counts.
- [x] Repair the Pod Sychrovem II bank and wall on the December survey
  for both previews. See R8 in docs/rust-dec19-integration.md. Repeat
  the cross-section test before applying the repair to any future survey.
- [x] Record held placement phase, edge, bounds, graph ownership and
  draw counts in R9. Compare step 60 and step 90. No reliable live win.
- [x] Compare exact chunk indexing and packed shadow bindings in R10.
  Meshes and test depth matched. Wilsonova loads got slower across
  different workloads. Retain the R8 recommendation.
- [x] Skip empty land intersections and pack terrain edges in R12. Four
  matched Wilsonova resumes averaged 2.994 vs 2.902 seconds of crowd wait.
- [x] Pair the next pedestrian choice with the second Svatý Prokop tile
  in R13 via a one-turn handoff. Wilsonova crowd wait fell 13%. Compare
  the frame p95 regression in docs/rust-dec19-integration.md.
- [x] Identify the CPU ground overlay requesting 62_59 at priority 1900.
- [x] Trace 58_64 at priority 2008 to the optional camera ring.
- [ ] Test the first 330 ms
  delay separately, retaining the current capture and parking guarantees.
- [x] Replay 51 recorded relocation paths against R11 tile-local support
  with verified landmark assets, including 62_59 and 71_55.
- [x] Compare the ordered support fence banks and publish 104 off-tile
  falls in disposable Worlds. See the pedestrian support fence replay.
- [x] Fit 56_64 within the original SourceSupport loan. All 50 tiles
  passed. Separately replayed all seven Wilsonova tiles from resume13a.
- [x] Run the native furniture catalogue in both support and full builds.
  Compare 5,810 individual detachment cases in the 50-tile replay.
- [x] Replay 187,459 live queries across 119 productive retries.
- [x] Reject R18 diagonal pruning after the pose and RNG mismatch.
- [ ] Identify the first divergent draw when navigation membership changes.
- [x] Compare R20 land meshes against 50 controls, including retention.
- [ ] Investigate the 126 ms step-zero frame in resume20b and compare working sets
  on the train route before claiming a frame-time improvement.
- [ ] Verify published furniture tickets, market occupancy and stale rows
  against live pedestrian queries before enabling lightweight support.
- [ ] Check live doorways, obstacles and indexed cross-home fences. Resolve
  the separate 51_64 survey input budget failure.
  Keep full fallback and enforce the existing work and memory limits.
- [ ] Plan 043 first stage. Profile pedestrian-only tiles at Wilsonova,
  validate roof, barrier and actor queries against full builds, then
  measure safe promotion under the existing memory budget.
- [ ] Plan 043 later stages. Evaluate offline city data, journey streaming,
  visibility and steady frame costs in order with matched route replays.
- [x] Replay the S9 and C transfer at matched ticks. See R21 for the 65
  tile replay and the rejected eviction trial.
- [x] R22 tested optional remote land deferral on 50 tiles and one rail pair.
- [x] Integrate the three Plan 043 specialist patches and verify 45 focused tests.
- [x] R23 compared three clear Ukrajinská cameras against direct chunk checks.
- [ ] Repeat street and flight checks. Investigate street CPU regression.
- [x] R24 verified fallback edge order can diverge even on identical draws.
- [ ] R23 slot 1099 extra retry remains intermittent. R25 queue ordering rejected.
- [x] R26 measured separately charged CPU reuse across four transfers.
- [x] R27–R29 profiled ground work and rejected two changes on 50 tiles.
- [x] R30 verified the seam filter on all 50 land and render chunk digests.
- [x] R31 measured bounded worker handoff on four completed train routes.
- [ ] Investigate R31 tick 342 differences, 3927-edge graph and missed fare click.
- [x] R32 reconstructed 61 weighted choices across four held graph captures.
- [x] R33 compared preloaded path records against fresh polylines. Keep fresh construction.
- [x] R34–R35 validated indexed land replay on 50 survey and 44 transfer tiles.
- [x] R36 scoped the local land bank, budgeted reads and verified live fallback.
- [ ] R36 first hold improved, route did not. Resolve roster differences, verify pressure and cancellation, and investigate repeated builds.
- [x] R37 compared 34 verified land records with ordinary builds, including funded collision lookahead. Keep 59_61 excluded pending tunnel-depth diagnosis.
- [x] R40 skipped mass ambient relocation on train and metro exit. Verified both arrivals and walking. Defer transfer optimization and continue non-rail Plan 043 work.
- [x] R38 confirmed the 384 MiB parking reservation at handoff. Keep the smaller-loan trial disabled. Defer deeper transfer work.
- [ ] Reproduce short37on's transient pressure with residency logging. Trace 69 to 34 to 49 wanted rows and preserve required support within budget. Check stable publication against Source order.
- [ ] Keep R26 disabled pending exact replay, pressure and cancellation checks.
- [ ] Exercise live land promotion and repeat complete routes before enabling.
- [ ] Isolate the first pose and draw difference between unchanged R20
  train controls after the hold clears at 78,290 draws.
- [ ] Replay the train transfer with per-query support costs and placement
  equivalence checks. Keep this separate from the Wilsonova save timings.
- [ ] Investigate the cycle pose error after diagnostic relocation.
  See .codex-attachments/r2-check/zebra6b/run.log and check-zebra2.mjs.
- [ ] Check repeated model reads by adjacent tiles and the missing
  city-landmarks/jindrisska-vez.glb in the local preview inventory.
- [ ] Shorten the wait for movement after loading Wilsonova. Compare
  simulation_s against consumer_wait for parking, crowd placement and
  r1_source_or_bin. Rendering keeps running during these waits. Measure
  time to playable movement separately from map preparation.
- [ ] Investigate stutters in the menu preview. At 23:36:52–57 Prague time,
  22 frames took 4.66 s (4.72 FPS). Other dips reached 23.8 and 33.9 FPS.
  Capture individual frame times alongside streaming, parked vehicle preparation,
  graphics changes and GPU waits. The second parking batch coincided with the
  worst dip, but the cause is unknown. Recheck the two rejected quality changes
  at 23:37:51–53 (building and roof preparation incomplete). Local evidence is
  `.codex-attachments/Win-R1226A-Menu/stutter-20261219-233515.log`.

What is still open, checked against `main`, the branches and the local map on
6 October 2026. Plans and their status are in [`plans/README.md`](plans/README.md);
measurements are in [`docs/performance-log.md`](docs/performance-log.md).

## Branches from the night of 5–6 October, waiting for a look

Twenty sessions worked overnight, each on its own branch and worktree
(`.claude/worktrees/night-*`); the account's usage limit stopped all of them from
about 00:20 to 04:55, so most got two to three working hours on a heavily loaded
machine. Merged into main: `night-release-checks`, `night-traffic`, `night-landmarks`
(code only), `night-pipeline`, `night-weather`, `night-graphs`, `night-countryside` (behind
`?countryside`), `night-greenery`, `night-bridges`, `night-gardens`, `night-boats`, `night-roofs`, `night-maplook`, `night-beige`, `night-pavements`,
`night-walls`, and single commits of
`night-renderer` (windows on ground floors, the fog, the start-up report) and `night-maplook`
(sports lines). Not merged, each with its state written in the plan or doc it names:

- **`night-missions` (plans 004 and 006 phase 4):** the job engine, five odd jobs
  (courier, taxi fare, patient run, tram shift, fire call), the factions' books; save
  format 2. Nine assumed answers to confirm. `job-tram` passes now. Left:
  `scene.mjs run all` and `npm run build`, read the Czech texts in the game, a touch
  and gamepad button for asking for work.
- **`night-audio`:** tyre recordings are back, engines are made of their firings
  (about 5 dB louder), a heavy diesel for fire engines, lorries and buses, a water-jet
  sound, louder sirens. Levels are measured; nobody has heard any of it. Listen on
  `sound-test.html` (old voices kept there), then merge.
- **`worktree-rust-wgpu`** (never to be merged): the static daylight scene of `ujezd`
  and `centrum` matches the game to about 5–8 levels of mean difference, with tile
  streaming and the sedan's handling; `rust/PARITY.md` on the branch has the status
  table and the order to go on in. A sky-view module is uncommitted in its worktree.
- Uncommitted work was left by the limit in the worktrees of `night-renderer`
  (`src/sky.ts`, the night fog) and `night-walls` (`scenarios/step-edges.ts`,
  `src/testkit.ts`).

The shared maps (`ujezd`, `centrum`, `praha`) were rebuilt from main on 7 October with
everything merged up to then, strict assembly included (`67dafe5`; the map before is
in `pipeline/.cache/previous-map-2026-10-07`). On it: 10 steps in the water along the
fairway (376 before), no deck too low for boats, 231 lone ground points over 2 m
(1,124), and `check-map-rebuild.mjs` passes. Two faults only the full praha build
showed were fixed on the way (a crash in the surveyed pavements, an invalid shape in
the verges), and one the comparison with the kept map showed: verges past the survey
had taken the unmapped land away from the photo classification, woods and single
trees with it. Not rebuilt: the lamp files (`build_lamps.py ujezd centrum praha`),
waiting for a look at dark suburbs. Four full scenario runs on the new map: two clean,
`wall-crash` once, `fire-brigade` once (old behaviour of the engines, see "Gameplay").

## Branch `beautify-2` (22 November), waiting for a look

Street-level work in the worktree `.claude/worktrees/beautify-2`, before and after
pictures in its `screenshots/beautify-2/` (not committed). Measured on Ultra against
`main`: the same from above, 3–5 % more a frame in first person (two runs each). Left open:

- [ ] The sunset's colours need an eye: the sky and the river are pinker and redder than
  before at 20:40–21:05 in June (`DUSK` in `src/sky.ts`, the band's shape in
  `src/webgpu/dome.ts`). Only looked at from Charles Bridge, in summer, in clear weather.
- [ ] Tree sway was checked as two stills and their difference, never watched moving.
  The crowns seen from above stay still.
- [ ] Window rows: a wall that starts above the ground (a storey set back on a roof) can
  still begin with part of a row, and the bare plaster above the last row has no cornice.
  Walls of authored geometry are not cut between bays.
- [ ] Street hedges (`src/streetHedges.ts`): the clusters cast no shadow of their own,
  every hedge is a hornbeam, and in winter it stays in leaf (a hornbeam hedge keeps brown
  leaves; only the season's tint is applied). Flattening by a car was not tried. About
  20,000 triangles round Štefánikův most; not timed on a phone or below Ultra. WebGL
  (and VR) shows the rounded body only.
- [ ] Street grass (`src/streetGrass.ts`): one length of lawn everywhere (a meadow or a
  verge should be longer and rougher, a pitch shorter; `footSurface` only says "grass"),
  the cards cast no shadow, and beyond 24 m the lawn is the flat pattern again, with a
  visible change where the blades end. Hedge leaves and grass together cost about 2 ms a
  frame standing on Letná's lawn on Ultra (18.3 → 20.5 ms, two runs); Medium and up only,
  never timed on a phone. Building a cell asks the map for the surface some 5,000 times.
- [ ] Shade from the street gets 60 % more of the sky's light by day (`STREET_FILL` in
  `src/sky.ts`): judged in four places in summer only, not in winter, rain or at dusk, and
  the picture's brightness steps when you switch between the overhead and street views.
- [ ] Walls from the street (shade under sills and the cornice, shade on the pavement at
  the wall foot, splashed dirt, plaster grain): about 2 % more a frame in Vodičkova on
  Ultra (9.1 → 9.3 ms, two runs each). Looked at by day in clear weather in four streets;
  not at night, in rain or snow, and not on WebGL. The pavement shade is a flat strip
  0.7 m wide at the wall's foot height: on a pavement that falls away from the wall it
  floats a few centimetres, at an outside corner it leaves a notch, and walls that are not
  modelled (far ones, blank ones) have none. Streaks of rain under sills were tried in
  the shader and taken out: it cannot tell which bays have a window. Inside corners
  between two walls are not darkened.
- [ ] Not touched, seen on the way: the photo mesh of St Nicholas on Malostranské náměstí shows
  holes and loose triangles from the pavement; ambient shading (`?ao`) added little in
  first person in six views, so it stays off.

## Branch `beautify` (12–13 November), waiting for a look

What it holds, the measurements and the checks are in `docs/performance-log.md` (the last
two sections) and the handbook; before and after pictures in `screenshots/beautify/`
(not committed). Left open:

- [ ] Decide whether the filmic curve stays at every tier (`?grade=old` compares). Rain,
  snow and mist were looked at once each, the colours of smoke and spray not at all.
- [ ] Look at night and at a winter afternoon on a phone: shade is a little darker than
  under the old curve (the toe was softened once for November, `b` in `src/grade.ts`), and
  both were only judged on the Mac.
- [ ] Made up, not surveyed, and worth a look for whether they ring true: which stretch of
  pavement has which mosaic pattern, where the asphalt's patches lie, which way a field of
  setts runs. The mock-ups also drew fan-pattern setts on the Old Town Square; left out,
  as nobody checked how it is really laid.
- [ ] The shadows that soften with distance are Ultra's alone since the Pixel 5 showed what
  their shader costs a phone (see the performance log); Ultra itself was not tried on a
  phone or on Windows. On the phone's drive the slowest frames looked longer than on `main`
  (two runs each): measure again with `--hitches`.
- [ ] Below Ultra the branch's shading costs 0.5–0.8 ms a frame at 2× on an M5 (roof lines
  and relief, setts, mosaic, kerbs and street wear). If that matters, the kerb strip and the
  wear's shade are two draws a tile that could go on High and up only.
- [ ] First person in a wood is about 30 frames a second at 2× on Ultra (on `main` too).
  Leaf cards cut closer to their sprays, or shaded per corner, would cut the street trees'
  share.
- [ ] Trees: nothing sways. The leaf sprays from above were only timed where the main thread
  is the limit; time them on a phone or at 4K before offering them below Ultra.
- [ ] The clouds are smooth shapes, painted rather than photographed, and there are many
  on a clear day (they are tied to the shadows on the ground).
- [ ] From the street people and cars are the top-down models seen close: blocky mannequins
  (10 sides to a head). A finer figure for first person is the biggest thing left there: a
  second mesh on the same skeleton in `assets/figures/build.py`, baked and pooled beside the
  first in `src/figures.ts` (its animation textures are per vertex, so it needs its own).
- [ ] The look by hour and weather (`lookAt`, `src/grade.ts`) is mild and was only judged in
  Vodičkova on Ultra; not from above over greenery or water, not in snow or mist. The fog's
  and rain's colours, worked back through the tone curve, don't allow for it. The old WebGL
  renderer doesn't have it. The tone curve is no longer a shader function of its own (the
  look's uniforms didn't reach one); no cost seen on the M5 or the Pixel 5.
- [ ] Motion blur when driving: other traffic is blurred as if standing still, the blur ignores
  a turning camera, and it was tuned in one street at 80–90 km/h in third person; first person
  through the windscreen, night and the helicopter were not looked at. On the Pixel 5 the tiers
  that have it (High, Ultra) run at 2–3 fps from the street with or without it.
- [ ] Raised kerbs (`src/kerbDrop.ts`): the height is made up (12 cm everywhere) and no kerb is
  dropped at a crossing or a driveway. Where the map's driving line runs over a pavement
  corner or a traffic island (Divadelní at 50.0799), traffic now bumps over it. Kerbs
  flatten within 8 m of any bridge or tunnel, also for a street that only passes under or
  over one, and a bridge that starts just past a tile's edge may leave a 12 cm step across
  the street at that edge (not seen yet; not looked for). Bridge decks keep flat kerbs.
  The kerb's face is not hidden by depth: a car's tyres show through it from the pavement
  side. Looked at by day, at night, in rain and in snow with WebGPU, and by day with
  WebGL; not with `?roadraster` (which keeps the flat ground). No difference in frame
  rate against `?flatkerbs` on an M5 (standing and driving, Ultra) or on the Pixel 5
  (driving, Medium; a warming phone, so only a large cost would have shown). Loading
  took perhaps 2–3 s longer on the phone, within that noise; not pinned down. In 60
  central tiles the map's driving lines leave the carriageway for 130 m of 80 km (nine
  places, such as Na dolinách and Ruská). Goes away when the terrain itself has kerbs
  (`docs/terrain-tin-plan.md`).
- [ ] Photo mode has no touch controls (its bar works, the camera needs a mouse), and no
  depth of field or frames. Fountains: OSM's are not in the map data yet (only counted for
  footfall); they would need a pipeline step.
- [ ] Ambient shading on Ultra (GTAO, `?ao`) was tried and left off: about 3 ms a frame for
  a gain that is hard to see from above. It may be worth more in first person.
- [ ] `check-graphics.mjs` fails on a dev server that has served edited modules (it imports
  a second copy of `shading.ts`): make it import the game's own copy.

## Release

Main is about a hundred commits past v0.5.2 and the live map is still 2026-10-03. Waiting to go
out: plans 025–031, the photo-classified ground, the game controller, car doors, the
arrest, crash barriers, parking outside the paid zones, and tiles drawn only near the
view (plan 016, merged on 5 October without new measurements). The local `praha` map was
rebuilt on 5 October with all of it; `centrum` and `ujezd` are from 3 October.

Before deploying:

- `layers.py praha --strict` fails on the current cache, and only because of the cache:
  the layers were built in a worktree that is gone (recorded source paths), and
  `code_key` hashes every `pipeline/*.py`, assembly code included. With those relaxed
  all 1,008 chunk records match and the assembled map is byte-identical. Either
  rebuild the layers from main (hours), or decide that `code_key` leaves out
  `layers.py`, `build_cache.py` and `chunk_cache.py` and identities stop using
  absolute paths.
- The other checks for plans 016 and 025–031 passed on 6 October (streaming, guard
  rails, narrow lanes, ground areas, roof rules, countryside, parking clearance, car
  pool, tree pool).
- A frame-time run of plan 028's flat-roof details on a quiet machine (the first
  attempt timed out while loading). If it shows, limit the skylights or keep the
  details to the High tier.
- A look on a phone (see "Phone checks").

## Decided on 7 October

- **Touch devices keep starting at Medium** (the Pixel 5 steps down by itself).
- **The WebGL renderer stays** as what the game falls back to when WebGPU doesn't
  start; it only has to work, not to match the look.
- **`straight-skeleton` was replaced** the same day: roofs are built on the game's own
  skeleton (`src/map/skeleton.ts`, tested by `scripts/check-skeleton.mjs`); the build
  holds no CGAL or WebAssembly and is 2 MB smaller; the roofs match the old ones
  within 2 cm on all 10,275 of a sample (`scripts/roof-compare.mjs`,
  `docs/licences-review.md`). `npm prune` is owed, once no older branch is served from
  the shared `node_modules` (the `night-audio` worktree still imports the package).
- **The cruise boat stays lower.**
- **Missions are not being launched for now** (8 October). Branch `night-missions` stays
  as it is; the taxi job is only for someone in a taxi, the other answers (tone, which
  three factions) are open until it is taken up again.
- **`play.streetsofprague.com`:** live since 8 October (v0.5.5); the root redirects to it,
  the homepage stays offline, saved games are not carried over, `streets-cf` is gone.
  `streets.jonasjancarik.cz` still redirects to the root (so two hops to the game); left
  as it is on purpose until the root gets content of its own.

## Decisions needed

- **Missions and factions (plan 004):** nine answers were assumed on branch
  `night-missions`; confirm or change them (top of the plan's Result on the branch).

## Phone checks

Nearly everything since 1 October was measured on the M5 only.

Pixel 5 readings of 6 October are in `docs/performance-log.md`. Bench figures taken
before that day's frame-count fix may be doubled.

- Auto does not hold Medium on the Pixel 5 (see "Decisions needed").
- Auto's steps no longer rebuild every shader (2 November); entering Lowest still builds
  69 (0.7 s on an M5), and the lamps' light-pool shader (with cars) takes 250–370 ms on
  first sight at night. Neither checked on a phone; hitch-aware Auto not tried on one.
- Sun shadows cost about 4 ms at 1× on the Pixel 5 (High, standing), not 11 ms.
- On a drive, `traffic.update` (up to 11.7 ms) was the largest simulation piece in long
  tasks, then `trams.update` (7.5 ms) and `crowd.update` (5 ms).
- The same wall-shader check on another phone GPU (Mali, Apple).
- Not yet seen on a phone: seasons (plan 023), garden hedges and bigger crowns (025),
  woods (026), flat-roof details (028), the photo-classified ground, the mist volumes
  and river mist, the fire engine's water cannon, the taxi buttons.
- 20–24 ms spikes in `crowd.update` on a warm Pixel 5 did not appear at 32 °C.
- The Lowest tier now skips mist banks, river mist and puddle rings; the phone check
  in bad weather is owed.
- Plan 017: simpler shadows are the default at every tier, including Ultra;
  `?treeShadows=full` restores the original detail. Pixel 5 woods/suburb gains repeat
  in both orders; route/desktop timing follow-ups remain open. The visible-crown
  and smaller-page options remain untried.

## Performance

- **Higher tiers (29 November):** WebGPU close-avatar batches preserve detailed
  models, poses and outfits while sharing colour/shadow draws. Final M5 comparisons
  gained 11% on CPU-limited High (4× page-CPU throttling) and 17% on Ultra at night,
  with both window orders. Final Pixel 5 High gained 5%; native-CPU M5 High's
  earlier gain was only 2.5%. The native High 10% target remains open.
  See the performance log.
- **Quality tiers (29 November):** background crowds now scale through Medium,
  Low and Lowest; WebGPU MSAA stays on High/Ultra, and Lowest has a separate
  resolution/shadow budget. Low gained 11.8% benchmark FPS on the M5 in a
  same-scene comparison with both run orders. Final phone timings remain open;
  this does not establish a gain for every tier or scene. See the performance log.
- **Street views and VR (22 November):** lower tiers now limit detailed avatars,
  close car bodies and branch geometry; grass placement is sliced and stationary
  street details no longer force uploads every render. Pixel 5 FPV budget switches
  improved frame time in both orders. M5 driving comparisons remain inconclusive
  against a 22% unchanged-build control. Still needed: a quiet M5 comparison and
  stereo testing on the Pixel 11 Pro. Real Pixel 5 stereo, tier re-entry and Auto
  were checked afterward. Further work reduces terrain/actor drawing and repeated
  crowd calculations, retains streamed WebGL shaders, and offers a saved 120 m VR
  view with haze; the default remains 400 m. Before the last crowd/shader changes,
  the shorter view reached 22.3 FPS standing but about 14 FPS driving. Still needed:
  final-code phone timings at both distances, a moving route with head turns, night
  and bad weather, and long-session shader-cache memory checks. Smooth VR is not yet achieved.
  See the dated entries in `docs/performance-log.md`.
- **Driving hitches** (performance log, 26 October): the return-visit shader rebuild
  and the new-tile parking task are fixed. Open: idle-thread long frames (trace the
  GPU process on the phone) and the loading warm-up running 16–19 s into the drive.
  Parking still costs 135–165 ms of main-thread time a tile on the phone, only spread.
- **Plans 032–036** are done; each removed its repeated work, and together they looked
  quicker standing (6 of 6 pairs) but not clearly on the drive. Left: a same-build
  noise control on a quiet machine to confirm the standing gain; persistent car slots
  and dirty matrix/paint uploads for parked cars (deferred by plan 032); the feedback
  and newsletter modals in `check-paused-physics.mjs --url`, which skips them on a dev
  server without the form URLs.
- **Plan 012 Part B** (incremental resting-car index) is on main behind
  `?resting=incremental`, off. One retest on a busy machine was inconclusive (control
  7.9 %, comparison 9.5 %); a quiet-machine retest and `check-resting-cars.mjs` are owed.
- **Plan 010:** the warmed landmarks are switched on in `night-landmarks`'s cloned data
  and matched the old look; replace the shared landmark files (copy them from that
  worktree or `landmarks.py <area> --rebake`) and upload them with the map.
- **Street graphs** now forget tiles far behind the player (checked offline over 8 km
  and with one pursuit in the game). Left: a scenario with a taxi ride across forgotten
  streets. Lamp indexes now retire with their graph tiles; the lifecycle checks are
  in `scripts/check-lamp-forget.mjs`.
- **`requestDevice()` sometimes never returns** at "Preparing graphics…" (limits: 5 s
  for the adapter, 15 s for the device). The error report now carries the stage, the
  time, frames drawn and whether the tab was hidden. Next: start without our own
  adapter request and without `timestamp-query`, and with a frame loop running.
- **WebGPU against the old look:** the night frame is lighter on WebGPU than on WebGL
  even without fog (lamp-lit paving 0.29 against 0.20); the mosaic texture's cost
  isn't measured.
- **`Route.ahead` in `traffic.update`** (the fix for taxis stalling) adds a little work
  per car: a `bench.mjs --ab` is owed.
- **Occlusion culling at street level** (performance log, 22 November): at eye height
  about 87 % of draws and 76 % of triangles are hidden behind something (median of 24
  views, `scripts/hidden-draws.js`), mostly distant ground. Leaving out ground beyond
  250 m (`?farground=250`) changed no pixel in 22 of 24 views but gained nothing
  measurable on the Pixel 5 standing in first person (held by JavaScript). Leaving out
  every hidden draw in that view (`scripts/cull-ab.js`) made the frame 25 % quicker
  there (63 → 47 ms, JavaScript 44 → 36 ms), so real culling is worth building: a baked
  visibility table or occlusion queries. Also try `?farground=250` in VR. Now on by
  default (`?cull=0` off) (`docs/occlusion-culling.md`): the sweep in a worker, 7.7 %
  quicker standing and 8–15 % driving on the Pixel 5, nothing popping in 240 steps of
  driving and walking (`scripts/cull-popping.js`). Works in VR too (both eyes): 11–16 %
  quicker a frame standing in VR on the Pixel 5; no gain measured driving in VR (phone
  too hot, 36–38 °C, to tell). The tests' cost on the phone halved (tree pages tested by
  groups, 11 → 5.7 ms a frame). Left: VR driving on a cool phone, countryside, overhead
  view. On the phone, drive with `--vehicle sedan` (pressing E doesn't always get into
  the car).
- **Drawing driven by the GPU** (`docs/gpu-driven-drawing-plan.md`, a plan, not started):
  the city's geometry in a few big buffers, a compute pass picking what is visible, and
  indirect draws, so the main thread's cost of drawing barely depends on how much there
  is. In stages, starting with checks on the Pixel 5 and the buildings alone behind
  `?gpudraw`. First, and on its own: nearby people are 17–29 % of a street view's draws
  (three meshes each, in the main and the shadow pass).
- **VR on WebGPU:** VR needs the legacy WebGL renderer until Chrome ships the WebXR/WebGPU
  binding. A Cardboard mode drawn by the page itself (both eyes, lens pass, gyroscope)
  would put VR on WebGPU and on iPhone; options and risks in `docs/webgpu-vr.md`.
- **The WebGL renderer and the GLSL** are unmaintained at `?renderer=webgl`, but VR draws
  with them, so they can't go while VR needs WebGL.
- **Sky view:** a wall at a tile's edge doesn't learn about a neighbour that arrives
  later; landmarks have none; neighbours' buildings are now filtered by box before
  the job (saving unmeasured).
- **Cloud shadows:** at gameplay zoom a patch reads as a slow brightness drift; trees
  have none on the GLSL path; the wet ground's mirror ignores them.
- **Tree meshes:** check with `--stalls` whether the third (shrub) mesh adds shader
  builds as tiles arrive; a quiet-desktop and phone comparison of plan 009's pool.
- **Main thread** (profiles of 10–11 November, performance log): on a Pixel 5 at 1× the
  JavaScript alone is 16–18 ms a frame, more than one refresh of a 60 Hz screen.
  What's left, largest first: three.js's own work for each object drawn (211 a frame on
  Medium; 75 of them the shadow pass), `traffic.update` (8–13 %; since 11 November 25–34 % less a
  call: what's left is mostly going through every obstacle circle in a square of
  reach + 8 m round each car, and a smaller area asked of the parked cars' hash would
  need `obstacles()` in `main.ts` to take the two hashes apart; see the performance log),
  the crowd (3 ms a frame standing among 1200 people on the phone), `CarPool.render`,
  `syncResting` and `moving` over every loose car twice a step. `simulate`'s obstacles,
  lists and tram bodies are reused and `BusStops.sync` looks only near the view since
  11 November (the collector's share down by a quarter on the M5, frame times within
  noise; not yet measured on the phone). The hash's buckets are still made each step:
  keeping them measured slower.
- **Empty instanced meshes** (unused lamp models, gun flashes, beacons, bins: 17 of the
  211 objects) measured 0–3 % when hidden, within the noise, and hiding them would put
  off their shader builds to first use. Left alone.
- **The ground on phones:** 30 % of the Pixel 5's frame at 2× (14.6 ms of 49), and only
  3.9 ms of that is the patterns (performance log, 11 November). Find what the plain
  ground pays for in each layer (the sun's shadow filter, lamp light by day, relief and
  sky textures, layers drawn over each other) with material swaps on the phone.
- **Pixel 5 in the woods:** 9 fps at Medium and 1.5× with 5.7 million triangles, 22 ms
  of it JavaScript; the trees' triangles and shading are the cost (plan 017).
- **Ground under buildings** is still shaded on GPUs that don't skip covered pixels.

## Pipeline

- A ground rebuild is almost all `osm_area.extract`: about 50 s for the dense suburban
  chunk 5,8, of which the gardens are 26–32 s (119 s before 6 October). The gardens
  could be a layer of their own (how is noted in plan 025).
- Assembly for the whole city takes about 16 s; it could put together only the chunks
  whose layers changed.
- `pipeline/.cache` is about 39 GB, nearly all of it read by current steps;
  `pipeline/cache_stale.py` lists the roughly 2 GB that isn't (dry run by default).
- An override for the pipeline's output folder (`OUT` in `pipeline/osm_area.py`), so a
  rebuild writes into a clone and is swapped in by rename; quiet-machine timings for
  `docs/rebuilding-the-map.md`.
- `meta.json`'s `build_source` for `praha` points at a removed worktree.
- A drive street stops at the chunk edge between `centrum` tiles 5_7 and 5_8.

## Terrain

- **Steps in the ground: what's left.** Steep slopes with no surveyed wall (streets in
  cuttings, the hillside under Letná), where the 4 m lattice still shows; railway
  cuttings (the tops of quay and retaining walls now stop cars and people, scenario
  `step-edges`; stairs across a step untried);
  frame times and the WebGL renderer; a full-city check of the ground cutting. How to
  work on it: `.agents/skills/terrain-steps/SKILL.md`.
- **Bridges still off:** joins of 3.7–5.3 m at stairs and short footways down to the
  quays (most Závodu míru, Mánesův, Čechův, Štefánikův, Hlávkův most sever); Libeňský
  most (jih) sits on the bank's slope at its ends, 3.5 m under the streets; Branický
  most's footway, Dvorecký most and the cycleway under Barrandovský most are at boat
  clearance (5.5 m over the water), not their real heights; Nuselský most's corners at
  Pankrác were not looked at. `check-bridge-decks.mjs praha` lists them
  (`docs/bridge-deck-check.md`). A game older than 7 October draws bridge stairs at
  ground height on the new tiles: release the game with or before the map.
- **Bridges and tunnels players reported in November 2026.** Fixed in the pipeline on
  18 November (the Strahov tunnel's ramp, Wilsonova over the station hall and its
  viaduct at Bulhar; `scenarios/drive-through.ts`), but the map isn't rebuilt yet: the
  terrain pass (`ipr_terrain.py praha`) for the tunnel and the viaduct, and chunk 7,7's
  OSM layers (`build_tiles.py praha --chunks 7,7`, then `ipr_buildings.py praha`) for
  the hall. Still open:
  - **Dvorecký most's west half** (the busway bridge at Strakonická, 50.0503, 14.4107;
    report of 12 November): IPR's bridge model hasn't got it (it's newer), so its deck
    runs evenly 190.0→193.7 m and at Strakonická lies 1.5 m under the road. The
    technical map's survey has its deck edges at level 1 (194.4 m at the west ramp,
    about 203.3 m east of Strakonická), but recorded by method 5, which the survey
    reading takes nowhere (`DeckSurvey` takes 1–3). Proposal: a bridge with none of
    IPR's deck under it takes its heights from the survey's level-1 road edges along
    it, method 5 included. It changes every such bridge, so it needs a city build to
    judge.
  - **Mrázovka junction** (50.0714, 14.3977, the way into the Strahov tunnel from
    Plzeňská): two short bridges (ways 51209632, a trunk_link, and 1331094278, trunk,
    layer 1) are pulled up to IPR's deck at 212.8 m, while where they start they meet
    the street on the ground at about 199 m: joins of 13.9 and 10.7 m. Needs IPR's model
    and the survey read there; the tunnel fix doesn't touch them.
  - **Other steep car tunnels** (`check-bridge-decks.mjs`, "Car streets in tunnels"):
    on the map of 16 November 17 of 109 climb more than 15 % over 10 m; in a city
    build with the fix 11 (Strahov and Dejvický gone). Left: Bubenečský 41/40 % and
    the trunk_link beside it 32 %, the Osnice ecoduct 37/35 %, K Žižkovu 24 %,
    Rohanské nábřeží 20 %, Pražský okruh by Osnice 16 %.
  - **The bridge outline rule's two losses** (`OUTLINE_ALONG`; window builds, rule off
    → on): the D0 at Lahovice (49.9865, 14.3935), where the outline now follows the
    deck's climb east of the river and lies 4–7 m over a layer-2 motorway way and two
    cycleways (outline over a street 2,772 → 3,144 m², steps over 1.5 m inside it
    39 → 49), and most Barikádníků (68 → 76 m²). Against that: Řepy's D0 interchange
    11,416 → 0 m², Bulhar 4,612 → 904, Jižní spojka 2,108 → 0, Barrandovský 688 → 416.
  - **Na Poříčí under Wilsonova's viaduct at Bulhar** (road place "Wilsonova at
    Bulhar"): 3.5 m off the LiDAR and waves of 1.2 m, the same before and after the
    viaduct's fix; not looked at (the LiDAR may see the viaduct there).
  - **Barrandovský most:** ways 141925893 and 26226909 lie about 10 m under the
    bridge's outlines (416 and 648 m²). Probably real streets under the bridge; not
    looked at.
  - **"A tunnel with people and no cars"** (Strahov report): the walk-only service
    corridors at level −1 near Anděl (walk edge `3170148182>3170148232` and its
    neighbours), where
    pedestrians appear. Probably mapped right; worth a look from the player's side.
- **Steps in car streets** (`node scripts/check-road-flatness.mjs praha`, 40 over 1 m on
  28 October 2026): two bridges' pads that the street past them doesn't meet (Ohrobecké
  údolí, Železničářů); new since the terraces stop at the kerbs, nábřeží Edvarda Beneše
  under Letná (8 m at 50.0942, 14.4179) and Chotkova (7.4 m at 50.0940, 14.4094), where
  the street now shares its label with the ground above a wall beside it; Hořejší
  nábřeží at the foot of its wall leans 46 % (1.45 m step) and Bubenská by Hlávkův most
  has a 1.8 m step. Palackého most's west end has a footway joining 2.8 m off by the
  quay. Jižní spojka over Ryšavého (50.0403, 14.4823) is drawn too short, its ends on
  Ryšavého under IPR's deck: a 5 m join that needs the bridge extended to IPR's deck's end. Lean and twist (some 4,000 streets
  over 15 %) are the lattice tilting hillside streets: the next big thing to fix.
- **Car streets crossing drops of 7–10 m on the ground** (`node
  scripts/check-step-edges.mjs praha`): terrain or map faults to look at.
- **Spikes in the ground:** 233 lone points more than 2 m off their neighbours remain
  (24 over 5 m), see `check-terrain-spikes.mjs`; ragged cuts are not scanned.
- **River:** the water lies level between weirs now. Beyond IPR's terrain model (north
  of Sedlec) the river's level and valley are guessed (it rises 1 m per km; really it
  is level to the Klecany weir and then drops about 3 m); real terrain there would
  need ČÚZK's DMR 5G (`pipeline/dmr5g.py` is a prototype). A piece of water still sits
  high on the slope beside the river north of Sedlec. Of 57 tiles where water fell by
  more than 10 m, the 14 largest were looked at (all the Vltava beyond the model).

## Map look

- **Gardens (plan 025):** paved strips, sheds, beds, pools, the `plots` field, fences
  lit from both sides and hedges on their own ground are in main and show after the
  ground rebuild (seen on one rebuilt chunk, Ořechovka). Left: corner gaps in the
  data; 25 drive places in that chunk still touch a road or path; crown positions from
  the photographs. The game reads `plots` since 27 October (each plot's lawn tone and a
  terrace on the garden side, `withPatches` in src/tiles.ts): the two see-through lawn
  layers over the gardens are not benchmarked yet. Fences are wire mesh, boards or bars
  now, not white pickets. Street-side fences are missing where the survey covers the
  tile: the survey has no fence line there (thick-wall outlines and bank edges instead),
  and dtm_walls.py drops the made-up ones.
- **Woods (plan 026):** the young-wood rule errs towards leaving a wood alone (praha:
  298 ha young, 254 ha clearings); a 0.25 m photo could tell pole-stage stands. A tile
  can't see a wood lying wholly in the next tile, so its shrub fringe is missing along
  such a border.
- **Grass and worn paths (plan 027):** verges are a kind of their own and worn paths
  start at OSM entrances and follow the footfall map; seen on five trial chunks only.
  People don't walk the worn paths yet; no dry-season picture of the verge strips.
- **Roofs (plan 028):** look at the school atria after the rebuild (roof class now goes
  by street; countryside tiles and streets without a name still go by 90 m cell).
- **Parking (plan 029):** collision bodies on an estate drive unmeasured (the second
  car in front of a garage is in).
- **Sports grounds and road paint (plan 030):** lane, edge, parking and crossing
  lines now share sports lines' minimum pixel width on both renderers. Close,
  normal and high top-down views and one sloped street were checked on 17 October;
  `docs/performance-log.md` records added attributes, tile-build cost and inconclusive
  frame timing.
- **Lanes (plan 031):** past the city limits unmapped land is grass, not paving;
  unmapped village squares turn to grass with the rest: look for bad cases.
- **Paths and pavements (plan 018):** surveyed pavements, islands, medians, platforms
  and tram beds are in. To look at: far fewer driveway cars where a pavement is
  surveyed (`DRIVE_ROOM` would bring some back), mosaic instead of setts on cobbled
  pavements, wider grey park paths; medians and tram beds were hardly seen. Frame time
  of up to three more ground layers a tile unmeasured.
- **The plain beige ground:** courtyards are classified with it and seams between tiles
  are gone (plan 014); most courtyard ground in the centre is in shadow in the
  photographs and stays neutral. Asphalt, gravel and dirt are still told apart only
  38–40 % of the time on the Smíchov labels (a model from OSM surface tags did worse):
  hand labels from other districts are what is missing. Tiles outside IPR's
  photographs: ČÚZK's colour orthophoto is CC BY 4.0, its infrared unclear, there is
  no surface model out there, and no downloader is written. See
  `docs/beige-cover-city.md`.
- **Painted photo** (`?ortho`): nine variants are in `docs/evidence/painted-photo/` to
  judge; the photograph's shadows are what keeps it reading as a photograph. To try:
  shadows cast from the surface model and the sun, then relit.
- **Roof and wall colours (plan 005):** about a third of the detected roof windows are
  still false finds, mostly chimney tops (57 % before; judged on 29 roofs the
  thresholds were also picked on, so re-measure on a fresh sample); buildings with no
  measured wall and no measured neighbour (28 % in centrum) still take the palette
  (correcting shaded walls by the ground's light was measured and is worse than
  borrowing); building age for OSM-only buildings. Roof clutter costs about 1 % of a
  frame at High; chimneys and roof windows show nothing above noise. Facade window
  pictures tear where a wall is in two pieces out of plane (Italská, 50.07621,
  14.43758). A game older than 6 October reading the new map repaints measured walls
  from the palette: release the game with or before the map.
- **Countryside (plan 021):** steps 1–4 are in main behind `?countryside` (the join,
  behaviour past the edge, hills). Left: step 5, bridges and tunnels (two built
  streets leave the map on one and step at the edge; water tilts with the hills);
  credits for Protomaps and the elevation data in the game; whether to host a copy of
  the elevation tiles (the game fetches them from AWS at run time now); a save made
  past the map resumed in a real browser; a phone measurement (worker time for a
  tile and its heights, bytes on a drive out).

## Gameplay

- **`scene.mjs run all` mostly passes.** It was unstable before the night of 5–6
  October (two of twenty failing in every run on `27bc5ef`); what was wrong is in the
  commits of 6–7 October (arrests and trips to the hospital reaching into the next
  scenario, cars left behind, E meaning something nearer than the test wanted, checks
  timed too tightly, a boat taken off the water 700 m away, a drive aimed past the
  bridge). Five of the last six full runs were clean. Left:
  - `wall-crash` was corrected on 17 October: the old setup could hit other cars
    first and accelerate past 100 km/h. It now checks a clear approach, coasts from
    60 km/h and records the actual wall impact. Ten repeats and the full-run case
    passed with the original final speed limit below 15 km/h.
  - `bike-hit` once: the car put 10 m behind the courier hit something else first
    (34 m from the bike at 14 km/h); the check now says the car's damage and place.
  - `courier-bag` once: E took the player into a taxi standing nearer than the bag.
  - Run the full set a few times on the map rebuilt on 7 October.
  - A car put down by `t.car` can still land inside another car or a tram.
  - A tied-up pedal boat between 600 and 700 m from the player is live on water that
    isn't loaded (harmless as far as seen).
  - Changed in the game along the way, worth a look: at 60 km/h a wall met nose first
    breaks both headlamps (the blow reaches 1.7 m, not 1.3); a bag lying beside a bike
    or moped can be picked up (E used to get you on the bike); a paramedic who can't
    get nearer for 12 s sees to the patient from up to 30 m away.
- **Tyre sounds are off on main** (`TYRE` in `src/audio.ts`); recordings, new engine
  voices, the heavy diesel and measured jet and siren levels wait on `night-audio`.
- **Fire engines don't always get there, and that is accepted** (decided 8 October).
  They don't slow for a tram, bus or car in their way, and a crew held up within 70 m
  gets out beyond the cannon's 16 m. From a fresh game they arrived in time in all of
  60 calls on the map of 8 October; in a long session things pile up and more go
  wrong. Two days of work on branch `night-scenarios` (a route along lanes, traffic
  making room, trams moving on, a driver that goes round things; each behind a switch
  in `src/emergency.ts`) gave fewer rammings at equal arrival times and no fewer bad
  arrivals, so it is not merged; `docs/emergency-driving-handover.md` and plan 006 on
  that branch hold the figures and how to measure. Also: about 40 s to clear a narrow
  street after a fire; cars give little room in the Old Town.
- **Buses** now find a way round where a line has no street (centrum: 40 breaks to 3).
  Left: an AE bus still stalls near Na Poříčí; 581 line breaks over 30 m citywide not
  gone through (`check-bus-lines.mjs praha`); buses cut across sharp bends in a street.
- **Scenarios still failing** (11 November, after the bus, dustcart and tram stand-offs
  were fixed; the pattern and a possible redesign are in `docs/traffic.md`, What is left): `job-tram` fails about one run in two even with 10 minutes for the shift: on
  the way to Na Knížecí, traffic jams across the track on Nádražní (50.0679, 14.4068) and
  the trams stand there for minutes, pushing one car after another off the track (each
  shoved car is left on it as a loose car to push again); `car-doors` fails when it runs after `bus-ride` (old code
  too); `car-theft-passenger-door` sometimes finds no slow car in traffic; `step-edges`
  (a street across a step) and `tunnel-mouth` (Divadelní) fail on the old code as well.
- **Traffic by time of day** is one city-wide figure; queues on real routes, the
  direction of the peak and the car mix are next (`docs/traffic.md`).
- **Parked cars:** the 18 October centre-map sweep found 222 cars in a bus's way,
  with no pickup or emergency-centreline findings after those clearances were added.
  The reproduced pickup collision at the Pobřežní bend is covered by an actual-body
  regression. Bus clearance remains open in `docs/traffic.md`; the sweep is approximate
  and has not yet run on `praha`.
- **Boats:** cruise boats follow the fairway through the locks (`river.json`); they
  still turn at Modřany and Klecany (no usable lock in the map's water). One boat at
  a time goes through a lock cut. One opposing pair passed a live lock check on
  18 October; broader natural queues and other locks remain unchecked (`docs/boats.md`).
  The offline checks now cover hull overlap, opposing queues and release after a
  boat disappears, unloads or turns away (`scripts/check-river-boats.mjs`).
- **Ferries:** P1, P2, P4, P5 and P6 run with tickets; an inspector may check you as the ferry comes in (running
  off from a ferry was not played); P3 and P7 when PID's feed has them; not tried on touch or WebGL.
- **Taxis:** routes are sometimes long, and the apps have no phone screen (the stall
  behind cars parked on a bend is fixed).
- **Raised buildings** only in IPR's data (passages over a street) still block. Likely
  fix: the pipeline emits `passages` where a street crosses a footprint that IPR's
  mesh shows open underneath.
- **A tile-load error at start**, seen twice under heavy load: the game retries and
  carries on; the cause wasn't found.
- **Radio stations by vehicle type** (optional).

## Weather, night and seasons

- **Seasons (plan 023):** the ground's cost is unresolved (the `--ab` command is in the
  plan). Later, if wanted: fallen leaves, hoarfrost, the city's
  calendar, seasons for baked landmarks.
- **Lamps:** an untagged street or footpath is lit where a lamp stands within 45 m or
  buildings stand along it, and the lights carry on to the next lit street up to
  300 m (the owner's middle way, 7 October); 32,267 lamps from IPR's operator-record
  layer were added to the survey's. Its licence and attribution
  (`DTMP_CUR_TMISZNAK_ADS_B`) were checked on 17 October and added to the credits
  (see `docs/licences-review.md`). Left: path lamps on estates may be
  too dense (71 in a 250 m circle at Jižní Město; 30 m spacing is the knob); lamps
  doubled where the two layers disagree by more than 12 m; no picture shows the
  connection rule; no benchmark; a hung lamp with no wall within 18 m on both sides is
  drawn without cables; posts in cobbled squares and on bridge decks are not checked
  for standing in the way. Rebuild the lamp files after any rebuild of the tiles (the
  roadways come from them): `build_lamps.py`, then `test_lamps_off_the_road.py --built`. The lighting cables (`DTMP_CUR_TMISPRUBEH_L`, code
  616602) could say which streets are lit instead of inferring it. The numbers on the
  lamps' plates are in none of IPR's open layers. Roofs no longer take lamplight; a
  `bench.mjs --ab` is owed.
- **Live weather** follows the real weather during a game. A ČHMÚ route is written
  (`worker/weather.js`, `docs/live-weather.md`), not deployed: set `WEATHER_SOURCE=chmi`
  and `VITE_WEATHER_API`, try it in the Workers runtime, add ČHMÚ to the credits.
- **Puddles** are placed by noise; the terrain's low points and the kerbs would be
  better.

## Landmarks

The bake's new fills are in main; the shared landmark files are not re-baked yet.

- **Mánes:** the roof corner is painted over as a flat grey patch without its eave
  line; the tree is still baked into the east wall's north end.
- **Týn Church:** on the south side one bay of the filled ground floor repeats a
  neighbour's roof; hidden behind houses in the game.
- `check-landmark-colours.mjs` fails with `--name` of a landmark near its start place.

## More map data

All IPR Praha, CC BY, at
`https://mp.iprpraha.cz/arcgis/rest/services/Hosted/<name>/FeatureServer/0`. Not used yet:

- Lawns, shrubs, hedges and flower beds (`OPK_CUR_OPK_SMZ_VP_P`) are in the pipeline
  and drawn once the data is rebuilt. Left: a flower pattern for the beds (bare earth
  now), benches on surveyed lawns, a look at a panel housing estate.
- Street furniture (`DTMP_CUR_TMISZNAK_B`): manhole covers, storm drains, hydrants,
  phone boxes and signal poles are in. Left: check a few surveyed signal poles against
  reality (1,807 of 3,107 lights get one); frame times unmeasured.
- Walls, fences and railings from set 3 of the technical map are in
  (`pipeline/dtm_walls.py`). Left: railings are drawn as picket fences; surveyed steps
  and terrain edges (Terénní hrana) unused; a few railings across footways and kept
  OSM walls across paths (`dtm_walls.py <area> --crossings`).
- Noise maps for how loud a street's background is.
- Smaller things: avenues, memorial trees, noise barriers, fountains, public toilets,
  recycling bins, parking meters, playgrounds (<https://opendata.geoportalpraha.cz/>).

## Housekeeping

- **Licences:** `docs/licences-review.md`. TSK Praha's terms could not be read (someone
  has to look at the dataset entries or ask);   The repository has no LICENSE file.
- **mbxp:** `shared/data/praha_now/tiles/84_68.bare.bin` and the 1,301 `.bare.bin.gz`
  beside it are in no manifest and can be deleted.
- **Worktree `beige-ground`** (merged, 18 GB) is kept for the painted-photo
  experiments: it holds the photos, the hand labels and the surface model. Remove it
  when those are done. Kept unmerged on purpose: `worktree-crowd-worker` (plan 019),
  `mosaic-ornaments`, `worktree-rust-wgpu`, `ipad-audio`.
- **Codex worktrees:** gone through in `docs/evidence/reports/codex-worktrees-review.md` (local only). Eleven of
  fifteen hold nothing unique and can be removed; keep `2bc4` (plan 012 Part B, same
  as `811c`), `ae03` (a dry-ground pilot) and `fd60` (a furniture timing script) until
  decided. All are detached: branch what is kept.
- **Worktrees share `node_modules/.vite`** (the symlinked `node_modules`): one session's
  `vite --force` can break another's dev server until it is restarted.
- **Night worktrees** (`.claude/worktrees/night-*`, plus `night-renderer-snap`): keep
  those whose branch is unmerged; the merged ones can go (move their `node_modules`
  and `public/data` symlinks to the Trash first).
