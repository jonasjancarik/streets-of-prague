# 045 · Keep driving while background work finishes

Windows follow-up to [043](043-rust-city-performance.md). Late parking and wait
tracing landed in `ecbfe02fe`, followed by patrol retries and collision demand
tracing in `409f92f24`. See [046](046-windows-native.md) and
[047](047-windows-simulation-readiness.md) for the remaining waits and comparisons.
The original work order below is a checklist, with patient safety still required.

## Work in order

1. **Parked cars.** Follow the late parking path in `src/tiles.ts` near
   `onCars`. Let the street open while new parking is prepared. Recheck
   occupancy at publication, skip conflicts and discard stale tile results.
   Preserve existing, moved or claimed cars. Check tile replacement and
   driving through a space that becomes occupied during preparation.
2. **Distant collision tiles.** Identify which caller requires each missing
   tile in `native_physics_main/enabled.rs` around `refresh_demands` and
   `sources_ready`. Separate background requests from immediate physical
   requirements. Distance alone cannot establish safety. Keep support for
   active bodies, impending contacts and ground under the player. Test tile
   boundaries at speed and approaching previously inactive objects.
3. **Police.** Split the combined police wait by operation before changing
   it. Compare `native_police_support.rs` with `src/police.ts` clear and
   pursuit logic. Treat unknown visibility as obstructed, retry patrol
   spawns and routing locally where appropriate. Test pursuit, sight across
   unloaded tiles and recovery. Preserve collision, shot and arrest rules.
4. **Rendering.** Check the picture readiness gates in `native_r2_host.rs`
   for trams, funiculars, ridden wheels, trees and owned vehicles. Where
   only presentation is missing, retain a valid same-scene picture or defer
   the upgrade. Check delayed uploads, scene changes and device recovery.
   Avoid invisible hazards and stale geometry.
5. **Other ambient work.** Review tram passengers, tours, distant traffic,
   refuse collection, emergency dispatch, furniture and building details.
   Defer optional work locally. Protect active missions, patients, passengers
   and contacts. Record which waits proved necessary.

## Evidence and checks

Historical seconds on held interactive frames by reported consumer, rounded.
Local runs under `.codex-attachments/r2-check/` on the roughly 960 m drive.

| Run | Crowd | Collision source or bin | Parking | Police |
| --- | ---: | ---: | ---: | ---: |
| light98base | 19.3 | 7.8 | 2.0 | 1.7 |
| mixed99reuse | 12.8 | 8.7 | 2.4 | 1.8 |
| mixed99breuse | 18.1 | 5.6 | 3.8 | 1.0 |
| mixed100reuse | 11.2 | 6.7 | 4.4 | 1.5 |

Sum `interval_ms` by `consumer_wait` on epoch 2 interactive frames with
`fixed_step_held` after drive start through the final driving step. In
mixed100reuse, 120 of 121 sampled unready physics observations with no
named consumer on a step reporting `r1_source_or_bin` had the nearest
missing required tile over 100 m from the car. Samples can repeat a step.
This does not identify the requester or establish recoverable time.
The rendering and other ambient cases are code review leads.

After each change, compare the same route and settings against the previous
build. Record total held time, worst continuous pause across consumer changes,
elapsed time and distance. Check for shifted waits, duplicated effects,
lost actors and changes in replay or save behaviour. Repeat promising runs.
Keep quick prerelease checks separate from longer qualification.
