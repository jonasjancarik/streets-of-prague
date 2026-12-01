# Native shared-bike rentals

Source authority is `src/bikeshare.ts`, `src/pricing.ts` and the three genuine
`src/main.ts` billing sites: ordinary E rent (1549–1554), ordinary leave
(1347–1349), and the half-second life branch (3047–3094). The life branch charges,
stocks and checks abandonment, in that order, after body contacts and before
traffic refill. There is no independent per-frame billing timer.

This feature reuses actual bike dynamics, Source SELF/Look/cranks, ordinary E,
CityVehicle leases, loose ownership and operator tints. Physical remains the only
handling selection. No new movement/contact solver or police dependency exists;
the existing driving solver remains interim under required Rapier R1/R2.

## Logical prerequisite

Core `pricing::rental_cost` uses actual begun-interval GBFS rules, strict later
segment boundaries, cap segments and JavaScript rounding. An absent plan costs
zero exactly as Source; malformed plans are unavailable, never repaired.
`bike_share::Rentals` retains actual key/generation and Source Map insertion order,
weekly elapsed time, partially paid amounts, station return and genuine
abandonment receipts. The sealed, non-Clone rent preflight binds book identity,
version, key, share fields and actual clock. It preallocates both future return
strings and completion capacity before any spend. Refused/stale/foreign
preflights do not spend. The book creates no actor or movement and does not by
itself enable native stocking or rentals.

Logical records are bounded at1024, with station IDs at256 UTF-8 bytes. Native
catalogue and retained book storage must be charged to the existing shared graph
budget; these caps do not increase that budget. Per-life billing borrows tariff
data and performs no plan clones or allocations. Actual successful returns move
their reserved strings/record slots without allocating.

## Deferred city phase

`native_shared_bikes_data::Catalogue::prepare` reads the whole ordered actual
`bikes.json`, with streaming serde row/text/segment caps before vector growth.
It reserves16MiB cold staging on the existing128MiB GraphBudget, then charges
actual retained capacities (at most8MiB) before releasing staging. It binds a
weak identity to the genuine MapIndex, plus the complete input SHA; it does not
pin retired tile Worlds. Queries use the Source200m i-major/j-minor grid,
original row order within each cell, strict radius, and reference-distinct
duplicate rows. Station stock hash uses JavaScript UTF16 code units.
Unsupported input/resource refusal/cancellation cannot publish a partial or
truncated catalogue. Actual Praha parsing proves3191 retained rows, the real1/39Kč
first tariffs and28/78 source initial rows/attempts; budget and cancellation
checks prove retirement/rollback. This remains cold input, not ready bike actors.

`NativeMotionBridge::step_traffic_owned_deferred` executes the same owned frozen
snapshot/controller and returns a `DeferredStep`. Its normal receipt still owns
the matching contact phase. The caller takes the opaque non-Clone `Population`
token and keeps it through Crowd/missions/body contacts and the optional R1
prop/contact publication. Then `bridge.finish_population` validates that actual
body phases have closed and runs the existing population tail. It lends the real
`&mut NativeMotion` and shared RNG to `on_city_life(&CityLife, rng, motion)` only
when the existing half-second life trigger fires, before traffic refill.

The token authenticates its actual Traffic owner, controller sequence, unchanged
clock/dt/density and synchronous graph input. A foreign token has no effect; an
unfinished/dropped token prevents a second controller/population execution.
Callback errors retain actual partial owners and latch, rather than retrying
spends/constructors. Initialization/held frames mint no token. No-op deferred
execution has the same source life rounds, RNG count, actors and status as the
legacy inline wrappers, which retain their existing behavior. This is a CPU
phase prerequisite, not rental admission by itself.

## Scene and save rules

Source `SaveData` captures car type/paint/damage and ordinary game progress, but
not `share`, current rentals, station stock or the completed-rental list.
`saves.load` writes the exact selected auto and reloads the page; `restart` disables
the outgoing autosave. Thus native successful whole-scene replacement discards
the old transient book/stock after the candidate commits, without an invented
final charge/fee, then uses the imported actual Wallet and a fresh book. Failed
candidates preserve the old book, body and Wallet unchanged. Fresh source restore
of a saved bike is an ordinary unshared bike, not a fabricated rental.

In-place Source `teleportTo` does not clear BikeShare. A presentation-only epoch
or GPU transition must retain/rebind the same logical book; genuine later body
removal, burn or more-than300m parked abandonment still requires an authenticated
actual-body witness. A missing lookup alone is not proof of abandonment.
Existing native cycle saves already admit valid operator `#RRGGBB` paints; no
colour-policy expansion is required.

## Actual input and ordinary demo

