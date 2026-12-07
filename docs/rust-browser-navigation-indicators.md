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
  It also now owns the Source/Native online address request and answer:
  `address_url(endpoint, bbox, query, Reach)` (Native's keys and order
  `format=jsonv2&limit=6&bounded=…&viewbox=w,n,e,s&q=…`, form-encoded byte for
  byte as Native's `query_pairs_mut` wrote them) and `decode_addresses(raw)`
  (Native's rules moved unchanged: ≤ 64 KiB, a JSON array of ≤ 6 rows with
  string `lon`/`lat`/`display_name`, finite in-range coordinates, a ≤ 256-byte
  control-free label of the first three name parts; anything else refuses the
  whole answer, never truncates it). `Reach::Map` (`bounded=1`) and
  `Reach::Anywhere` (`bounded=0`, Source's dev-server mode, offered by no host
  yet) are an explicit caller choice; the viewbox is always the caller's own
  map bounds. Native's `request_url`/`decode_addresses` now delegate to them
  (its endpoint validation, reqwest transport, cache and `Rate` unchanged).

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
  shorter UTF-16 names, then file order, eight at most. Source's "No street by
  that name here. Press Enter to look the address up online." when the
  catalogue has none.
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
- Address lookup (Source dev.ts `keydown` Enter). Enter with no selected row
  and no coordinates/link looks the trimmed query up online: Source's
  endpoint `https://nominatim.openstreetmap.org/search`, the shared
  `address_url` bounded to this map's actual `index.json` `bbox_wgs84`
  (`Reach::Map`), an ordinary CORS `fetch` with Source's one header
  `Accept-Language: cs` (CORS-safelisted: no preflight, no credentials of
  another origin, the page's own referrer policy; a browser cannot set a
  User-Agent), cancellable by an `AbortController`, the body bounded to
  64 KiB as it streams, then the shared `decode_addresses`. Typing never
  requests anything. "Looking the address up on OpenStreetMap…" while it runs;
  the answer replaces the list with "Addresses from OpenStreetMap:" and the
  panel credits "© OpenStreetMap contributors / Nominatim". Its rows are
  chosen exactly like local ones (the map's pick, own name, Prague outline,
  coverage; "beyond"/"outside" refusals), and only the map's Drive/Walk here
  reaches the Satnav. An empty list says "Nothing found in this part of
  Prague." Each failure is said as what it is, never as an empty or covered
  result, and keeps the query and the results already shown: no answer
  (offline/refused/CORS/aborted stream) "isn't reachable right now"; an HTTP
  error "answered with an error"; over 64 KiB "sent more than this game
  accepts"; not the shared format "sent an answer this game can't read". The
  status reports `address.outcome` (`found`, `empty`, `network`, `server`,
  `too_large`, `invalid`). Enter again while a request runs, or with this
  query's answer already shown and nothing selected, sends nothing (Native's
  cache semantics, bounded to the shown answer). Cadence (Native `Rate`): one
  page-wide request slot, kept across map, search and Scene lifetimes, at most
  one in flight and one start per second ("Wait a moment before looking up
  another address."); its page wall time is network policy only, never game
  time. A map without bounds says "This map can't look up addresses…"; a Cache
  refusal "can't start right now". Enter only prepares the funded request;
  the page starts it (`map_search_address_job`) and hands the result back
  (`map_search_address_finish`).
- Closing. Esc (B) or "Back to the map" returns to the map; the map's own
  Back/Esc, `pause(false)` and Load close both. The query and the area's
  names stay for the next opening (a shown address answer too); a names read
  or address request still in flight is cancelled (its result can no longer
  publish). Changing the query cancels an address request the same way: the
  `AbortController` aborts the fetch, and the job still returns its result,
  which Rust discards. A committed load/arrival drops the owner with the map
  (`reset_scene`; its drop aborts the request); a late result is discarded.
  In every case the job/result keeps its stage loan and the request slot
  until that discard, so a cancelled request can never overlap a new one.
- Accessibility. `role=search` region with a heading; the field is a
  `combobox` (`aria-autocomplete=list`, `aria-expanded`,
  `aria-activedescendant` on the selected `option` of the `listbox`); notes
  are a polite live region; 44 px touch targets; the key hints follow the
  game language (Czech with diacritics, the map's existing informal voice).
- No save field, preference, router, target, actor or game clock. Not per
  frame: results change only on input or a published names read or address
  answer; the page rebuilds the list only when the search `revision` changes.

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
| One address request (URL, ≤ 64 KiB encoded answer, transient serde rows, ≤ 6 decoded candidate hits) | `TemporaryCpu` 1 MiB (the shared `ADDRESS_STAGE`, Native's HTTP stage), reserved before the URL exists; held by the parked job, the running job and its result; on the owner's ledger line | until published or discarded |
| Published address hits | moved into the owner's existing 8 result slots (`ADDRESS_HITS ≤ LOCAL_HITS` asserted; labels ≤ 256 B, in the 16 KiB typed maximum) | with the owner |
| Request slot | a page `thread_local` (in-flight flag + last start), no heap | page |

A refused owner loan leaves the map as it was ("Find a place can't open right
now; the map still works."). All of these appear in
`cpu_ledger.owners.directions`.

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
recovery/resize before publishing). `serviceAddress` runs the owned address
job the same way (after Enter, and from `serviceNav` for a request prepared
while graphics were held); after page shutdown it frees the result, which
releases its loan and slot. `#map-search-attribution` shows the credit; the
results list is `aria-busy` while a request runs. Controller in the search:
D-pad ↑/↓, A choose or look up, B back (text needs a keyboard or the device's
on-screen keyboard).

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

Find a place (`observeFind`), ordinary keys and typing only. Every
Nominatim/geocoding URL is intercepted by one `page.route`: only an armed,
exactly expected request is answered from a local fixture; anything else is
aborted and fails the run, so no live geocoder is ever reached:

- N, F: field focused, the map's pause held, owner prepaid 16 KiB, address
  lookup configured as Source's (endpoint, `reach: map`, `cs`, attribution,
  64 KiB, 1000 ms, 1 MiB stage) with nothing pending; waits for the names
  read to settle.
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
  (Brno): "outside". The search stays open and the Satnav never changes. Up
  to here no geocoding request was made at all.
- Address (`observeAddress`): `Všehrdova, Praha` has no local row
  (`no_match` with names); Enter sends exactly one GET to
  `NOMINATIM?format=jsonv2&limit=6&bounded=1&viewbox=14.3985%2C50.0865%2C14.4155%2C50.0765&q=V%C5%A1ehrdova%2C+Praha`
  (built from the served `index.json` bbox with `URLSearchParams`; the same
  literal is pinned by the Native unit test) with `Accept-Language: cs`;
  pending, in flight, "looking"; a second Enter sends nothing. Backspace
  changes the query: the held request is released with Native's existing
  `Národní 1` fixture row and is discarded (never shown; the slot, pending
  flag, page job and stage loan all return to zero; the changed query keeps
  its own results). Esc, Esc: map closed, play restored. Reopened, query
  kept; `Všehrdova, Praha` + Enter (a throttled Enter, if it falls within the
  second, must send nothing and be explained, then Enter again after 1.1 s);
  the local in-map fixture (the authentic `names.json` Všehrdova point
  [-88.2, 173.0] in WGS84 through this map's k=1 transverse Mercator:
  14.4057677, 50.0830553) is decoded by the shared rules into exactly one
  row `Všehrdova, Malá Strana, Praha`, note `online`, outcome `found`, loan
  and slot returned, the attribution shown. Enter with nothing selected sends
  nothing; ArrowDown, Enter: the map selects it under its own name within
  2 m of the names.json point, Satnav unchanged; "Drive here": it becomes the
  Satnav goal and the Satnav plans to it. Finally every geocoding request
  seen equals the two answered locally, and nothing unexpected was refused.

Not observed: controller and touch in the search, IME, a real clipboard
paste, a missing/oversized `names.json`, the Cache refusals, Load/arrival
with the search open or a names read or address request in flight, address
cancellation by closing, empty/HTTP-error/oversized/invalid answers and a
real network failure in the browser (code paths, and the shared decoder's
Native unit test, only).

## Changed files

- Find a place: `rust/crates/sop-web/src/place_search.rs` (new),
  `directions.rs` (map search owner, `pending_name`, "beyond"), `host.rs`
  (`map_search_*`), `lib.rs`, `Cargo.toml` (web-sys `Url`),
  `rust/crates/sop-native/src/native_map_search/data.rs` (`link_params`),
  `rust/browser/host.mjs`, `rust/browser/index.html`,
  `scripts/rust-browser-navigation-check.mjs`, this file and
  `docs/rust-native-map-search.md`.
- Online address lookup: `native_map_search/data.rs` (`address_url`,
  `decode_addresses`, `Reach`, `ADDRESS_*`), `native_map_search.rs`
  (delegating wrappers, shared constants, new test assertions),
  `native_map_search_main.rs` (shared header constant), `sop-web/src/lib.rs`
  (`browser::read_url`/`UrlFailure`; `read_limited` now shares its `fetch`
  and bounded `read_body`), `place_search.rs` (request, job, result, slot,
  outcomes), `host.rs` (`map_search_address_job`/`_finish`, bounds into
  `submit`), `rust/browser/host.mjs` (`serviceAddress`), `index.html`
  (`#map-search-attribution`), `scripts/rust-browser-navigation-check.mjs`
  (`observeAddress`), `scripts/rust-browser-smoke.mjs` (pinned inputs). No
  dependency or `Cargo.toml` change.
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
An address typed by hand and Enter makes one real request to the public
Nominatim service; that is a person's explicit lookup, not part of any
automated check.

## Not done / open

- No compile, run, device, visual or performance result (also none for Find
  a place or its address lookup: no type check, Clippy, unit test, wasm
  build, browser, network, IME, screen reader or device run in this lane).
- Job targets (no browser missions) are absent.
- Find a place data. The browser plays the bounded Újezd map (25 tiles). Its
  `names.json` is now verified against the authentic Root
  `public/data/ujezd_now/names.json` (2,338 B, 76 names, sha256 `71233add…`
  in the reference identity): `vsehrd` folds to exactly one row, `Všehrdova`
  [-88.2, 173.0], inside the map in indexed tile 2_2; the bbox centre is the
  map origin (tile 2_2). Results past this map are refused, never shown as
  covered: full Prague/country search needs those maps loaded in the browser,
  which is not this slice.
- Online address lookup: implemented (above) but unqualified. Open gates:
  the wasm32 type check/Clippy of the new Reflect-built `AbortController`,
  `fetch` init and `thread_local` slot; Native's existing three
  `native_map_search` unit tests against the moved helpers; the observer's
  intercepted case on WebGPU and WebGL2; real CORS acceptance of the
  `Accept-Language` request by the public service and its `Referer`-based
  identification (Nominatim's policy; a browser cannot send Native's
  User-Agent); a screen reader reading the live note/attribution; and
  touch/controller use. Like Native, the per-page limiter is not the
  application-wide one-request-per-second ceiling the Nominatim usage policy
  asks for across all users; public deployment capacity/provider compliance
  stays with the application developer. `Reach::Anywhere` (Source's dev-server
  worldwide lookup, with Source's "the game reloads there" rows) is not
  offered by this browser.
- Load/arrival with a pending route is covered by code paths, not by the
  observer (Source-save arrival is slow; the existing `--source-saves` check
  remains separate).
- The pedestrian-Eye view of a signalling car still needs human review.

## Original-cabin E dispatch

The R170 ordinary navigation run reached a real driving route, map pause and
GPU recovery, then E failed to leave the Original. Its full Source player had
no City lease, so browser City::interact fell through to the on-foot selector.
That selector deliberately returns no selection while driving or boarding;
Core's cabin action was never reached. This is separate from the genuine
speed/door/ground admission rules.

The browser now dispatches a present Original's seated/boarding E command to
that same CoreGame.interact after the existing Scene-credit, unconsumed-prefix
and City-controlled dispatch guards. Owned cars/cycles retain their existing
branch; on-foot selection and Original ingress remain unchanged. No new body,
clock, boarding path, resource or save field is introduced. The existing Core
play case checks ordinary entry cancellation, complete timed entry/exit and
rejection above the genuine Source exit speed. The existing navigation observer
retains its real E exit/re-entry assertion; device acceptance is still required.
The observer's recovery checkpoint intentionally applies throttle. Before its
safe-door E check it now brakes normally below0.25m/s and waits for actual
Scene credit, unheld Source and consumed contact readiness, with a bounded
wall deadline. It records that real state immediately before E. No velocity,
pose, actor, clock or door proof is injected; the original exit/re-entry
assertions and Source's2.5m/s admission remain unchanged.
