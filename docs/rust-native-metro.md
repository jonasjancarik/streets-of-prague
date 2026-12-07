# Native paid Metro: arrival foundation

This work is a prerequisite for the paid Metro trip. It does not yet enable rides,
create a virtual train, relocate actors, or claim complete Source transit support.
Physical remains the sole selectable handling mode.

## Real Footfall and people weights

`footfall.ts:38–47` decodes the red channel without colour conversion and stores
`(red/255)^2` in Float32Array. The Core `footfall` module keeps that precision,
source bilinear operation order, midpoint pull `(0.02 + busy)^1.5`, and
`spawn.ts:3–22` ordered cumulative selection. A selection consumes two shared RNG
draws per attempt, up to eight attempts, with no constructor/identity adoption.
The current native profile covers the real raster and Source's clamped edge
samples; the separate countryside `Footfall.beyond` callback is not installed.
Metro arrivals must stay in the actual map coverage.

`native_footfall::Work::reserve(index, graph, epoch)` owns the real MapIndex Arc,
opaque actual WalkGraph owner, and a 32 MiB reservation on the existing shared
GraphBudget before any asset read. `fetch(&Assets)` reads only footfall.json
(64 KiB) and footfall.png (1 MiB) through the existing bounded asset loader.
`run(meta,png)` belongs on a bounded cold worker. `Finished::publish` refuses
cancelled work, stale epochs, or foreign index/graph owners. A failed result keeps
its staging reservation until completion is acknowledged/dropped.

The 32 MiB allowance covers bounded encoded capacities, the PNG decoder's 8 MiB
allocation cap, at most 16 MiB expanded pixels, the bounded 4 MiB index pin, and
job metadata. Real retained float samples and owner/header pins are additionally
reserved before allocation. No graph/global budget is raised. Input dimensions
and centimetre-rounded map box must match the actual MapIndex; equal dimensions,
area strings, or bounding boxes cannot substitute a foreign owner.

`Prepared::sampler(index, &graph, actual_edges)` borrows the actual graph and edge
list while weights can be used, preventing graph mutation from making a sampler
stale. It checks every edge's graph owner and live references. The raster receipt
retains no World/chunk or actor and cannot authorize placement by itself. Arrival
still needs actual NativeKnown collision/Support and kept-person policy.

## Focused CPU check

From the dedicated worktree, using its separate Cargo target:

```powershell
./scripts/rust.ps1 @('test','--locked','--offline','-p','sop-core','--lib','footfall::tests')
./scripts/rust.ps1 @('test','--locked','--offline','-p','sop-native','--test','native_footfall','--','--include-ignored','--skip','assets::tests','--nocapture')
```

The native actual-data check requires the unchanged local public/data/praha_now
index and raster. It checks real decoding, owner/epoch refusal, cancellation,
shared-budget exhaustion and retirement. It is not a GPU/game or transit proof.
The two owned native checks and two Core checks pass. The actual Praha receipt
retains 6,998,301 budget bytes (raster plus map/owner pins), and the unchanged foot
seed samples 0.01422682499456707. The carrier also imports the existing Assets
loopback HTTP test; its socket was refused by the sandbox (10013), so that
unrelated existing test is excluded from this focused command.

## Subsequent paid trip integration

The trip must hold ordinary street simulation while preserving sound context;
advance the real Clock only by the Source trip timeline; retain mission dt,
original Hatch, loose bodies, bags and rental owner; use actual train/tunnel
geometry and Source watch camera; and perform Source kept-actor-aware arrival.
R1 wall-time debt must be discarded during the hold, without begin/finish_fixed.
No-ticket/inspector behavior stays explicitly unavailable in the first paid slice.
Command Travel is not an arrival primitive because it replaces unrelated owners.

## Existing-person arrival seam