The unchanged genuine Praha foot seed is
`docs/evidence/rust-map-seed/1796120036036-47364/profile`,
`hand:1796120040582`, SHA256
`8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd`.
It projects to `[-4191.7086831194,2248.0276864637]`, clock126837, money10000.
The actual `public/data/praha_now/bikes.json` is194,401 bytes, SHA256
`7928ac638862cda7ed06bda4405ac643141c7c340f02add5f3ac5d96a6ea3c6a`.
It has2 systems/3191 stations. Source's300m initial scope contains28 rows and78
stock attempts before actual clearance, not a one-bike test population.

Nearest: Šlapeto `rekola1368`, Petřínská x Zborovská, `[-4188,2218.9]`,
29.36m from the seed. Same-system `rekola6013`, Zborovská x Vítězná I,
`[-4193.6,2376.4]`, is about158m farther north. These are source catalogue anchors,
not invented final bike positions; actual stock placement still needs real
walk-near/free/road/footprint inputs.

Proposed practical flow: ordinary WalkRoute to the actual stocked bike, E rental
and real first interval, short normal ride, E off-station with the rental retained,
same-ID remount, then ordinary return within strict25m of the same system and
exact Wallet/banner receipt. Complete the rental before the F5/menu/fresh/GPU
lifecycle check. Never inject an actor, alter coordinates/clock, reroll stock or
replace a refused target. Device and performance qualification remain separate.

## Stocking constructor and linear admission

`bike_share::Stocking` ports `src/bikeshare.ts`'s side-clearance, loose overlap,
heading/paint draw order and twelve actual outline probes. Its real-world
callbacks distinguish unavailable support from known blocked/road cells. An
unavailable footprint retains the same constructed pending bike; it never draws
another heading or paint on retry. Only a completed attempt yields the private
`StockedBike` proof. No actor, movement, or native readiness is created here.

`CityVehicle::from_stocked_bike` consumes that proof and actual finite support,
then reserves the existing body budget and one city lease. A resource refusal
returns the exact proof/body/support intact. The genuine transient `Car.share`
association and private SourceSharedBike provenance follow parts/join through
mount and leave. Source SaveData still deliberately omits share/rentals; this
runtime field is not a persisted rental. No restored-player vacancy is invented.

Focused CPU checks include unchanged TypeScript factory execution (real shipped
figures kit, no renderer) for constructor draw/sample order, interrupted footprint
continuation, resource refusal and exact lease retirement. Native station
stocking, rent/leave, application admission and the ordinary observer remain the
next required integration slices; this checkpoint alone admits no live bikes.

## Native stock, bill and ownership boundary

The optional catalogue and mutable `NativeSharedBikes` owner share the actual
Navigation budget. The owner reserves4MiB there for all station state, source
reference groups, complete bounded rental history, pending constructor and fixed
scratch/event capacities; body leases retain their separate existing charges.
Only the existing sealed `CityLife` trigger can run its maintenance. Duplicate
life receipts refuse before mutation. New stock checks actual frame/crank/SELF
resources and protected rider-ejection IDs; missing resources hold the exact
pending constructor/body without a second clock or reroll.

The actual native Ground/cells/carriageway and same Navigation walk receipts feed
the unchanged source station-placement rules. A real complete initial-scope CPU
check loads12 prepared World receipts under the existing768MiB cache bound. Its
28 station rows yield30 accepted bikes,146 heading/paint draws and96,656 actual
query/path-sample operations with explicitly fixed `.5` CPU draws. This is a
placement diagnostic, not native admission or a prediction of the live game RNG.
Nearest `rekola1368` yields zero there; nearby other real racks have stock. The
ordinary observer must discover and pin an actually stocked body in the game.

Ordinary E uses `try_interact_loose_with_rental` and the same selector, bag priority,
return-slot reservation and source seat. A sealed book quote precedes real handoff;
rent/charge then operate on the exact share/body before `takeSeat`. Legacy entry
refuses share-bearing bikes without this hook. Actual leave publishes that same
loose body, then `leave(key,car,clock,wallet)` charges and resolves Source's first
same-system strict25m station, before subsequent hurt/banner processing. Off-station
leave retains the rental; remount keeps its elapsed time and paid amount.

Life maintenance removes genuinely far shared loose bodies, charges active
rentals, filters actual station references, stocks Source-ordered nearby rows,
then resolves actual removed/burnt/parked-far abandonment in rental insertion
order. Unknown lookup is an identity error, never a fake abandonment witness.
CPU ownership checks exercise actual NativePlayer E/exit/remount with one city
lease, private stock provenance, unaffordable/foreign refusal, missing-picture
hold/no RNG, and Source partial-fund/return accounting. Rendering/Main/ordinary
observer installation remains required before live rental admission.
## Native host installation and observer boundary

