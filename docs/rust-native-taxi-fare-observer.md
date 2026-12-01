# Ordinary-control full Taxi fare observer

`scripts/rust-sedan-smoke.mjs --vehicle=taxi --taxi-fare-check` is an opt-in
practical observer. It is separate from `--taxi-mission-check`, whose qualified
offer/brief/wait/pause/give-up path is preserved. The two flags are exclusive.
No native runtime, source rules, renderer, spawn, clock, reward or car velocity is
changed by this script slice. Its CPU self-test launches no game or GPU.

Example for Root's exclusive device run after the real mission consumers load:

```powershell
node scripts/rust-sedan-smoke.mjs --vehicle=taxi --taxi-fare-check --data=public/data/praha_now --seed-profile=docs/evidence/rust-map-seed/1796120036036-47364/profile --seed-slot=hand:1796120040582 --near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin --binary=.codex-attachments/qualified-binaries/f9ca9ccc/sop-native.exe
```

Supply the actual existing near-bank cache path and current binary. `--data=DIR`
defaults to the existing Újezd data. The seed retains its genuine latitude,
longitude, job fields and clock; only the existing derived car/heading fields
change. The seed must belong to the selected map: a genuine fresh native manual
save can establish that map's baseline at the same geographic site. Imported
saves are not renamed to bypass map identity. The original Újezd scenario retains
its noon guard; broader-map saves retain their actual valid Source week clock.
Its geography is checked against the original Újezd reference projection,
then projected into the selected actual map. Index/lines/signals byte hashes, a
composite manifest hash, map version, projection and initial local point are
recorded. This is not a hash of every tile payload. Cross-map use of the Újezd
facade cache is refused. Source places and RNG are not clipped or rerolled to
force a convenient destination. The existing fixed one K replacement is the same
ordinary offer-control test in both branches, independent of plan convenience.

After the real two-line first briefing, the fare branch uses current graph
directions and ordinary Physical inputs. It preserves the 110m visibility gate,
then routes toward the actual waiting person's position. Pickup requires a usable
endpoint within7m and a stopped car within10m; Source Crowd owns the actual Flee
approach and retirement into cargo. No synthetic passenger seat animation is
asserted. The exact retired full City ID must disappear and cargo must be the same
actual controlled City car key, not another Taxi or merely the same slot number.

Delivery uses the pinned actual plan destination, usable endpoint within10m and
the unchanged Source14m/speed conditions. Close approaches use 1m/s ordinary
feedback and single fixed steps. Full-fare road cruise is9m/s and turns3m/s with
early braking from actual next polyline segments. These are external test-driver
inputs, not new runtime handling. Existing offer/cancel defaults remain6/2, and
the existing playable-route defaults remain3.5/2. All simulation steps stay1/60s.
Missing coverage, unreachable endpoints, a blocked route or Source timeout fail
honestly; there is no straight-line shortcut through unknown collision geometry.

Single-step cargo and terminal boundaries retain actual remaining-time ratios.
The observer checks the Source rounded base-plus-average-spare-time bonus,
Wallet balance, done/failed/earned projection, taxis+4 and couriers-2 with actual
clamping. It never expects a preset reward. Source completion releases the
reservation. A free-side dropoff must produce a new real full-ID Crowd person;
if both sides were blocked, Source can finish without a new actor, and that
observed no-new-actor branch is recorded explicitly. Spawned/retired counts and
same-step Crowd differences distinguish it without inventing a person or Look.

The existing timed E/cancel/remount, short Physical motion, pause, F5/source save,
menu reload, GPU recovery and fresh-process reload follow. Every saved and
reloaded mission projection/reputation/Wallet value must retain the actual fare
result without replay. Third/normal-overhead completion PNGs require Root's real
review; counters do not certify passenger pixels or complete Taxi feature parity.

Bounds retain the existing whole-session and owned-child cleanup. Each leg has
120s wall time, at most256 query attempts and bounded Source geometry; delivery
allows at most36,000 real fixed steps while the unchanged Source deadline remains
authoritative. The whole observer writes only the first8 full <=2MiB directions
files and at most256 hashed summaries across all legs. The fare trace is capped
at80 rows (the old path remains56); no actor or query history grows without bound.

## Known real-data refusal, not a steering workaround

The preserved Újezd offer receipt `1796118956202-18152` selects a replacement
destination at north748.54m, beyond the actual map's north556.19m. Its real waiter
is near(-128.315,-74.905), while the drivable endpoint is(-127.012,-104.308).
The direct segment crosses source building `way/28902054`. Neither a wider
endpoint tolerance nor a direct-line drive would qualify a complete fare. The
earlier first offer also ended2.64m beyond that map's south extent. Actual broader
prepared map data may provide a completing ordinary plan; this script does not
change those source places or hide outside-map failures. A safe sensor-validated
curb route remains a separate possible follow-up if an actual stop requires it.

## First broader-map attempt

`1796119821988-17956` preserves the native refusal of an Újezd save on Praha.
Root then created an actual fresh Praha game at the same latitude/longitude and
saved through the ordinary native writer: `rust-map-seed/1796120036036-47364`.
Source accepts that unmodified foot save; it retains its actual Tuesday clock,
zero jobs and reputation, and prepares 613 real places and 25 local collision
tiles. The owned process exits 0. No imported area, coordinates or clock changed.

The next actual attempt `rust-taxi-smoke/1796120231619-44000` on the frozen
`f9ca9ccc` executable (source `6324c995`) drives to and picks up a genuine waiter.
Source retires its full person identity once and cargo becomes the actual
controlled Taxi key. Delivery remains pending: the route query requests graph
receipts beyond render residency and exhausts its bounded retries while stopped.
There is no payout or completed fare. This is a navigation-loading integration
blocker, not evidence that missing graph coverage is an empty road network.

## Explicit metadata readiness in the observer

New hosts publish `route_navigation` with requested/ready/preparing/error and
the actual served endpoints, planner and metadata diagnostics. Before an initial
or revision-triggered `DriveRoute`, the observer requires this service to be ready
for the current live mission target. A50m target tolerance inside the native500m
corridor permits the actual waiter to move between redraws; a previous pickup's
ready state cannot authorize a destination roughly a kilometre away. Unrequested
interest waits for a redraw. An explicit error or requested non-ready state with
no pending work fails as blocked. A missing receipt after explicit ready is an
inconsistent readiness failure, not another rapid query retry.

Readiness waiting has its own bounds:1200 polls,7200 admitted fixed steps and60s
cumulative wall time per leg, within the existing leg and Source deadlines.
Each wait advances ordinary handbrake inputs (six fixed steps normally, one on
the close pickup/dropoff legs), awaits a10ms event turn for real IO, then reads
status again. Source time is not paused, patched or forgiven. These polls do not
spend the256 authoritative query budget. First/last service status and bounded
wait totals enter the approach receipt. Older binaries with no such property
retain the original query behavior; null or invalid explicit status is not a
legacy-ready fallback.

Focused CPU observer checks cover delayed scheduling, active preparation, stale
pickup versus current dropoff goals, typed blocked/error states, bounded timeout,
event turns, clock advancement and single-step close boundaries. They do not
claim that the new native metadata service has completed a real fare.

Focused CPU commands:

```powershell
node scripts/rust-sedan-smoke.mjs --self-test
node scripts/rust-route-smoke.mjs --self-test-control-batch
node --check scripts/rust-taxi-fare-check.mjs
```

They cover actual existing source constructor/save acceptance plus observer
lease, delayed submission, route readiness, early corner braking, real-reward
arithmetic and projection checks. They do not execute or qualify a completed fare.
