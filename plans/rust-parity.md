# Completed plans in Rust

27 December 2026 · [Plan index](README.md) · TypeScript `main` at `dc5366c3c` · Rust `rust-rc` at `7dbbce8f5`

This review covers completed plans and adopted options through 041. It follows
the code into the native and WebAssembly hosts. Shared readers, models and
tests alone do not establish that a player can use a feature. No new gameplay,
visual or timing measurements were made. Paths below start at `rust/crates/`.

## What is missing

| Plan | Native Rust | Browser Rust |
| --- | --- | --- |
| 002 · Money | Passenger taxis and rentals have dedicated hosts in `sop-native/src/native_taxi.rs` and `native_shared_bikes_host.rs`. | Wallet, transit and inspector code exists. **Shared bike rentals are absent** by design in `sop-web/src/traffic/life.rs`. I found no passenger taxi ordering and fare flow. Driving or saving a taxi is a different action. |
| 006 · Firefighters | Dispatch, cannon and job paths exist in `native_fire_main.rs`, `native_fire_cannon.rs`, `native_fire_jobs.rs` and `main.rs` via `FireJobs`. | `sop-web/src/lib.rs` imports fire types and assets. I found no corresponding live brigade, cannon control or job wiring in the web host. Verify automatic response separately from the player's job. |
| 013, 014, 018, 023, 026, 027, 030, 031 · Ground, seasons and trees | Ordered surfaces, seasonal grass, woods and sports materials are connected. See below. | **The native land material pass and standing tree setup are missing from the web frame path.** Basic pavement, setts, asphalt and snow exist. The browser uses Prague's date and restores saved seasons. I found no equivalent start-screen season picker. Check each affected surface before claiming it disappears entirely. |
| 017 · Tree shadows | Simplified shadow ranges exist. I found no equivalent to the original `?treeShadows=full` override. This is a comparison option, not a missing tree model. | Check standing tree rendering before comparing shadow quality. |
| 032 · Parked cars | A city parking registry and retained cohorts exist. The original per-car transform reuse still needs measurement. | `sop-web/src/traffic.rs` explicitly lists the parked-car source cohort as remaining work. The player's parked vehicle has its own path. |
| 037 · Reflections | Live capture exists in `native_car_probe.rs` and `native_sun_shadows.rs`, subject to graphics settings. | Area panoramas work. **Live street capture is native-only** in `sop-render/src/car_environment.rs` under the target guard on probe sampling. |
| 038 · Departures and line 227 | `native_departures.rs` reads the platform book and `native_bus_pilot.rs` tracks scheduled runs. | **No timed 227 dispatch or scheduled call on the live board.** In `native_buses.rs`, Wasm omits the pilot and supplies `(0., \|_\| None)` for the clock and schedule callback. The web departure holder has stops only. Ordinary buses and passenger controls exist. |
| 040 · Movable furniture | Physics, kicks, spills and pedestrian avoidance have implementations. Verify the whole object list and interactions with police and traffic in play. | **Loose props are excluded** in `sop-web/src/rapier.rs`. The R2 step requires an empty prop-impact batch. Loading the bin model does not enable impacts. |

## What the terrain comparison establishes

- The native frame calls `with_land_use` in [native_land_use_main.rs](../rust/crates/sop-native/src/native_land_use_main.rs).
  The [browser frame](../rust/crates/sop-web/src/gpu.rs) sets asphalt, pavement,
  setts and passages but leaves the [scene packet](../rust/crates/sop-render/src/source_scene.rs)
  at `land_use: None`. This affects material parity. Geometry and traffic can
  still use the same map. For example, 031's 4.6 m threshold exists in
  `sop-core/src/network.rs` on both targets.
- [World layers](../rust/crates/sop-world/src/land_use.rs) include courtyards,
  classified cover, verges, worn paths, clearings and court surfaces.
  `wood::prepare` runs despite an older `wood_edges_ready: false` diagnostic.
  [Seasonal grass](../rust/crates/sop-render/src/land_use.rs) retains the five
  dryness weights from `main:src/groundSeason.ts`. Sports lines are prepared
  separately in `sop-world/src/bounded.rs`. Check lines and surface colour independently.
- [Native standing trees](../rust/crates/sop-native/src/native_standing_trees.rs)
  prepare the model bank. [The renderer](../rust/crates/sop-render/src/standing_trees.rs)
  selects a shorter shadow range when available. I found no equivalent call to
  `prepare_standing_trees` in `sop-web`. Other vegetation may still render.
- 028 uses shared roof generation and the browser has a shell and roof path.
  Atria, parapets, equipment and solar panels need matched views before closing
  visual parity. No specific missing roof family was established.

## Performance and infrastructure

| Plans | Assessment |
| --- | --- |
| 001, 003, 024 | TypeScript migration, hosting and domain routing are historical build or deployment decisions. No native gameplay port is due. Production routing was not tested. |
| 007–012, 015–016 | Three.js graph sharing, meshes, batches, colour baking, spawn sampling and tile scheduling used different ownership and rendering paths. Rust retains resources and streams tiles. Compare work counts, asset colours and frame times before reopening any optimization. The optional incremental collision experiment in 012 was off on main. |
| 033 | `sop-render/src/signal_heads.rs` uploads only the changed instance range. Logical signal processing on the web does not prove that the same heads are drawn. |
| 034 | `sop-core/src/traffic/controller.rs` calls `prepare_lane` only for an eligible obstacle while `pieces < 0`, then reuses the result. Shared logic is present. |
| 035–036 | Tile-selection reuse and zero physics steps behind every modal remain unverified. Trace stationary frames, pending loads and the fixed-step counter across pause and resume. |

## Checks that would resolve the largest uncertainties

1. On both targets, wait at Nové náměstí C on Wednesday for the 13:38 trip to
   Nedvězí. Compare the posted time, actual arrival, boarding and the trip identity
   after leaving the area and returning. The board alone cannot establish dispatch.
2. Compare the same native and browser scenes in July and winter. Include a
   classified courtyard, a wood clearing, a worn path, a sports court and a
   village verge. Check normal overhead zoom and eye height.
3. Use a paid taxi and a shared bike, then check the wallet after saving and
   loading. Test an ordinary car fire and a mission fire separately. Hit a bin
   and a bench, kick a fallen piece and watch pedestrians and traffic pass it.
4. On native, measure unchanged parking transforms, tile selections and paused
   steps before treating the old optimization plans as regressions. Use the same
   car beside a moving object to distinguish panorama reflections from live capture.
