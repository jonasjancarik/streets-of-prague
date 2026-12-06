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

Three minimal shared edits:

- `native_mission_walk.rs`: the WalkingSearch time-slice clock reads
  `js_sys::Date::now()` on wasm32 (std `Instant` panics there). Native is
  unchanged.
- `sop-render/navigation_route.rs`: an explicit `prepare_navigation_route()`
  (the browser funds the ribbon before it exists; Native keeps its lazy
  creation), plus `GPU_BYTES`, `UNIFORM_BYTES`, `RETAINED_CPU_BYTES`,
  `COLD_CPU_BYTES` and `staged_bytes()` (exact bytes one update stages).
- `native_map_search/data.rs` (Find a place rules, now also compiled into the
  browser as `native_map_search_data`): the map-link query reader is one
  cfg'd `link_params`. Native keeps `reqwest::Url::query_pairs` (same first
  match, same keys x/y, query, q, viewpoint); wasm32 uses the page's own
  `URL.searchParams`, which is what Source `parseSpot` reads. `sop-web` gains
  the `web-sys` `Url` feature (an existing pinned crate; no new dependency).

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
  outside Prague (`src/prague.json`, "Pick a spot inside Prague.") and, said
  separately, points inside Prague past this map's indexed ground ("This map
  doesn't reach that place yet."). Coordinates are authentic map metres.
- Find a place (F): see the next section.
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

## Find a place (F)

Native's map search (`native_map_search`, adapted from Source `src/dev.ts`;
Source `startmap.ts` itself has no search) on the browser N map. One owner,
`sop-web/src/place_search.rs`, kept on the map (`directions::Map.search`);
every rule is the shared `native_map_search/data.rs`:

- Opening. F on the open map, or its "Find a place" button. The field takes
  focus; the map stays up over the same page-owned pause. While the search is
  up, only closing reaches the map (Native): pan/zoom/pick/confirm/stop and
  canvas clicks are ignored, and every other key is the field's own text
  (E, K, N, P, Space, F never act as map or game keys). F5 still saves.
- Text. The page sends the field's whole value on each `input` (typing, an
  IME commit after `compositionend`, an ordinary paste: one path). The field
  holds at most 256 UTF-16 units; Rust applies the shared 256-byte limit and
  refuses control characters, keeping the previous query and saying why.
- Local results, as you type (Source dev.ts `input`): coordinates and Google
  Maps (`@lat,lon`, `query=`/`q=`/`viewpoint=`) or Mapy.cz (`x=`/`y=`) links
  first, as one result labelled `lat, lon` to five places (Source `fixed`);
  otherwise the area's own `names.json`, accent-folded, prefix first, then
  shorter UTF-16 names, then file order, eight at most. "No street or place by
  that name on this map." when the catalogue has none.
- Names. Read once per opening (after a refusal, again at the next opening)
  from the same Source data location as `index.json`, bounded to 512 KiB.
  "Loading street names…" while it reads. A 404 is the area's explicit
  absence ("This map has no list of street names. Coordinates and map links
  still work."); a refused read/format says "Street names aren't available
  right now…"; a Cache refusal says "Street names can't load right now; the
  map still works." Nothing is invented in their place.
- Choosing. ↑/↓ (D-pad) select, wrapping; Enter (A) chooses the selected row,
  or the coordinate result; a click/tap on a row chooses it. The result goes
  through the map's own pick (Prague outline, this map's coverage, street
  readiness), keeps its own name (also while its streets load), the map
  centres on it, and the search closes back to the map. A refused result
  keeps the search open with "Pick a spot inside Prague." or "This map doesn't
  reach that place yet."; the map's selection and the Satnav are unchanged.
  Nothing reaches the Satnav until the map's own "Drive here"/"Walk here"
  (Enter/E/A): the same `satnav.pick`, so the walking/driving choice, stop,
  pause, arrival and replan rules are the existing ones.
- Address lookup. Source/Native look an address up online on Enter. This
  browser has no online provider: Enter with no selected result and no
  coordinates says "Looking up addresses online isn't available in this
  version. Choose a street or place from the list, or type coordinates." No
  request is made; `status.directions.map.search.address_lookup` is
  `"unavailable"`.
- Closing. Esc (B) or "Back to the map" returns to the map; the map's own
  Back/Esc, `pause(false)` and Load close both. The query and the area's
  names stay for the next opening; a names read still in flight is cancelled
  (its result can no longer publish). A committed load/arrival drops the
  owner with the map (`reset_scene`); a late result is discarded.