`Crowd::relocate_at` performs Source main.ts1006–1007's exact edge/station,
Walk/vx/vy writes, then the existing Crowd.place path (people.ts443–477). It
moves the actual Civilian temporarily out of its vector and restores the same
insertion index even on a fault. It does not construct/copy an actor or lease,
reroll Look, reset animation/injury/jump, or own another movement solver.

`NativeCrowd::preflight_arrival` refuses a retained pending constructor before
RNG. `relocate_for_arrival(&PeopleSampler, &Ground, shared_rng)` runs once after
real local preparation and keeps the actual active mission contact fixed. Its
non-Clone receipt authenticates the same Crowd owner and lists only actual moved
IDs. `arrival_support_ready(&receipt, &Ground)` may retry real support/extraction
without rerunning placement/RNG. A genuine empty sampler leaves people in place;
those unpicked people and distant kept contacts do not deadlock arrival.
Unexpected errors after any draw/mutation latch the actual native Crowd fault.

This relocates the already-admitted native bounded cohort. Source's complete
peopleWanted density and add/trim producer are still missing and are not claimed
by this seam. A logical actor test checks same leases/Look/order, the kept mission
person, genuine empty selection and foreign-receipt refusal; it is not a GPU
appearance-readiness claim.

## Tracked trip and real underground CPU bank

Core metro_trip ports actual underground.ts Track.point extrapolation, Metro.plan
ordered same-line/first-intersection selection, and the tracked Metro.go timeline:
180s/1.6s transfers, random line wait/3s watched wait, 70..140m/s cruise, >=3s hops
and .8s dwell. Wait draws use the separate visual/unseeded host stream, never the
shared city RNG. Network/step/work limits and GraphBudget reservations refuse
before the first wait draw. Tick/skip advance the existing Clock exactly once;
no second simulation clock or passenger/vehicle lease exists here.

native_metro_network::Work reserves bounded parse/owner staging plus the Footfall
job on the SAME 128MiB native GraphBudget. It reads only the real map's metro and
Footfall files, checks the existing entrance catalogue's exact source digest and
canonical station order, and retains all pins through completion. Prepared owns
the actual Network, Footfall and models::metro_ride::PreparedMetroRide. Foreign
catalogue/map/graph, epoch, cancellation and changed-source completions refuse.
No shape/readiness failure becomes an invented empty line or a flat ground.

The CPU bank directly ports underground.ts's actual Track.strip/BoxGeometry
parameters, Source Lambert colours, 72-segment earth disc, two tracks/platforms,
and five 19.3m cars. There is no analytic terrain: geometry is relative to the
actual runtime ground-18 floor. Exact vertex counts reserve output before
allocation (8MiB bank cap), with no growing mesh copies or hidden World pins.
Renderer publication and actual terrain readiness are still required.

Two Core logical checks and two genuine Praha network checks pass. The actual
A9 Malostranská→A8 Staroměstská leg is770.2m/85game seconds/14.802857142857153 watched
seconds with the Source three-second wait presentation. Its one .5 wait draw at
weekday noon gives150game seconds waiting; skip ends at235elapsed game seconds.
The real prepared network/geometry/Footfall receipt reports9,944,152bytes,
with9,944,560bytes on the shared budget. These are CPU data/ownership results,
not World-ready, GPU, ride or arrival qualification.

Source settled() (main.ts1859) does NOT exclude metro.active. Ticket/pick/ride
saves therefore retain actual boarded foot coordinates plus current Wallet,
ticket and Clock, while intentionally not persisting the transient trip. A
successful whole-scene load drops it after commit; a failed candidate retains it.
Source teleportTo(main.ts1691) writes actual walker XY/zero velocity/cleared
position-level before await loadNow, then nearestWalkable(150)+sync, AI release
and same-person scatter. Native must retain genuine packets through that wait.

## Paid native consumer and ordinary controls

