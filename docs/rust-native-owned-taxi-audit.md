# Taxi ownership dependency audit

This is a proposal, not native Taxi admission. Inspected at branch base
`b7b9fc63`, against the unchanged source reference used by the port.

## Shared body ownership and source capture

Source `main.ts:1356` takeSeat and `main.ts:1330` leaveCar are shared for an
ordinary empty Taxi and the other road cars. GetIn supplies their timed entry
and exit callbacks. There is no Taxi-specific driving controller or mandatory
driver fare meter in those paths. Native must retain the real City lease,
private empty-cabin proof, original Hatch and reserved return slot; a Taxi
traffic agent remains occupied, and generic detach never certifies vacancy.

The smallest proposed profile is Default `Schade|Avanta|1.5 T`, catalogue
variant ID `taxi`. Its source dimensions are4.6 by1.82 by1.45m, mass1450,
accel10.5, vmax43 and grip8.5, with the already-qualified actual axles and doors.
Null/base Taxi, unknown names, other styles/engine families, armour, courier
boxes and unsupported cold dents would remain closed.

A CPU probe loaded the actual authored models, constructed the original
`Car('taxi')`, called original setVariant, and executed the original main.capture
car expression extracted with the TypeScript AST. The constructor consumes two
RNG draws even with explicit paint. Unlike ordinary classes, source TYPES.taxi
forces `#e9c62f`; input `#12AbEF` is not retained. ram, courier and radio are
undefined. At damage8.5 the actual capture is:

```json
{"type":"taxi","paint":"#e9c62f","variant":"Schade|Avanta|1.5 T","damage":8.5,"broken":0,"blows":[]}
```

The full source Taxi catalogue has18 records: six with engine ID `taxi`, ten
with positive street frequency, and further app-only records. Names containing
Hybrid, Plug-in or Elektro must not be used to infer a new engine family. The
proposed first profile has no `ENGINES.taxi` entry, so `audio.ts:446` genuinely
uses PETROL. Native engine_kind already supplies that same fallback without a
DSP change. Other actual engine IDs require their own checked admission.

## Passenger booking is a separate actor role

`taxi.ts` Taxis manages a hired Traffic agent. `enter()` at line341 only succeeds
when a booked car is waiting within7m; it hides the Walker and sets passenger
state, without takeSeat or player Car ownership. Its update at line373 advances
distance/fare only while riding, charges on passenger exit or funds exhaustion,
and cancels a ride when the real agent leaves Traffic. `main.ts:1393` checks
this role before ordinary vehicle interaction. An empty restored-player Taxi
must not be treated as a booked passenger car, and ordinary admission must not
invent or bypass a hired driver, booking, wallet or fare consumer.

## Automatic job offer is a real missing dependency

Normal source Missions.auto defaults true (`missions.ts:458`). Missions.vehicle
classifies an owned Taxi from actual `inCar.type`; update at line632 watches
that role and, after more than2.5 seconds, proposes the first matching job once.
It does not start the fare automatically. J accepts; K declines by asking for
another suitable offer; timeout or leaving the required vehicle clears the
offer. Acceptance starts the actual JOBS taxi plan (`jobs.ts:106`), including
passenger pick-up/drop-off, wallet reward, faction progress and repeat offer.
The source test option `go` disables unsolicited offers, but normal desktop
play does not.

Therefore a plain shared-control Taxi is mechanically possible, but it does not
qualify the normal source Taxi experience while this offer/accept/job chain is
absent. Proposed choices for integration review are a deliberately labelled
NativeProfile ownership slice with booking/jobs explicitly unavailable, or a
preceding real offer/job contract slice. No fake meter, stub passenger, invented
reward or silently disabled source offer is proposed. Main, production gates,
world, renderer, Cargo and source files are unchanged by this audit.

The eventual ordinary-control scenario would use a source-valid exact yellow
Taxi save, quick cold seat, timed E exit/walk/cancel/remount, short Physical
drive, source capture/menu/fresh load and GPU recovery. NativeCockpit remains
unsupported and uses chase. Parent owns live visuals/audio/GPU acceptance.

## Prepared owned-Taxi observer

The existing observer now accepts `--vehicle=taxi`, with exact
`Schade|Avanta|1.5 T`, engine ID `taxi`, near class6 and Source-forced paint
`#e9c62f`. Its isolated source-compatible test seed changes only the car subtree
and saved heading; undefined ram/box fields stay absent. It retains the original
Hatch, actual City lease and ordinary timed E/walk/cancel/remount, Physical drive,
pause, save/menu/fresh-process reload and GPU recovery sequence. Seated Eye
requires the unsupported-cockpit chase policy. `--formed-check` remains limited
to the genuine Sedan/Coupe families; no formed Taxi readiness is invented.

CPU-only checks (no game/device):

```powershell
node scripts/rust-sedan-smoke.mjs --self-test
node scripts/check-rust-owned-suv-source.mjs --class=taxi
```

The first executes the original Taxi constructor with deliberately different
requested paint and checks the actual source save validator. The second executes
the original constructor/setVariant plus main.capture car expression, checking
the sole admitted named Taxi case and the omitted source fields.

