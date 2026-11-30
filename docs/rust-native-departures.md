# Native scheduled bus departures

This slice prepares the source scheduled-bus fallback for a native HUD. It does
not create buses, live ETAs, boarding, tickets or a new clock/save schema. Main
wiring now loads a bounded local catalogue through `--departures=DIR` on the
startup worker. `--stop-sign-cache=FILE` optionally prepares the matching source
Canvas cache. Normal walking and sign/HUD device captures remain integration work.

The host retries actual pavement placement at quarter-second cadence, at most
16 nearby candidates per update, using complete source-ordered tile graph
receipts within 30 m and actual prepared road/support/solid queries. Missing
receipts or carriageway data remain pending. Scratch owns at most 4,096 shared
edge references and releases them after every attempt. Placement sets the
street tangent heading, as the source does. Status exposes these pending reasons.
HUD lines are cached by revision; full UTF-8 rows remain in status while the
current bitmap HUD uses readable Czech transliteration. This is a partial UI
coverage limit, not a claim of complete localization.

The source is `src/buses.ts` (`parseBusLines`, `scheduledBuses`,
`busTimetableShard`), `src/busstops.ts` (merging, pavement placement and nearest
sign), and the quarter-second/eligibility prefix of `src/board.ts`. Tram boards
need actual moving tram positions; their hourly rates are not fabricated into
individual departures. The native table labels these rows **Scheduled**.

## Actual map and integration route

The source generator with the cached PID feed for 24 November–7 December 2026
produces **no bus routes in Újezd**. Its 44-byte `buses.json` is
`{"lines":[],"timetables":[],"pilot227":null}`, SHA-256
`869407ee34c69a820d06a356b31c0b5f4bd217b1aa25013260f54c3b53c788a8`.
Švandovo divadlo is a tram stop in this feed. Existing public Centrum/Prague bus
files predate the platform/timetable fields. Neither is silently called ready.

The owned evidence output `.codex-attachments/nearby-stop-data/centrum_now/`
contains actual new source-generator output: 35 lines, 1,545 points, 142 stops,
44 shards, 29,776 calls and 1,271,130 encoded bytes. The largest asset is 111,008
bytes. `centrum-manifest.json` pins every file. The feed SHA-256 is
`20ea60ef064308e411d445294d0589d68f3530e9dc1dc4ab5ed225fc6fcfc261`;
the actual generator SHA-256 is
`311bc4ad503c9133a56bd16279593ccce12d0137c64c1aad0b233f3d711d6d21`.
No shared public data or PID feed was modified and no network request was made.
Generation invokes the existing `pipeline/build_buses.py` with its existing
`pid_timetable.feed` replaced only by the explicit cached ZIP path and `OUT`
replaced by the lane evidence directory. `osm_area.AREAS` supplies the exact
existing Centrum box, `[14.390,50.068,14.450,50.095]`.

Use the existing `public/data/centrum_now` world, whose generic format-2 native
reader supports the 18×13, 250 m map. Bus 194's **Malostranské náměstí** is in
actual tile `4_8`, with existing JSON, heights, IPR and levels data:

| Platform | Direction | Source path stop (east, north) | Heading | Shard |
| --- | --- | --- | --- | --- |
| U361Z4P | Florenc | −1109.3238, 705.9146 | 1.4685261 | 29 |
| U361Z6P | Nemocnice pod Petřínem | −1109.3163, 705.9880 | −1.6730666 | 27 |

These are source path positions, **before** pavement placement; raw GTFS stop
coordinates differ slightly. The host must place the signs against complete
actual nearby graph receipts and ready ground. For the live check, create a fresh
isolated source-compatible save about 20 m south of a successfully placed sign
(initial candidate around −1109,685), qualify its real ground/solid support, then
walk normally to that sign. Compare the displayed next departure with the shared
Progress Clock. Use the existing isolated source save/load flow to change its
clock to Saturday and verify the next eligible quarter-second sample. User
profiles are never edited. No new gameplay clock command is required.

Source signs are procedural `src/stopSign.ts`: a red two-post frame approximately
3.13 m high, a bus pictogram, name/line/destination inserts painted through Canvas,
and an overhead pole/name. They are **not already in static map geometry**.
Native StopSign geometry/text rendering is an explicit dependency; the scheduled
HUD backend alone does not complete the visible stop. Full UTF-8 stop/headsign
text is retained; the native bitmap font's Czech coverage is also still a host
presentation gate.

## Host API

`sop_world::timetables::buses` owns `Routes`, `Book`, `Stops`, `place`, `Ground`
and borrowed `Departure` rows. `Routes::decode` reports the declared 64 shard bits.
Each stop retains ordered `(line,halt)` contributor indices, so the renderer can
derive exact source deduplicated ref/destination and the four preceding/five
following names through cold-worker `Routes::sign_descriptor(&Stop)`. Its owned
serializable descriptor retains source build order; the actual StopSign's locale
sort belongs to the presentation preparation. Bus platform IDs are timetable identities: source bus StopSign
does not print them as invented platform letters.
`Book::insert` installs a whole validated shard transactionally; failed insertion
does not mark it loaded. `Book::departures(platform,&Clock,&mut [None;256])` uses
fixed caller scratch and borrows immutable text. Previous-service-day calls after
24:00, day kind, the source −1…7-day scan, first matching call, exact HH:mm/day
labels and stable ETA/numeric-line sorting follow the source. It does not interpret
GTFS service dates as today's real network timetable.