The host loads optional `bikes.json` only for `--cycles`, using the actual bounded
1MiB reader and an overlapping4MiB GraphBudget IO lease. The complete ordered
catalogue and mutable book bind to the same map and graph-budget identity. A
missing feed remains absent; malformed input is diagnostic, never an empty stock
substitute. New bikes require installed actual frame/crank/SELF resources.

The application defers the existing population tail when this book or R1 is
active. The inherited R1 `finish_owned` remains before the one source-life
callback, which bills/stocks/abandons before refill. All three genuine controlled
exit paths charge after same-body loose publication and before hurt. Ordinary E
uses the same selector and sealed rental preflight; operator bikes never receive
an NPC rider seed. Notices and rental hints use actual records, actual Wallet
receipts and existing Game.elapsed expiry; no billing clock is added.

Successful scene candidates reserve a fresh book before auto-write/publication.
The outgoing book is dropped only on successful commit, without a final fee.
Failed preparation retains the old owner. GPU recovery and presentation reset
retain it. Status `shared_bikes.runtime` exposes bounded actual bikes, active and
completed rentals, current ordered events, and nearby source rows. Diagnostic row
truncation is explicit and never truncates the producer.

This host checkpoint still requires Root's ordinary-control live qualification;
CPU protocol fixtures and the fixed-.5 placement diagnostic do not certify live
stock, rentals, visibility, performance or device recovery.
## Ordinary live observer

Run after rebuilding the checked host (Root owns the exclusive GPU):

```powershell
node scripts/rust-shared-bike-smoke.mjs --binary=rust/target/release/sop-native.exe --near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin
```

Use the actual existing cache path when it differs. The observer passes real
`--cycles --crowd --traffic --source-atmosphere`, fixed1/60 fast-muted preview5Hz,
uses the shared game lock, an isolated copy of the exact genuine foot seed, frozen
binary/source/data hashes, bounded logs and owned-PID cleanup. `--self-test`
launches nothing and checks only selection/identity/source-pricing/control DTOs.

It discovers and pins one actually available stock lease within the complete
initial scope, recording all nearby diagnostic rows (including empty nearest
racks). Missing/held/retired stock refuses without retargeting. The actual
WalkRoute/access proof takes the player to that bike for ordinary E. An actual
DriveWay toward a real same-system rack supplies a short road prefix with a point
outside every25m return radius. Ordinary low-speed Bike throttle/steering follows
those source points; the observer changes no body, road, direction or runtime
route. If that path/access cannot be qualified, the failed receipt is retained.

Off-station E must keep the same rental; ordinary remount must preserve its City
lease, since/seconds/paid and original Hatch. Active pause and genuine device
recreation must preserve book/body/Wallet without replay. The actual traversed
road is then ridden back under ordinary controls, and E must produce the exact
source tariff/Wallet/return receipt. TPV, overhead and real pedestrian Eye captures
require human visual review. Source F5, same-process menu load and fresh process
resume must preserve money/geography while starting a fresh non-persisted book.
No live result, clean-driving, audio-output or performance qualification is implied
by the CPU self-test or checked harness alone.
### First live observer refusal and bounded correction

Receipt `1796150879967-33004` (frozen binary `a5a20c71`) genuinely rented the
pinned Šlapeto Bike51:1 from `rekola6029`, with its real1Kč first charge and
mounted captures. The observer then refused before any riding because it tested
only route vertices. The actual110.03m DriveWay has four vertices, at measured
stations0/23.96/94.94/110.03m. Its long second edge contains a valid off-station
interval even though both endpoints lie in station zones.

The corrected observer samples measured stations40..108m every2m (at most35
samples), on that same source polyline. It retains all traversed vertices and
cuts the final edge by interpolation, recording segment/t/station/point and the
nearest genuine same-system rack. On this actual route station40m is40.20m from
the nearest such rack. The runtime's strict25m return predicate and the
observer's30m stopping margin remain unchanged. No seed, stock, actor, route query,
goal, deadline, movement or rental rule is modified. Focused checks cover this
actual long edge, a wholly station-covered route, and refusing to extrapolate
past a short route. The failed live receipt remains preserved; this CPU correction
requires an ordinary repeat on the same frozen binary.
### Second live observer refusal and ordinary braking correction

Receipt `1796151323009-38584` reached the genuine off-station road stop with the
same51:1 lease, zero collisions and zero damage. It then failed the unchanged
speed threshold while moving backward at about.293m/s. The observer had kept a
nonzero opposite throttle together with the rear brake. Source `twoWheel.ts`
96–106 intentionally lets low-speed negative input walk the bike backward and
applies slope gravity whenever throttle is nonzero. Neutral input lets the rider
put a foot down below.5m/s. The existing qualified cycle-mount observer already
uses the rear brake with neutral throttle to stop.