- Accessibility. `role=search` region with a heading; the field is a
  `combobox` (`aria-autocomplete=list`, `aria-expanded`,
  `aria-activedescendant` on the selected `option` of the `listbox`); notes
  are a polite live region; 44 px touch targets; the key hints follow the
  game language (Czech with diacritics, the map's existing informal voice).
- No save field, preference, router, target, actor or clock. Not per frame:
  results change only on input or a published names read; the page rebuilds
  the list only when the search `revision` changes.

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
| Find a place owner (query, 8 hits, labels; typed maximum asserted ≤ 16 KiB) | `TemporaryCpu` 16 KiB, before the owner exists | first F until Scene reset |
| Names read (bounded 512 KiB fetch + scan) | `TemporaryCpu` 2 MiB (Native's stage), held by the job and its result; on the owner's ledger line | until published or discarded |
| Names catalogue | `TemporaryCpu` of its exact typed invoice, reserved while the stage is still held, before the decode | with the owner |

A refused owner loan leaves the map as it was ("Find a place can't open right
now; the map still works."). All three appear in `cpu_ledger.owners.directions`.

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
`serviceNav`, keyboard (N, arrows, +/-, Enter/E/Space, K, F, Esc; F5 still
saves), controller (B, A/X, D-pad, LB/RB) and touch (tap, buttons). Settings,
touch pause and P are blocked while the map is up; Load closes it first.
Find a place: `#map-find` button, `#map-search` panel (field, results list,
note, "Back to the map"); `openSearch`/`searchAction`/`searchChoose`/
`renderSearch`, and `serviceSearch`, which runs the owned names job like
`serviceWorld` (no WebGame borrow across the fetch; it waits out graphics
recovery/resize before publishing). Controller in the search: D-pad ↑/↓, A
choose, B back (text needs a keyboard or the device's on-screen keyboard).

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
keeps the goal; E exit resets, E re-enters; then Find a place (below); K
stops and releases the route; save fields and stored preferences unchanged
(after the search too).

Find a place (`observeFind`), ordinary keys and typing only, with every
request watched (any Nominatim/geocoding URL fails the run):

- N, F: field focused, the map's pause held, owner prepaid 16 KiB, address
  lookup `"unavailable"`; waits for the names read to settle.
- With the area's names ready: catalogue credit ≥ its retained bytes; typing
  `vsehrd` keeps the map/search up and paused, gives ≤ 8 rows that all fold to
  contain the query and include `Všehrdova` (a street named in this map's own
  tiles); ArrowDown to it, Enter: map selection named `Všehrdova` at its
  `names.json` point, map centred there, Satnav unchanged; `#map-go` shows the
  view's Drive/Walk label; clicking it closes the map, restores play, makes it
  the Satnav goal and the Satnav plans again; reopening shows the last query.
  Without names: the explicit note instead of empty results.
- `50.0815, 14.4070` (the centre of the actual index bbox, so this map's
  origin): one row `50.08150, 14.40700`; Enter selects it at ≈ (0, 0); Esc
  closes without confirming and the Satnav keeps its place; reopening the map
  shows that place.
- `https://mapy.com/zakladni?x=14.4070&y=50.0815&z=19`: the same row.
- `50.0755, 14.4378` (Václavské náměstí): "beyond"; `49.1951, 16.6068`
  (Brno): "outside"; `Všehrdova 12` + Enter: "address unavailable". The
  search stays open and the Satnav never changes.
- Esc back to the map, Esc closes it and restores play.

Not observed: controller and touch in the search, IME, a real clipboard
paste, a missing/oversized `names.json`, the Cache refusals, and Load/arrival
with the search open or a names read in flight (code paths only).

## Changed files

- Find a place: `rust/crates/sop-web/src/place_search.rs` (new),
  `directions.rs` (map search owner, `pending_name`, "beyond"), `host.rs`
  (`map_search_*`), `lib.rs`, `Cargo.toml` (web-sys `Url`),
  `rust/crates/sop-native/src/native_map_search/data.rs` (`link_params`),
  `rust/browser/host.mjs`, `rust/browser/index.html`,
  `scripts/rust-browser-navigation-check.mjs`, this file and
  `docs/rust-native-map-search.md`.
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
    (the existing strict Clippy for sop-web on wasm32 and for sop-native)
    cargo test -p sop-render navigation
    cargo test -p sop-native native_mission_walk native_satnav
    cargo test -p sop-native native_map_search
    (existing wasm-bindgen/pkg build into rust/browser/pkg)
    node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --rapier --traffic --navigation
    node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --rapier --traffic --navigation --webgl2

By hand: `rust-host/index.html?world=source&materials=source&actors=detailed&physics=rapier&traffic=source`,
enter the Hatch (E), press N, click a street, "Drive here", drive with Shift
held; watch the ribbon, the card and the amber glows before each turn.
Find a place: press N, then F (or "Find a place"), type `vsehrd`, ↓, Enter;
the map shows Všehrdova selected and centred; "Drive here". Then N, F, type
`50.0815, 14.4070`, Enter, Esc: the map closes and the route is unchanged.

## Not done / open

- No compile, run, device, visual or performance result (also none for Find
  a place: no type check, Clippy, wasm build, browser, IME, screen reader or
  device run in this lane).
- Job targets (no browser missions) are absent.
- Find a place data. The browser plays the bounded Újezd map (25 tiles). Its
  `names.json` was not among the copied reference inputs, so its presence and
  rows (and so the `Všehrdova` assertion; the street is named in tiles 2_2)
  are unverified here; absence is handled and said plainly. Results past this
  map are refused, never shown as covered: full Prague/country search needs
  those maps loaded in the browser, which is not this slice.
- Online address lookup is not offered in the browser. Proposed narrow shared
  interface for Root, if wanted: move `request_url` (fixed Source parameters
  over the live map bbox) and `decode_addresses` (64 KiB, six results,
  bounded labels) from `native_map_search.rs` into `data.rs` as
  `pub fn address_url(endpoint, bbox, query) -> Result<String>` /
  `pub fn decode_addresses(raw) -> Result<Vec<(Box<str>, [f64; 2])>>`; the
  browser page would fetch with an AbortController, `Accept-Language: cs`, a
  1 s start interval and one pending request, prepaid from the Cache. Until
  then the browser says the lookup isn't available.
- Load/arrival with a pending route is covered by code paths, not by the
  observer (Source-save arrival is slow; the existing `--source-saves` check
  remains separate).
- The pedestrian-Eye view of a signalling car still needs human review.
