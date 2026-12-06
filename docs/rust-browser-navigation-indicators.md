# Browser Source directions and automatic indicators

Source `startmap.ts`/`satnav.ts`/`assist.ts`/`blinkers.ts` in the browser host
(`sop-web`, `traffic=source` profile): pick a destination on a real map, get
the shared Satnav route on the actual City roads, see the road ribbon, the
minimap line and the directions card, let Shift lane assist take the route's
turns, and have the driven car indicate before each turn. Base `baef6095`.

Nothing here was compiled, run or measured in this lane (no Cargo, Wasm,
browser, WebGPU/GL2 or device step). No type, execution, visual or
performance result is claimed; Root runs the common build and device runs.

## Ownership (what is shared, what is browser-only)

Shared rules, unchanged and compiled into the browser through the existing
`#[path]` pattern (`sop-web/src/lib.rs`):

- `sop_core::satnav` (target priority, progress, replan, arrival),
  `sop_core::indicators` (signal window, 1.5Hz half-beat, lamp corners),
  `sop_core::lane_assist` (Shift assist, `prefer` = Satnav next edge).
- `native_satnav` (live owner, graph binding/revision, HUD rows, arrival
  notice), `native_mission_route` (drive query, `find_way` with the Native
  limits), `native_mission_walk` (walking query), `native_lane_assist`,
  `native_navigation_line` (retained ribbon/minimap values from ready ground),
  `native_minimap` (bounded street picture for the map).