The new child `native_departures` is ready for an integration-owned `mod` line:

1. On a worker, `Prepared::decode(routes_bytes, [(shard,bytes),...])` requires
   every declared shard. Data must share the world's local CRS. The host can read
   the generated transit directory separately from the world asset directory.
2. Before installing, prepare each relevant stop through `place(&mut Stop,
   source_ordered_edges_near_30m,&mut Ground)`. Missing graph/ground and absent
   pavement are explicit outcomes. Root supplies actual loaded/on-carriageway/
   solid queries; `on_road` returns optional actual `Ground::road_at`, and unknown
   road produces `Placement::MissingRoad` without changing the sign. No clear
   pavement or flat floor is invented. Placement may be
   retried when actual receipts/ground become ready, following the source 250 ms
   retry rather than querying every frame.
3. Install the current worker generation into `State`. Call `update(dt,&Clock,
   actual_x,actual_y,actual_on_foot_board_eligibility)` with source render dt.
   Source eligibility is `!ride.on && !inCar && !inHeli && !walker.flight &&
   !walker.onRoof` (`main.ts`); the host supplies only admitted actual state.
   It retains the strict quarter-second sample and 9 m/15 m sign hysteresis.
   Pass zero dt while paused. A source page-equivalent replacement calls
   `reset_scene()` to reset selection/cadence and immediately sample the loaded
   clock while retaining native immutable assets and qualified placements.
4. Draw cached `lines()` for `Availability::Ready` (or its explicit
   `ScheduleAbsent` explanation). Structured `rows` retain
   the full list and absolute departures; presentation shows at most six plus an
   explicit remaining count. `revision()` changes only when visible lines change.
   `Pending`, `Absent`, `Failed`, `Unplaced` and `Away` remain distinguishable.

The child performs no file I/O, JSON parsing, clock advance or vehicle work in its
HUD update. It does text work only at an eligible source quarter-second sample;
ordinary frame draws borrow cached lines. Source live tram priority and live bus
rows must integrate later rather than silently pretending the scheduled fallback
is a complete StopBoard replacement.

## Bounds and focused evidence

Routes: 8 MiB encoded JSON, 512 lines, 100,000 points and 4,096 stops. Shards:
4 MiB each, 64 identities, 4,096 platforms, 256 refs/platform, 200,000 calls,
32 MiB aggregate encoded bytes and separately 32 MiB charged retained payload.
Actual Vec/String capacities plus platform metadata allowance are charged before
installation. Parser/drop depth is capped at 64; input node bounds apply before
building Value trees. Worker parse scratch, allocator/BTree bookkeeping and
temporary overlapping old/new owners are separate from retained payload.
These are generated finite-number/UTF-8 documents; universal JSON.parse opaque
surrogate/overflow compatibility is not claimed. Source shallow acceptance and
typed runnable extraction remain distinct.

Placement refuses over 4,096 nearby edges or 65,536 path points. Sampling uses
the retained 50 m stop grid and fixed 256-row scratch; no graph-edge ownership is
retained by signs. Query scans and stable insertion ordering are bounded by the
admitted calls/refs, with no scheduled query heap allocation. Bounds refuse whole
inputs, never truncate a policy or silently discard routes.

`scripts/rust-reference-bus-departures.mjs` extracts just the real 194 stop data
and actual source functions into a 37 KiB focused fixture: ten real schedule
queries, four service-day cases and six source placement outcomes against actual
Centrum `4_8` DriveGraph with explicitly injected ground cases. The latter checks
the placement algorithm, not equivalence to real native road/solid rasters.
The native owner test covers cached text, a real shared Clock jump, pause cadence,
sign hysteresis and unavailable outcomes. No GPU/device/performance run occurred
in the lane.

The ignored `actual_generated_asset_directory_is_complete_and_bounded` check
runs only with an explicit `SOP_BUS_DEPARTURES_DATA` directory and `--ignored`;
it validates all 44 actual generated shards through the same Prepared API. It
does not download/generate assets or substitute a fixture for missing live data.

Validation: the four focused departures/placement/owner/resource tests and four
existing timetable tests pass; strict all-target `sop-world` Clippy passes. The
explicit full-asset check also passes: 109 platforms/merged signs, 29,776 calls,
44 loaded shards, 1,238,215 encoded timetable bytes and 2,513,690 charged retained
payload bytes. The separately encoded routes file is 32,915 bytes. These CPU
results prepare the integration; they do not claim a native walking/HUD receipt.