`native_metro_trip` now owns the transient Ticket/Pick/Ride/Arriving state, cold
job acknowledgement, cached EN/CZ panel and actual tracked trip. `native_metro_trip_main`
connects it to the existing Clock/Wallet, Source scene, actual marker placements,
shared city RNG only at arrival, and the existing separate visual RNG for wait
draws. No alternate actor, vehicle, movement, boarding or mission clock exists.
The installed renderer's borrowed `Admission` proves the same prepared geometry,
scene and device before entry or trip start. The paid consumer requires streamed
traffic, Crowd and coherent Source atmosphere; there is no new gameplay flag.

Ordinary E within the actual Source strict5m entrance range opens the panel.
W/S or arrows select a ticket/station, A/D changes line, 1..4 buys the genuine
ticket, E/Enter/Space confirms, and Escape returns to the street before a trip.
Non-repeat E/Enter/Space skips an ongoing ride; repeat does not. P reaches the
existing native pause/menu handler in every Metro phase, and F5 reaches the
existing ordinary request_save(None) path (non-repeat presses only, retaining
all menu/restore/save-settled guards). Escape keeps Source Metro Back behavior,
so it does not open the pause menu during Ride. The ordinary
input dispatcher and additive scripted `Metro {key,repeat}` use that same handler.
The unsupported without-ticket inspector route stays closed with a concise
ticket requirement; it does not spend, invent inspection, or throw a fatal app
error. Technical preparation failures stay in status; the panel says loading
the route or preparing arrival.

Ticket/pick/ride hold street physics, Crowd, jobs, bags, life and refill. They
discard R1 wall-time debt and never begin/finish a street physics step. The actual
Clock advances only through Source trip tick/skip; Wallet HUD/weather and the
existing sound context remain outside street simulation (Sound quiet=true).
The Source watch camera is used during a tracked trip independently of Game.view.
It uses real retained terrain, Source height/velocity lead and smoothing, never
zero/outside fallback. Actual camera-eye demand continues through ordinary
Streaming. Source loaded-ahead readiness slows the ride while real tiles arrive.
Settings pause freezes ride/Clock progression, but an already pending asynchronous
arrival preparation may finish at dt0, as Source does.

The renderer retains the real CPU bank and one368B uniform. It draws Source's
earth disc after street actors (depthAlways/fragDepth1), then the clipped actual
line/platform strips and five virtual train cars. It reuses the real coherent
Source NOISE, Lambert lighting and fog; no separate texture, actor ID, per-frame
geometry generation or guessed ground is introduced. Device loss keeps the
logical trip/Wallet/Clock and rebuilds only the authenticated GPU bank.

Arrival first writes the actual first in-map raw entrance to the SAME walker,
clears position-level history/flight/velocity, then waits for genuine destination
support. It uses nearestWalkable150 and fresh destination Navigation.near180
receipts under the SAME graph. Only AI Traffic agents are released. Existing
loose cars, original Hatch, bags, rental book and kept mission contact remain
owned; the existing bounded Crowd relocates once with its same leases and Looks.
The original Hatch's retained transform and actor-local parked support policy
allow walking at the destination without globally holding on its distant tile.
The arrival does not bump scene epoch, stop/reseed jobs or invoke CommandTravel.

Successful whole-scene load drops the old transient Metro owner after candidate
commit; failed loads retain it. F5 uses the existing faithful source capture:
actual foot coordinates, ticket, money and Clock persist, while the trip does not.
Fresh source-foot resume creates its usual fresh original Hatch, rather than
serializing/reviving the previous process's distant body.

`metro.json` is now part of `dataRequired` in the Windows runtime manifest, beside
the actual index/Footfall/lines files. The change only adds that data closure and
reader description; unrelated licence entries are preserved on integration.

## Practical paid-route observer

```powershell
node scripts/rust-metro-trip-smoke.mjs --self-test
node scripts/rust-metro-trip-smoke.mjs --binary=PATH_TO_NATIVE_EXE --near-traffic-cache=PATH_TO_REAL_NEAR_CACHE
```

