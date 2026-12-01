# Native mapped traffic signals: logical provider

This checkpoint ports source `Signals.light` and `Signals.ahead` for the existing
ordinary traffic controller. It does not install a native provider, draw signal
heads, create posts or qualify a live junction. Main/NativeTraffic wiring and an
ordinary red-stop/green-resume scene are the next integration gates.

The host cold-decodes the actual map's `signals.json` with
`sop_world::signals::Source::decode(index_arc, bytes, graph_budget)`. The successful
Source retains its map-index Arc, raw SHA-256, typed immutable catalogue and
logical memory counts. Check `source.owns(&actual_index_arc)` before installing
it against that map's navigation graph. Index data is already owned elsewhere;
its underlying arrays are not charged a second time. `source.catalogue()` exposes
the core table. A successfully decoded empty document is genuinely available
without signal rows; missing files, fetch failures, malformed data and resource
errors remain distinct caller errors. They must not be changed into an empty
table or an all-green/all-red placeholder.

The existing controller's Query callback can use:

```rust,ignore
let time = clock.t; // One actual source Clock snapshot for this traffic update.
let mut query = |route: &Route, front, speed| {
    source.catalogue().ahead(graph, route, front, speed, time, false)
};
let signals = SignalProvider::Query(&mut query);
```

Current admitted NativeKnown ordinary agents have no reckless producer, matching
the source default `reckless=false`. The core helper accepts an explicit future
reckless input, but this checkpoint adds no actor field or synthetic trait.
Query's existing arguments are front distance (metres) and current speed (m/s),
not deceleration. Query ABI, traffic movement, Physical handling, routes, clock
advancement and RNG policy are unchanged.

Time is the actual source Clock's seconds into the week, including its weekly
wrap. Do not substitute frame elapsed time, seconds since midnight or a separate
signal clock. Each junction runs `g0 + g1 + 10` seconds, with 3-second amber and
2-second clearance after each green. Red+amber READY starts strictly after the
last 1.5 seconds of the cycle. Phase and negative-time wrapping preserve the
source's two JavaScript remainder operations and their operation order.

`ahead` walks the existing route legs while accumulated distance is below 70 m,
including the real trimmed lanes and connector curves. A stop line is
`clamp(edge.path.length - stop, leg.start, leg.end)`, measured from the car's
actual route station and its front. Already-passed lines become green for this
query. A non-green light ahead sets `held` even if stopping is too late; the
controller uses that independently of stop distance for queue/jam behavior.
Stopping requires gap strictly greater than -0.5 m and required braking strictly
below 3.5 m/s² at amber (1 for a genuine reckless actor), or 7 at red/READY.
The returned distance is at least zero, otherwise Infinity. The existing
controller applies its own source `sqrt(6*max(distance-.3,0))` target cap.

No map geometry, strings or scratch buffers are allocated by a successful hot
query. A cold sorted index references retained source rows; lookup uses borrowed
edge IDs. Actual graph ownership is checked, and up to 4,096 visited route legs
are bounded. The table owns no mutable clock or RNG. GraphBudget holds its
retained typed charge and releases it on drop. Limits cap 4,096 junctions,
16,384 car and walking edge rows, 65,536 combined heads, 256-byte IDs and 16 MiB
typed storage. The JSON adapter checks its 4 MiB encoded limit, depth/structure/
string bounds and a stricter 32 MiB logical parse/output overlap envelope before
decoding. This is logical allocation accounting, not an allocator/OS RSS claim.

The actual current Újezd document is 1,776 bytes, SHA-256
`9ae051ddab57db8ed1ecd071265539f2736009d8aae5d21b468d1c4b0502356a`.
All six junctions, 13 car-edge signal records and 25 pedestrian heads on 18 edge
records are retained, including every surveyed pole coordinate and pedestrian
heading/phase. No visual placement or height has been invented. The first
junction's real incoming IDs include `331448294>1235949541>0`,
`2100509957>2100509959>0` and `1235949541>2100509959>0`, around Újezd/Vítězná
west of the current Zborovska route. Its source schedule at Monday noon is red
on phase 0, with its next green after six actual clock seconds.

`scripts/rust-reference-signals.mjs` executes the actual TypeScript declarations
and actual lane/Route builders in CPU-only Node. Its compact fixture pins source,
extractor, data, index, input-tile, Node and TypeScript provenance. It covers 132
phase-boundary observations over the six actual junctions and 96 queries on the
first real junction's source lane/connector geometry. Tests compare strict phase
codes/held decisions and route distances, retain all source head metadata,
reject invalid/foreign/budget inputs and verify repeated queries allocate
nothing. These component checks do not claim a live stop, visible signal or
traffic performance result.

The source logical ahead lookup does not depend on visible head gathering and
does not filter tunnels merely because visual `Signals.add` skips them. Its
ahead schedule also does not switch off when a pole is knocked down. Future
rendering must separately reproduce actual graph registration/forgetting,
surveyed or source-derived kerb positions, bridge/ground height, shared-pole
deduplication, source street/overhead optics, actual phase colors and real
post/knock darkness. The retained pedestrian data must not have its phase
inverted a second time: the source already authored each walking phase.
Source `against` is a view-local, facing-sensitive head query used by player/
crossing behavior; a global table lookup is not a qualified substitute. Glow,
flare, mirrors, post audio and player signal infractions remain open consumers.