After real production mission/offer/passenger prerequisites are connected, Root
can run the existing command with `--vehicle=taxi`, the genuine noon foot seed
profile and actual near-traffic cache. This script change does not enable native
Taxi admission and does not qualify booking, automatic offers, acceptance,
passengers, fares, wallet or job completion. Its receipt explicitly leaves
`taxi_mission_qualified` false; connected mission observation is separate.

## Practical offer and waiting-person checkpoint

The same observer has optional `--vehicle=taxi --taxi-mission-check`. Root runs it
only after the real runtime, mission progress, complete places, Crowd and all-Look
render consumers are connected. Every owned Taxi run now requests `--crowd`, even
without the optional check, because those consumers are actual admission needs.
The genuine supplied foot profile must have zero Taxi completions for its first
briefing; the script never patches job progress, place, spawn, clock or RNG.

It observes the automatic offer after more than2.5 advancing seconds, ordinary K
replacement, J acceptance and both explicit Enter/briefing advances. Captures
preserve the actual view while the conversation is modal; the world clock keeps
moving and each line stays until its ordinary advance. K need not produce a
different plan: its actual sequence and reset20-second offer prove handling while
both source plans are retained. The wrapper is exactly `taxi_mission.runtime`;
there are no guessed field aliases or fake completion commands.

After the second briefing the observer requests actual current graph directions
through `{op:"drive_route",x,y}` and drives ordinary Physical controls toward the
recorded pickup. It requires `reached:true`, matching navigation revision, aligned
Source points/stations/levels and endpoint gap at most90m. Partial routes,
out-of-map goals and no-route remain explicit refusals. Missing receipts get a
bounded stopped wait while ordinary source time continues; querying itself has no
streaming, clock or actor mutation. No alternate place or offer is chosen to make
the observer pass.

The shared playable-route pursuit retains its old Hatch defaults. This Taxi path
uses the actual serialized axles/radius, 6m/s cruise and 2m/s turn targets, with at
most6 real1/60 steps per cruise feedback update. It brakes once within100m and
requires the stopped car to remain inside the unchanged Source110m spawn range.
It caps wall time at120s, completed approach steps at12,000, query attempts at256
and route summaries at256. Every actual query result retains its byte count and
hash; only the first8 <=2MiB routes are also saved as full evidence files. Later
summaries explicitly have `file:null,stored:false`. Navigation revision changes
do not spend an eight-query movement allowance or add an unbounded trace row.
Continuous progress along the real polyline detects a blocked approach.
Traffic, Source timeout and real support holds are retained, not worked around.
This corrects the earlier stationary observer: Source pickup places are120–450m
away, so stationary waiting could not open the110m actor visibility gate.

The bounded next stage waits for a genuine Pickup person after support/appearance
readiness, retaining actual pending/hold diagnostics. It checks the real reserved
run, new full City ID, original Look, Source stand/floor and independent simple
cohort. A normal-overhead image and submitted counters are retained, but do not
prove that a remote waiting actor covers pixels. Pause holds the actual person,
car, clock and source pickup timer. Missing support stays pending and eventually
fails this bounded observer; it never rerolls or teleports to manufacture success.

J warning followed by J gives up using the actual source path. The direct
`passenger.last_release` callback must witness the same person, Flee/time0 and
existence; its reservation is released, but the actor remains in Crowd with the
same lease/Look. Later Rejoin/Walk is valid source progression. Spawned1/retired0,
wallet and done/failed/earned checks refuse a false payment, retirement or failure.
The ordinary E/save/menu/fresh/GPU lifecycle then continues on the same runner.

This checkpoint drives into the real pickup visibility region, then stops short
of boarding. It does not collect cargo, spawn the dropoff actor, pay a fare or
qualify mission completion. Those need the next genuine Physical approach using
the recorded actual stand, with no warp or invented passenger action. After the
approach its pedestrian eye review uses the actual ordinary exit/backoff point;
it avoids the old optional global-south offset, which is not safe on an arbitrary
route. All timed E/cancel/remount, short drive, saves and GPU recovery remain.
The existing receipt keeps
`taxi_mission_qualified:false`, records the narrower checkpoint and hashes its
helper. `--self-test` includes only focused DTO/error/identity/release-witness
observer tests plus the existing actual source constructor/save checks; it does
not execute a game, GPU, build or fabricated native mission. The directions helper
and shared driving-control hashes are also retained. See
[the route seam and bounds](rust-native-mission-directions.md).

## Connected cold job places, 1 December

The native crowd startup now prepares the job catalogue from the actual map's
`lines.json`, preserving `trams.prepare`/`Loop.at`, the Passenger constructor's
stable same-name deduplication within 12 m, then the strict in-map projection of
`taxi.PLACES`. Tram halts keep their original order and are not clipped to the map
or replaced with nearby POIs. This prepares data, without creating tram actors.

Current Újezd inputs yield 465 places. A fresh execution of the unchanged Source
constructors produced the same names, order and positions (1 micrometre tolerance)
for every entry, without consuming RNG. Two focused world checks cover turning
termini, short stop spacing, loop wrapping, deduplication, and invalid path refusal.
Strict world and native all-target Clippy pass. Missing or invalid line data stays
an explicit startup error in the mission-place status and does not become an
empty, ready catalogue. The preparation uses bounded cold IO and is retained
across GPU recovery; live mission acceptance is still closed pending integration.