The old `rust-metro-smoke.mjs` entrance-picture observer remains unchanged.
The new runner defaults to the unchanged genuine Praha foot seed
hand:1796120040582 from rust-map-seed/1796120036036-47364 (SHA256
8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd), local
(-4191.7086831193865,2248.0276864637276). No seed field is patched. It performs
ordinary original-Hatch timed entry, actual native-authorized road legs, timed
exit and a real WalkRoute to the placed Malostranská entrance. The bounded Source
preflight reads36 actual metadata tiles for a2.059km directed approach at heading0;
its real path points are only picked goals≤150m apart. Each driven leg still
requires the live Native DriveWay and each foot connector its actual access proof.
The read-only query acquires no new destination, graph or movement authority.

The journey buys the90minute46Kč ticket, chooses actual A9→A8 Staroměstská, waits
until a real ride/train is visible, captures the Source underground/watch view,
pauses/recreates the GPU without replaying purchase or trip progression, then
uses ordinary non-repeat E to skip and waits for supported same-owner arrival.
It checks retained original Hatch identity/body, unchanged scene epoch, actual
arrival receipt, ticket/money/Clock source saves, menu/fresh resume and two clean
owned processes. It records source/data/binary hashes, exact fixed1/60 stepping,
bounded route replies/control summaries and all failures. Metro host ticks during
the hold are not claimed as physics steps or a frame-rate benchmark. Root owns
the actual game/device run and top/pedestrian-Eye visual review. Its scripted
pause action is software coverage, not physical keyboard/gamepad proof; the
actual F5/P dispatch has also been checked read-only through native_key.

The CPU shader/layout check and strict Native/Render all-target checks pass.
The actual-data observer preflight passes without starting a game/device. Paid
live journey/arrival, audio, off-map destinations, no-ticket inspection, full
Source Crowd density and complete Source world parity remain unqualified until
their corresponding real consumers/device evidence exist.

## First live approach failure and observer repair

Preserved receipt1796166149358-16328 on immutable db312198/sourcea277 stops
before ticket entry. It records8186 fixed steps/136.4333simulation seconds,
83actual contact notifications and zero damage. Ground was ready; the car was
moving0.849m/s when the station-based obstruction guard fired. No Metro ticket,
ride or arrival acceptance is claimed by this failed attempt.

The genuine parked Hatch faces north on the actual one-way southbound Zborovská
record25674673>25674684>0 (Praha52_61, width3.75m). The external driver had backed
along its first two legs. Revision41 then returned a tiny south-facing junction
curve whose first point was9m ahead of the actual reversing car. Resetting to
segment1 and switching direction from that tiny tangent steered away, while the
cursor remained at station0.47. This is observer control/handoff behavior, not
evidence of an unavailable terrain tile or a broken Metro runtime.

The observer now uses the established playable-route low-speed three-point
feedback to align the SAME Hatch with the actual first native route tangent,
then reissues the SAME picked goal with the genuinely changed physical heading.
Only ordinary throttle/steer/brake are sent; every1/60 state is observed and real
support, bounded displacement, heading progress and stopping remain guarded.
The original picked Source road goals are pinned before this manoeuvre.

Every subsequent incoming native Way is anchored to the actual car's closest
local prefix (Source30m start-query window), retaining the existing7m corridor.
Direction comes from its real forward6m polyline lookahead, not an arbitrary
tiny first cusp. A path without that real local corridor now refuses before
steering. The2m real-road-end stop, endpoint gap, query/step bounds and600step
true-stall guard are unchanged. A focused check uses the actual failed short
curve, prefix reacquisition and initial opposite-facing lane. Diagnostics retain
the pinned road goals, actual alignment trajectory and the LAST48 control rows,
so a subsequent failure includes its real handoff instead of only early rows.
Root owns the same-binary rerun; this repair alone is not device qualification.