- The browser `crate::navigation::Navigation` is the City's own `Roads`
  (already the Police navigation surface). It now satisfies the Native
  contract: `near` names the first missing receipt (`Result<_, TileId>`; every
  Police caller already maps any error), `metadata_ready` (every tile of the
  City's actual bounded domain accepted) and `minimap_edges`.

Browser-only (`sop-web/src/directions.rs`, `host.rs`, `host.mjs`,
`index.html`): Cache funding, the Queue window, the page map dialog, the
directions card, input routing and the body-pose receipts. No router, route
list, target, mover, actor identity or clock was added.

Two minimal shared edits:

- `native_mission_walk.rs`: the WalkingSearch time-slice clock reads
  `js_sys::Date::now()` on wasm32 (std `Instant` panics there). Native is
  unchanged.
- `sop-render/navigation_route.rs`: an explicit `prepare_navigation_route()`
  (the browser funds the ribbon before it exists; Native keeps its lazy
  creation), plus `GPU_BYTES`, `UNIFORM_BYTES`, `RETAINED_CPU_BYTES`,
  `COLD_CPU_BYTES` and `staged_bytes()` (exact bytes one update stages).

## Behaviour

- Availability. Only the Traffic profile has City roads. Elsewhere N / the map
  button say "The map and directions aren't available in this version." While
  the City is still arriving: "The map opens once the streets have loaded."
  Graphics loss, a headset or a held City: "The map can't open right now."
- Map (native map semantics on a DOM dialog). N, the toolbar map button or
  the controller opens it over a page-owned pause, exactly like Settings
  (`mapWasPaused`; closing restores the previous pause; `WebGame::pause(false)`
  also closes it). Rendering continues behind it; the minimap hides while it
  is up (Source `!mapOpen()`). Arrows/D-pad pan 20%, +/- and the wheel zoom
  (80..3000 m half height), a click/tap picks, Enter/E/A or "Drive here"/"Walk
  here" confirms (with nothing chosen it picks the place under the centre
  cross first, as the start map does), K or "Stop navigating" clears, Esc/B
  closes. A pick resolves the nearest named street within 35 m from the
  accepted receipts ("Loading streets…" until they are known), refuses points
  outside Prague (`src/prague.json`) or the map coverage ("Pick a spot inside
  Prague."). Coordinates are authentic map metres.
- Hit testing. The canvas is drawn in CSS pixels with a DPR-sized backing
  store; clicks are sent as CSS pixels with the canvas CSS size. The world's
  physical DPI and Sharpness scale never enter the conversion.
- Satnav. `native_satnav::update` runs in each completed fixed step (never on
  a held Source prefix/tail or while paused), after the step tail, with the
  City roads, Source coverage and the same Source ground. Driving / walking
  (Eye on foot) / other modes, "Preparing directions…" until the City domain
  is accepted, no-route ("Drive onto a street to see the way"), arrival
  ("You have arrived", 2.6 s on the game clock), "Get in a car to see the way"
  on foot: all the shared rows. No job targets exist in the browser yet.
- Shift. `native_lane_assist::filter_with_satnav` filters the ordinary
  controls immediately before the same Traffic mover, keyed by the occupied
  body; with a shown driving line it takes the route's turns. Its hint joins
  the card ("Lane assist N km/h").
- Ribbon and minimap. `native_navigation_line` builds the retained values
  (heights from ready ground; unready samples are gaps) and the shared ribbon
  draws them; the browser minimap gets the goal dot and the same route line
  through the already-funded `update_minimap_navigation`.
- Indicators. Shared signal over the line actually shown this frame; owner =
  (Scene epoch, Original or full city ID); driven, not boarding, not bicycle,
  not burnt. The phase steps with game dt in completed steps only, and is
  rechecked each presented frame against the authenticated pose: the
  extraction's `BodyFrame.controlled`, accepted only where the drawing bank
  holds exactly that matrix (Original: detailed `hatch_pose_model`; cycles:
  `CycleView::player_picture`; Police, ambulance, fire, bus, heavy, Source
  Hatch city and near/far city cars: the shared readonly receipts). Exit,
  arrival, stop, scene reset or a missing pose reset it; GPU recovery keeps it.
- Saves and preferences. No navigation field is written to Source saves or
  stored preferences. A committed load/arrival rebinds the Satnav (same map
  keeps the picked place, as Native), and resets plans, route values, map,
  lane assist and blink phase.

## Resources and Queue

All from the same Source Cache, before the storage exists:

| Owner | Funding | Lifetime |
|---|---|---|
| Ribbon buffers (vertices, indices, 16 B progress) + indicator 96 B uniform | presentation GPU loan, resident | WebGame (survives recovery) |
| One image of each recurring small write (16 B + 96 B) | same loan | WebGame |
| Ribbon + indicator renderer headers | `TemporaryCpu` | WebGame |
| Both shaders/pipelines | cold `TemporaryCpu` | only during preparation (cold start, recovery) |
| Changed ribbon geometry upload | transient `TemporaryGpu` for its exact bytes | `queue.submit([])` then `on_submitted_work_done(drop)`; also after a refused update |
| Route values (`native_navigation_line`, 3 MiB) | dedicated `GraphBudget` prepaid by `TemporaryCpu` | while a destination exists |
| Open map street picture (4 MiB) | `TemporaryCpu` | only while the map is open |
| Satnav header, lane assist, route plans | City graph budget (prepaid, as Native) | Satnav binding |
| Directions owner header | `TemporaryCpu` | WebGame |

The presentation charge is taken after every existing family. A refusal does
not fail startup: the map, Satnav, card and minimap line still work, the
ribbon/indicators are not prepared, and the card says "The way can't be shown
on the road right now. Follow the directions." A device refusal during kit
preparation behaves the same (`kit.refusal: "prepare"`).

Queue window (`QUEUE_IMAGES = 1`). Native's three images come from blocking
surface latency. The browser has none, but every browser frame begins only
after the previous frame's real `on_submitted_work_done` (`actor_frame_ready`)
and its writes happen inside that frame's open flight
(`source::State::actor_frame_open`). On WebGPU `writeBuffer` copies at the
call; on GL2 wgpu-core retires its staging in the same completion that fires
the callback. So at most one image of each recurring write is outstanding.
Writes are staged only when the window is open; otherwise the ribbon and glow
are hidden for that frame (`uploads.closed_window`). Geometry uploads, being
large and rare, carry their own transient loan instead of a standing one.

No per-frame heap allocation in the ribbon/indicator path, no readback, no
per-frame shader compilation. The page asks for the map's segment copy only
when its revision changes; the card is polled at most 4/s.

## Page

`index.html`: toolbar map button, `#nav` card (`role=status`, polite), `#map`
dialog (`aria-modal`, labelled canvas, Drive/Walk here, Stop, pan, zoom, Back,
key hints). `host.mjs`: `openMap`/`mapAction`/`mapPointer`/`drawMap`,
`serviceNav`, keyboard (N, arrows, +/-, Enter/E/Space, K, Esc; F5 still
saves), controller (B, A/X, D-pad, LB/RB) and touch (tap, buttons). Settings,
touch pause and P are blocked while the map is up; Load closes it first.

## Observer

`scripts/rust-browser-smoke.mjs --navigation` (requires `--traffic`), via
`scripts/rust-browser-navigation-check.mjs`, after entering the Original:
availability; funded kit on the current generation; N opens over the pause
with frames continuing; a real mouse click on a displayed street; CSS-pixel
hit error ≤ 2 px; "Drive here" closes and restores the pause; the shared route
with a turn and the drawn ribbon; ordinary throttle+Shift driving with every
frame's signal recomputed from the published turns/station/speed, lit/dark
against the 1.5Hz half-beat, one owner, lane-assist route preference; P holds
the phase; the map over a pending route; GPU recovery re-prepares the kit and
keeps the goal; E exit resets, E re-enters; K stops and releases the route;
save fields and stored preferences unchanged.

## Changed files

- `rust/crates/sop-web/src/directions.rs` (new), `lib.rs`, `host.rs`,
  `host/arrival.rs`, `minimap.rs`, `source.rs` (`actor_frame_open`),
  `detailed.rs` (`hatch_pose_model`), `traffic/roads.rs`,
  `traffic/roads/police_navigation.rs`.
- `rust/crates/sop-native/src/native_mission_walk.rs` (wasm clock only).
- `rust/crates/sop-render/src/navigation_route.rs` (explicit prepare, invoice).
- `rust/browser/host.mjs`, `rust/browser/index.html`.
- `scripts/rust-browser-navigation-check.mjs` (new),
  `scripts/rust-browser-smoke.mjs`.
- `docs/rust-browser-navigation-indicators.md`,
  `docs/rust-native-navigation-indicators.md`.

## Next ordinary demo (Root)

    cargo check -p sop-web --target wasm32-unknown-unknown
    cargo test -p sop-render navigation
    cargo test -p sop-native native_mission_walk native_satnav
    (existing wasm-bindgen/pkg build into rust/browser/pkg)
    node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --rapier --traffic --navigation
    node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --rapier --traffic --navigation --webgl2

By hand: `rust-host/index.html?world=source&materials=source&actors=detailed&physics=rapier&traffic=source`,
enter the Hatch (E), press N, click a street, "Drive here", drive with Shift
held; watch the ribbon, the card and the amber glows before each turn.

## Not done / open

- No compile, run, device, visual or performance result.
- Job targets (no browser missions) and the map's place search (F) are absent.
- Load/arrival with a pending route is covered by code paths, not by the
  observer (Source-save arrival is slow; the existing `--source-saves` check
  remains separate).
- The pedestrian-Eye view of a signalling car still needs human review.
