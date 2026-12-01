# Native mapped traffic signals: logical provider

## Native application wiring, 1 December

The production `--traffic` path now requests the actual map's `signals.json` once
on a cold worker after the streamed index and navigation budget exist. Local and
HTTP reads apply a 4 MiB limit before buffering the format. The completion checks
the retained map-index identity; each new traffic owner checks that same index and
actual graph budget before installation. Missing, rejected and failed inputs stay
visible in `traffic_signals` status, with traffic held before population or motion.
They never create an empty table or placeholder phases.

The host supplies the actual `Progress.clock.t` before each traffic update. The
shared provider checks it against `Frame.clock`, and GPU recovery or same-map save
loading retains the immutable table. Source status reports its raw hash, counts,
logical bytes and preparation bound separately from the traffic owner's provider
and query state. `rust-traffic-smoke.mjs --signals-check` verifies the installed
actual input and records exercised queries; it does not qualify a live junction's
red-stop/green-resume behavior or rendered heads by inference.

Strict native all-target Clippy and the affected bounded local/HTTP asset-reader
check pass. The first sandboxed HTTP fixture was denied by Windows socket access
error 10013; the permitted loopback-only run passes without source changes.

Executable `0491d412f9bb0e58e589b4a02f1d2977b6f1faadcc6e268d59c9a4df9594d792`
from native source `e61badf7` passes actual receipt
`docs/evidence/rust-traffic-smoke/1796105234541-3388` with
`--signals-check --fast --noon --crowd --seconds=10`. It loads all six junctions,
13 car-edge records / 19 car heads and 18 walking-edge records / 25 pedestrian
heads, with the actual raw input hash above. Eight real cars and one civilian
advance; ten recorded controller samples exercise the provider, including
non-green and finite stopping-distance decisions. Pause freezes the actual
provider/traffic state and GPU recreation retains it. Nine captures were reviewed.
The immutable Source reports 4,461 CPU bytes, its shared Arc footprint 4,477 bytes,
and the native adapter 96 bytes; these are logical shared counts, not independent
allocations to add for every consumer.

The earlier run `1796105188399-25764` remains failed: its requested near-traffic
assertion saw no near-detail draw during the ten-second window (nearest encounter
73 m). Its actual table and queries were ready; the subsequent bounded provider
check uses the ordinary traffic bank and does not qualify near-car detail.
Neither run establishes a witnessed same-car red-stop/green-resume junction scene,
rendered signal heads, audio, density or performance acceptance.

## Component boundary

The initial component ports source `Signals.light` and `Signals.ahead` for the
existing ordinary traffic controller. Its CPU evidence alone does not establish
application wiring, drawn heads, posts or a live junction. The connected evidence
above is separate; an ordinary red-stop/green-resume scene remains an integration gate.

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

## Native adapter

The additive `native_traffic::signals::prepare(index_arc, &graph_budget, raw)`
can run on the cold IO worker. Move a clone of the actual
`Navigation.drive.budget()` into that worker; do not make a parallel budget or
graph. Source retains one extra handle to that same reservation owner and
`uses_budget` compares Arc identity through `GraphBudget::same_owner`. The
native install verifies both the map-index and existing traffic budget owners.

For each new production NativeTraffic owner, call `require_signals()` before
initialization. After the genuine file succeeds, install its retained Arc once
with `install_signals(source_arc, &index_arc)`. `signal_status().ready` means the
table is installed; do not reinstall based on `time_ready`. Installing the same
Arc again is idempotent, while a different source owner or foreign map/budget is
rejected before replacement. Existing no-signal component APIs remain explicitly
unrequested and retain their prior behavior. Production startup must keep the
actual fetch/decode error and withhold population/initialization/movement until
the required source is ready; this adapter performs no file/network IO.

Immediately before initialize or each advancing traffic update, call
`set_signal_time(progress.clock.t)`. The finite week-clock value must equal the
existing `Frame.clock`. A requested missing table or missing fresh time returns
`Held::Signals` before RNG, actor initialization or movement. Paused/ground holds
preserve a supplied token; an actual controller advance consumes it, so omission
on the next step cannot silently reuse the old phase. Every agent query borrows
the same table, graph and time with source ordinary `reckless=false`; no per-car
Arc clones, scratch allocation, clock or RNG are introduced. Held steps clear
transient event/honk outputs rather than replaying them. Existing latched fatal
faults remain errors and cannot be masked by a later missing-time hold.

`NativeTraffic.status().signals` and the Copy `signal_status()` expose requested,
ready, time_ready, supplied_time, last_time, source_hash, counts,
source_cpu_bytes, adapter_bytes and last advancing-frame queries
`{queried, held, stopping, nearest}`. Source CPU bytes are shared ownership,
including the source Arc control block; count them once even if Main also
retains that Arc. Its core table is already charged to the actual Navigation
GraphBudget. Adapter bytes describe its fixed inline state separately.

Two CPU NativeTraffic tests exercise missing/foreign/stale input lifecycle and
an ordinary same-ID actor stopping at the first genuine mapped stop line, then
resuming after actual Clock.advance reaches source green. The movement test
uses the owned-body step path, real source lane/connector geometry and explicit
flat reference support; it does not certify native Prague heights, GPU views,
audible output or a live junction. Existing NativeTraffic component tests retain
the explicitly unrequested path. Main installation and real scene acceptance
remain integration-owner work.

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