## Practical continuation, 2 December

On the same frozen `db312198`, `1796166852761-29704` completes all fourteen
ordinary road legs, stops and exits the Hatch. It advances 677.27 simulated
seconds in 213.01 seconds of step commands. The receipt remains **failed**:
the next observer line read `metro.placements` instead of the actual retained
`metro_markers.placements`. No ticket was purchased. The marker was placed and
ready, and the owned process shut down cleanly.

The runner now accepts `--foot-checkpoint=<that receipt directory>` to continue
from its unchanged generated `auto` foot save near the entrance. It verifies
the original failure, fourteen stopped corridor receipts, clean child exit,
actual saved foot geography/Clock/Wallet and unchanged map-input hashes. It
records provenance and explicitly says the original road approach is not
replayed. This is a new logical restored scene and preserves its own current
Hatch during the trip; it does not pretend the previous process/body survived
a save reload. The failed receipt is never promoted or edited.

The first downstream continuation `1796167220973-18140` reaches and captures
the genuine entrance but fails because native ride readiness stays false.
Source preparation and the retained GPU bank are present with no reported
error; an actual admission prerequisite still blocks entry. This runtime issue
must be corrected in the next compatible shared candidate. No paid trip,
arrival, current-scene performance or contact audio is accepted by these runs.
The package fixture also now supplies newly required `metro.json`; both affected
closure/tamper checks pass after preserving their original missing-file failure.

### Admission wait diagnosis

The checkpoint failure `1796167220973-18140` retained an initial traffic batch: seven mounted riders reserved all seven spare ejection slots, so the next genuine Bike remained `BodyNotReady`. Status-only polling advanced no controllers. `metro_trip.readiness` now reports the exact existing entry proof; the observer advances at most 3,600 neutral fixed steps / 60 wall seconds and retains the actual population/Crowd blockers. No admission, density, pending-candidate or ownership rule is relaxed. Failure to clear remains an explicit availability failure, not paid-journey acceptance.

The bounded neutral continuation `1796167844677-33788` also failed after 3,600 genuine steps: the same Bike and seven mounted obligations remained. It is preserved as an availability failure. The supported arrival transition now cancels the exact unadopted native candidate/batch only at the destination-ready Source release loop (`main.ts:1705`). This staging has a graph reference/allocation and consumed selection draws, but no Car, City lease, Look or constructor RNG. Cancellation drops those exact resources without replay, separately records `traffic.state.arrival_population_cancelled` and keeps `initial_complete=false` via `initial_cancelled=true`. All adopted agent identities/event capacity are validated before mutation; only their actual leases are released. Loose/player/rental/mission bodies, allocator, city RNG and population clocks remain owned. An unfinished linear post-contact `pending_population` still refuses entry/release. Paid-trip completion remains unqualified until the next real run.

## Connected paid checkpoint, 2 December

Shared `77ac0e18` (source `256165ab`) passes
`docs/evidence/rust-metro-trip-smoke/1796169214409-30296`. It starts a new logical
scene from the unchanged generated foot checkpoint of the fourteen-leg approach.
That earlier receipt stays failed; this continuation does not replay the road drive.

Ordinary entrance walking, the 46 Kč/90-minute ticket, A9 Malostranská→A8
Staroměstská, five train instances, pause/GPU recreation, repeat-E refusal,
ordinary-E skip and supported arrival pass. Scene epoch and the current original
Hatch body remain intact; the same civilian ID relocates with real support.
Arrival releases 32 AI agents and cancels the exact initial candidate/seven
remaining attempts without claiming natural population completion. Wallet ends
at 9,954 Kč. Source foot save/ticket/Clock, menu and fresh resume pass; both
processes exit zero. Six selected ticket/train/recovered/arrival/fresh views were
reviewed. Coarse surroundings, active-job/rental combinations, hardware input,
no-ticket inspection, wider stations/crowds, audio and performance remain open.
Funicular/ferries and the police/arrest-dependent inspector remain required work.

