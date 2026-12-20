# December 19 Rust city integration

Local Windows preview based on the main changes through eea9ee1b1. Use the
19 December 13:53:33 UTC Prague survey. Keep earlier data and profiles separate.
This is a city preview. The release and qualification criteria still apply.

## Rebuilding the city inputs

* Use the original survey with scripts/rust-generate-stations.mjs. Its output
  is compiled into the native build. Preserve the matching railGrades.json.
* Run node scripts/rust-survey-lanes.mjs ORIGINAL --stage STAGE against an
  unused directory. Run node scripts/rust-december-crossings.mjs STAGE once
  on that copy before running node scripts/rust-prepare-passages.mjs --all
  --data STAGE --out STAGE. Check for 685 successful passage records.
* Regenerate the city service and stop banks against that same survey.
  The Windows packager checks the new bank hashes, counts and sign catalogue.
  Keep the original RGBA street-setts.webp for the joint mask.

## R6 Windows preview, 20 December

Run play.cmd from this folder. R6 keeps its own profile. F5 saves manually.
Keep the folder together and exit normally to finish autosave.

The only upstream commit since 7a00574d9 changes ground.ts and adds
scripts/check-paint-laying.mjs. Both files match eea9ee1b1. Rust now
groups connected paint within each render chunk or tram part. Pieces up
to 15 m across take a single angle. Vertex and centre samples share the
same lookup pass. Chunk boundaries can differ from the browser mesh.

The upstream test passed in 23 ms for 600 pieces over 80,000 triangles.
All three focused Rust release tests passed. The native fixture took
4.76 ms for 605 pieces, including seam and long stripe cases. These are
individual checks of different implementations. The Rust version already
batched corner checks before R6.

The first funded collision build for a destination now includes eligible
independently placed models. The same three Wilsonova runs as R5 had no
failed streaming tiles. The station model digest, bounds, vertex and
triangle counts, solid rows and house rows matched R5 in all three loads.
The second building geometry fetch for 60_62 disappeared. Other tiles
can still request the station model.

| Trial | Scene appeared (s) | First physics step (s) | Step 60 (s) |
| --- | ---: | ---: | ---: |
| stone1 | 13.17 | 15.20 | 21.49 |
| stone2 | 13.52 | 19.36 | 21.76 |
| stone3 | 12.24 | 15.30 | 22.11 |

Median first step fell from 17.89 s to 15.30 s. Median step 60 was 21.76 s
versus 21.57 s on R5. No consistent overall speedup established. Parking
and crowd waits remain open. The separate scripted walking check matched
the R5 endpoint after 2.043 m in 0.4 simulated seconds. Local evidence
under .codex-attachments/r2-check includes stone1 to stone3, stoneWalk,
stoneView, check-station.mjs and paint-check.log. The existing preview
asset set still lacks city-landmarks/jindrisska-vez.glb.

Crossing checks at Pod Soutratim include stoneView/overhead.png,
stoneView/third.png and side6/eye0.png. A diagnostic Place command during
scene preparation was deferred. Retrying it led to a cycle pose error and
exit 1 in zebra6b/run.log. Ordinary launches at the crossing succeeded.

## R5 Windows preview, 20 December

Double-click play.cmd in this folder. This preview gets a separate profile.
F5 saves manually. Exit normally for autosave. The earlier previews remain
separate. R5 includes R4 and lets Auto High keep already prepared street
data while the game places people at the destination. Existing memory
checks, worker reserves and demand priorities still apply.

Quick check with interactive audio and Rapier. Loaded the same Wilsonova
hand save from the pause menu at 0,0. Times start at the last scene frame
before loading. Repeats count additional successful tile_build jobs for
the same coordinates before the first destination frame, then cumulatively
through the first frame reporting at least 60 physics steps.

