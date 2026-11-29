# Transit timetable preparation

This slice provides shared data readers and schedule arithmetic. It does not
create native transit vehicles, prepare paths, move passengers or implement
boarding, rides, driving, doors or arrivals. Those features require the shared
movement, vehicle and interaction contracts.

## Documents and schedules

`sop-world::timetables::parse_trams(bytes, Limits)` and `parse_metro` apply the
actual shallow shape rules in `src/main.ts` to a bounded JSON document. Returned
documents expose immutable `raw()` and `lines()`, retaining opaque geometry,
station and extension fields. Array order and original line references remain
available to the integration owner; this slice invents no transit IDs.

Source parsing and runnable schedule extraction are separate:

- Tram source validation checks the required scalar types and outer array shapes;
  it does not validate nested stops, turns, speeds or optional `perHour`.
- Metro source validation checks station fields, pairs and optional track/distance,
  while requiring only that `perHour` is an object.
- `document.timetable(index)` requires three hourly arrays with at least 24 finite
  numbers each. It consumes the first 24 values and preserves any suffix in the raw
  document. Negative finite rates retain the source arithmetic.
- Missing/null/false/zero/empty-string tram `perHour` uses source fallback service;
  truthy malformed values produce a schedule error. A parsed document or extracted
  timetable alone does not establish usable route geometry or runnable transit.

`sop-core::timetables::HourlySchedule` owns fixed weekday, Saturday and Sunday
rows. `per_hour(&Clock)` and `metro_opens(&Clock)` use the stable shared Clock API.
The metro opening-hour search deliberately scans the current day's row for the
next 24 hours, including across midnight; it does not switch to tomorrow's row.
`TramTimetable` applies source fallback service (night before 05:00, day otherwise)
and source target rounding at 5.5 m/s mean speed. `target` returns a source scalar,
not an allocation count; the host must impose a population bound before spawning.

`TramScheduleClock::update(&Clock, dt)` ports only the scheduling prefix of
`Trams.update`. It records the last weekly clock time, checks the strict
120-second jump threshold and advances the strict `< 0` two-second management
timer. Its result tells the owner to lay out service before managing it. The
owner must preserve source-protected rider, driven and for-player vehicles;
this helper does not remove or add anything itself.

`MetroClockProgress::move_to(&mut Clock, elapsed)` applies the exact monotonic
`Metro.moveTo` clock rule. The host owns the ride timeline, waiting, loading pace,
skip and arrival transitions. None of these per-step helpers allocates.

## Bounds and JSON profile

Defaults are 16 MiB input, 64 container levels, 500,000 structural values/object
keys, and 512 lines. An iterative preflight checks bytes, depth and node budget
before allocating a `serde_json::Value`; the depth limit remains at most 64 even
if a caller requests more. Errors distinguish resources, JSON parsing, source
shape and unavailable runnable schedules.

These world readers accept ordinary generated UTF-8 map data. They do not claim
the save reader's lossless JavaScript-string preservation. JSON.parse accepts
opaque lone UTF-16 surrogates and overflowing numbers that `serde_json::Value`
cannot represent; these readers return an explicit JSON-profile error. Deep
otherwise-valid opaque data returns a depth resource error. Actual source
counterexamples are recorded in the fixture. Unknown fields within the bounded
finite/Unicode profile remain unchanged as JSON values.

## CPU evidence

`node scripts/rust-reference-timetables.mjs` runs the actual source parser
functions from `src/main.ts`, actual `perHour`, `target`, `opens`, `moveTo` methods,
and the first five statements of `Trams.update`. Its renderer/movement methods
are replaced only with call recording; it never constructs a game or scene.
Source and actual asset SHA-256 hashes record provenance.

The fixture includes 64 parser cases, 672 schedule observations across all seven
days and 24 hours, 19 jump/management steps, metro progress traces and malformed
runtime schedule observations. Four real documents (`centrum_now` and `praha_now`
tram/metro assets) are parsed in CPU tests, checking source line references,
geometry/station counts, rates and opening hours. Eight Rust tests cover this
evidence plus resource limits and explicit unsupported JSON profiles.

This preparation is not Stage 7 acceptance. Native transit integration,
funicular/ferry scheduling, route simulation, passenger state and full
boarding/ride/exit scenarios remain open. No GPU or performance claim is made.