The affected standing-tree/Satnav/recovery batch repeats this bounded journey
successfully on frozen `e2b66591`/source `070b5c63` at
`docs/evidence/rust-metro-trip-smoke/1796172920406-42176`. It reuses the same
unchanged genuine entrance checkpoint, without promoting or replaying the old
road approach. Actual train, pause/GPU callback, same-owner supported arrival,
46 Kč ticket/Wallet and Source save/menu/fresh behavior pass with two clean
exits. Five selected train/recovered/arrival-Eye/top/fresh images were reviewed;
the actual Metro cut excludes standing trees inside the ride view. Coarse
surroundings and close-wall fresh viewing direction remain appearance limits;
all broader transit/audio/performance gates above remain open.

## Current Wallet fare feedback

Inspector call/debt/payment/arrest rules were already connected through the
existing Police/player owner. Their ordinary escalation device gate remains
separate; this change adds no inspection, crime, arrest or save rule.

The remaining ticket-screen defect was silent refusal: Native displayed every
fare identically and an unaffordable purchase did nothing. Source `metro.ts`
shows `Not enough money ({price})` and disables its unaffordable buttons. The
Native adaptation now borrows the same real Wallet for the four fare labels,
reports affordability in `metro_trip.fares`, and displays the actual attempted
fare's EN/CS failure message. Wallet changes invalidate the existing row cache.
Choosing again, completing a purchase or closing/reopening clears the attempt;
GPU recreation of the same modal retains it. Source prices36/46/140/340 Kč,
default90minutes, number/confirm behavior and atomic `Wallet.buy_ticket` remain
unchanged. Failed purchase changes no money, ticket, capture marker, phase,
selection, clock, terrain query or RNG. Only successful purchase marks the
existing Source ticket capture as Purchased.

The only retained additions are an inline optional four-fare index and the
cache's affordability/index facts. Browser's existing modal quote includes the
actual `size_of::<State>()`; Native retains the same inline owner. The existing
32-row/128-scalar envelope covers the bounded labels and one failure row. No
renderer, GPU bank, actor or global budget grows. Main's two row consumers and
the path-shared browser modal borrow their actual Progress Wallet. Source save
codecs and transient-field omission are unchanged.

The existing observer validates fare facts during the ordinary paid journey.
Its explicit `--fare-funds-only` branch accepts a separately supplied starting
save that differs from the canonical genuine Praha Foot seed ONLY in money:
7 Kč is the existing actual Source Wallet `money=7.9` constructor result. It
does not edit the runtime or input profile. It follows the same real approach,
presses E, refuses all four purchases, captures the actual menu, checks held
clock/body/Wallet, reuses paused GPU recovery, closes normally, then checks
Source F5/menu/fresh reload without a ticket. The result names the deliberate
starting fixture and its canonical/input hashes; it is not earned-money or
historical live evidence. The normal observer still requires its original seed
hash/checkpoint and90-minute purchase.

```powershell
node scripts/rust-metro-trip-smoke.mjs --binary=EXE --near-traffic-cache=BANK --fare-funds-only --seed-profile=EXPLICIT_FIXTURE_PROFILE
```

Focused Native unit filters are
`native_metro_trip::fare_tests::actual_source_wallet_fare_refusal_preserves_money_clock_ticket_and_capture`
and `native_metro_trip::fare_tests::actual_source_fare_prices_thresholds_and_localized_rows_stay_bounded`.
They use the existing Source clock-money fixture; they do not assert scene
readiness. Native/browser production Clippy and the observer's actual-data
self-check gate the source return. Execution of those new Native assertions,
the low-balance device branch and actual menu readability remain explicit
combined-batch/device gates. Existing Inspector, paid journey and save evidence
is retained within its original scope. Mission portraits remain separate
required art/presentation/funding work.