| Trace | Destination appeared (s) | Step 1 (s) | Step 60 (s) | Repeats before scene | Through step 60 |
| --- | ---: | ---: | ---: | ---: | ---: |
| R4 place1 | 13.06 | 17.01 | 23.06 | 3 | 4 |
| R4 place2 | 18.02 | 22.17 | 24.51 | 6 | 6 |
| R5 stock1 | 13.42 | 17.82 | 21.53 | 0 | 1 |
| R5 stock2 | 12.40 | 18.13 | 24.79 | 0 | 0 |
| R5 stock3 | 13.47 | 17.89 | 21.57 | 0 | 1 |

All three R5 loads resumed and exited normally. The population varies by
run. These results show less repeated work on this route. Overall timings
overlap. Parking, collision preparation and pedestrian placement can still
hold movement. The earlier 60_62 second fetch occurred during a separate
scene replacement job in watch1. This change leaves that job intact.

Walking smoke with scripted forward and run input, muted, direct save
resume. R3 refWalk and R5 stockWalk both moved 2.043 m in 0.4 simulated
seconds and ended at the same coordinates. This checks movement only.
Time to physical keyboard response remains unmeasured.

Local evidence under .codex-attachments/r2-check includes compare-load.mjs,
across.mjs and resume-walk.mjs. Retained failed trials reuse1 through reuse3
kept checking for a save request after it was consumed. walk5a used a
one-time control command that live input polling overwrote.

## R4 experimental Windows preview, 20 December

Run play.cmd in the R4 folder for a separate local profile. Keep R3 as
the reference build. R4 prepares collision data during existing tile builds
within the placement radius, capped by the active view and existing worker
credit. It also retains the live player lookahead. Cold startup is unchanged.

Repeated the R3 Wilsonova test with the same hand save and launch flags.
Times in seconds from the last scene frame before the loading page. The last
column measures only the delay from the first new scene frame to physics.
Each row uses the first displayed frame reporting that physics sequence.
No player input was injected to measure control response.

| Trace | Scene 2 | Step 1 | Step 60 | Scene to step 1 |
| --- | ---: | ---: | ---: | ---: |
| R3 progress1 | 13.62 | 20.77 | 24.33 | 7.15 |
| R3 progress2 | 10.87 | 15.33 | 21.84 | 4.46 |
| Wider trial dest1 | 15.15 | 20.99 | 24.24 | 5.84 |
| Wider trial dest2 | 11.11 | 16.06 | 22.46 | 4.95 |
| R4 place1 | 13.06 | 17.01 | 23.06 | 3.94 |
| R4 place2 | 18.02 | 22.17 | 24.51 | 4.15 |

The wider trial missed the first two requests. R4 warmed all four nearby
tiles in both trials. The repeat IPR fetch for 60_61 disappeared, while
60_62 was fetched again. Both saves resumed and exited normally. The two
R4 runs had shorter waits after scene change but longer overall times to
step 60 on average. No overall speedup established. Keep investigating
the scene change delay and the crowd placement wait after step 1.
Local evidence lives in .codex-attachments/r2-check under each trace name.

## R3 cross-town save loading, 20 December

Run play.cmd from the R3 folder. This preview starts with a separate profile.
When a destination takes more than 150 ms to prepare without a scene frame,
the loading screen shows available map tiles and elapsed time. The bar tracks
the map only. The game may still need time to populate the street.

Quick Windows check with full city services, audio and Rapier. Started at
0,0 and loaded the same isolated Wilsonova manual save from the pause menu.
Local traces and logs are in .codex-attachments/r2-check under each run name.

| Run | Scene frame gap | Loading updates | Longest loading update gap |
| --- | ---: | ---: | ---: |
| R2 across2 | 5839 ms | 0 | - |
| R2 across3 | 5332 ms | 0 | - |
| R3 progress1 | 5798 ms | 54 | 191 ms |
| R3 progress2 | 5458 ms | 51 | 232 ms |