The shared-bike observer now uses that same ordinary neutral/rear-brake control,
retaining the360-step bound and <.1m/s stop threshold. A single focused CPU check
executes the actual Source TwoWheel and default tuning on a2% slope: the old
feedback remains near.292m/s through360 steps; neutral control reaches <.08m/s in
217 steps. This is a control-rule check, not a certificate of that live terrain's
exact slope. No native movement, pose, surface, clock, rental rule or threshold
changes. Both failed device receipts remain preserved for the same-binary repeat.
### Return-ride rollback and retained control evidence

Receipt `1796151598891-45740` completed the real outbound ride, off-station E,
same51:1 remount, and paused GPU reconstruction with its book/body/Wallet intact.
Return controls then stalled while the Bike rolled backward near.29m/s, with
zero collisions/damage. Remount had retained a real small backward velocity
(~.0014m/s), but the desired return direction was forward. Source's low-speed
rollback branch ignores pedalling drive while velocity is still negative, while
nonzero throttle keeps slope gravity active.

Ordinary driver feedback now applies neutral rear braking whenever real
longitudinal velocity opposes its requested travel direction; pedalling resumes
only after the source controller genuinely stops that rollback. This changes
external input only. A focused check executes the actual Source controller from
the small backward-remount case and verifies neutral control followed by genuine
forward motion. Every ride now retains bounded initial/periodic control samples
and a final source-polyline/cursor/input/velocity summary even when it fails,
without weakening the600-step true-stall guard. No new runtime or movement owner,
retarget, pose/speed mutation, deadline extension or rental predicate is added.

## Connected native qualification, 1 December

Immutable `a5a20c71` (source `fec4db82`) first completes the real rental at
`rust-shared-bike-smoke/1796151845219-25456`: actual51:1, off-station leave,
same-lease remount, pause/GPU retention, genuine return, exact2Kč and9998 saved
wallet, menu/fresh reload, zero collisions and two clean exits. Its two close
Eye pictures aim above the bicycle: the observer mixed absolute body height
with relative eye height. This passing gameplay receipt does not qualify those
close views. The three earlier failed observer receipts remain unchanged.

The observer now settles the actual pedestrian camera, derives aim from world
body/camera positions, backs away through ordinary walking controls to frame the
whole bicycle and checks target projection against the actual FOV. It retraces
the walked line into ordinary E reach before remount; no pose, lens height or
runtime camera policy changes. Fresh logical-save views remain separate from
transient rental identity.

The same binary and unchanged genuine seed pass the corrected repeat
`rust-shared-bike-smoke/1796152261369-47052`. The actual Šlapeto51:1 rents at
rekola6029, follows the real road to an off-station point, keeps its original
lease across leave/remount and GPU recreation, then returns to the real rack.
Source begun-interval billing charges2Kč for107.05s, leaving9998, with no damage
or collision. The compatible foot save has `car:null` and no invented rental/
share/done fields; menu and fresh-process reload retain money and reconstruct
the actual Source scene. Both owned processes exit0.

Eight selected TPV/Eye/normal-overhead/lifecycle views were reviewed; the mounted
overhead image is byte-identical to the already reviewed first passing receipt.
Both corrected close views now show the complete genuine operator-coloured bike.
Generic rider stance, coarse facades, shadows and wider bike presentation remain
limits; this does not close all transport or a stage. The silent correctness
check advances128.95 simulated seconds in36.453 command seconds, about3.5×,
with1/60s physics. Audio, hardware and performance/release qualification stay
separate.
### Correct gameplay receipt and pedestrian Eye framing

Receipt `1796151845219-25456` on the same frozen `a5a20c71` binary passed the
ordinary rental/return, active pause/GPU, Source F5/menu/fresh lifecycle with
2Kč paid,9998Kč retained and zero collisions. Root's mounted TPV/top review showed
the actual bikes. This preserves a gameplay correctness result, not a passed
close-Eye visual result: off-station/return Eye had aimed above the Bike because
the observer subtracted relative controller eye height from absolute world Y.

The corrected close-review helper switches to pedestrian Eye and settles it
before reading the actual camera. Target Y uses the same retained loose-body
base (`height`)+.7m; pitch subtracts actual world `camera.eye[1]` and accounts for
its genuine ahead offset. It faces the actual bike, uses ordinary backward
walking to approximately3m for side-view framing, captures, then retraces that
walked line into actual E reach when remount is required. No game/avatar/camera
height or model is changed. The capture must contain the Bike target center
inside its actual FOV at real pedestrian support height. The fresh Eye remains
the existing narrow Source-foot/save view, without another stock target.

Focused checks bind the actual12.1204m body/13.8645m Eye example to a downward
pitch, verify invariance under a common100m world-height translation, reject an
up-looking camera that misses the target, and refuse a non-Eye lens. Preserve the
passing correctness receipt separately; the corrected close framing requires
Root's same-binary full repeat and image review.