Loading updates do not advance simulation or count as gameplay frames.
The update gap measures CPU presentation times including entry and return to
scene rendering. Both R3 runs restored scene 2, advanced beyond one simulated
second and exited normally. No load speed improvement established. The
simulation still waits several seconds after the scene changes while rendering
continues. Check worker dependencies before attributing this to parking.
Long play, recovery during device loss and broader release checks remain open.

## Still open

* Check station navigation and passenger height on raised platforms. The
  rendered platform surface does not provide a separate collision surface.
* Compare joined rails, tunnel entrances and approaches at Vinohrady and the
  main station. Rail grades and station meshes cover part of the upstream work.
* Reproduce the reported stutter separately. The fixed-step catch-up change
  follows main and has not been shown to fix stalls.

## Full-service Windows preview, 20 December

Run play.cmd for ordinary play with sound. Police, scheduled buses and trams,
funiculars, ferries, boats, emergency vehicles, refuse collection and stop
queues are enabled alongside traffic, pedestrians, bicycles and Rapier R2.

The new timetable adds R45 and reorders lines. The old rail print catalogue
failed to load. Police initialization waited for metro preparation and the
first simulation step never finished. The new build selects a matching print
bank by route and station identity. It keeps both previous banks. It also
accepts the verified December passage producer for all 685 passage files.

Rebuild signs from the matching public/data/praha_now metro.json and
trains.json with node scripts/rust-generate-metro-markers.mjs --dec19.
Set SOP_NATIVE_DATA to the staged city and run
node --test scripts/rust-rail-catalogue.test.mjs before launching.

### Checks

* Both regression checks passed. The older timetable triggered the expected
  mismatch against the new bank. The new bank has 71 stations and 182 textures.
* All 52,366 required tile files were present. All 166 asset hashes and six
  service and sign checks passed.
* Both starts (0,0) and (-2220,2450) initialized police and metro. The live
  checks reached 173 and 182 physics steps respectively, wrote manual and
  automatic saves, and exited normally. A separate scripted movement check
  changed the player position by about two metres over 122 fixed steps.
* Ordinary play.cmd startup, the start menu, F5 and autosave on exit passed.
  Test saves are stored separately from this preview.
* A diagnostic run with a deliberate 220 ms delay logged 221.3 ms. Local
  gameplay logs include wall intervals over 100 ms and previous-frame timings
  when available. Queue acknowledgement is optional and is not GPU render time.
  The once-per-second log includes simulation time and pending work.

### Limits

The station start still waited briefly for parking and pedestrian placement.
Long driving, train journeys and sustained performance remain unverified.
The earlier renderer allocation test mismatch, street-name glyph and terrain
seam remain open. No clean-machine or portable release certification.

## Earlier reduced-service preview, superseded on 20 December

Run play.cmd. Traffic, pedestrians, bicycles, player helicopters, Rapier R2,
weather, audio and stop data are enabled. The full service set stalled the
simulation on its first step and blocked saves at two starts. The local
launcher omits police and the services that depend on it, including scheduled
transit, boats, emergency vehicles, refuse collection and stop queues. Keep
the full-service packaging configuration for reproducing the issue.

The real Windows test at Pod Sychrovem reached all three camera modes.
The clock advanced, four manual saves and an autosave were written, and
the process exited normally. Short movement taps did not change saved
coordinates. Walking and driving need a sustained input check. A visible
terrain seam and a missing street-name glyph remain at this start.

The map check found all 52,366 required tile files. All 166 public asset
digests matched and the six transit and sign checks passed. SHA256SUMS.txt
covers the launcher, executables, runtime catalogue, map index, paving
texture and native banks. This local build has no portable release audit.

The seven focused test suites had 18 passes, one ignored test and one
failure. The shared atmosphere allocation test expects 34,617,488 bytes
and the renderer reports 120,922,424. Keep the original assertion pending
review of shadow and lamp allocations. No long performance run was done.

All 304 station packets independently passed offset, triangle count, worker limit and decompression checks.
