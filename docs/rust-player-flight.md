# Source player ledge and flight slice

`Walker::update_world` adds the source `people.ts` ledge/flight path to grounded
motion. `MotionOptions` supplies figure size and an explicit deployment capability;
the default `Game::tick` keeps deployment unavailable. Native now calls
`tick_with_options` with canopy readiness only after retained rendering resources
are prepared; [integration evidence](rust-port-status.md) records live checks.
Source wing equations and pose snapshots are fixture checked with
deployment enabled. The grounded-only `Walker::update` API remains available to
old pure motion callers; it cannot advance a flight without world queries.

Source ledge takeoff is deliberately narrow: a captured jump, previous z greater
than .45, nonnegative support level and at least 1 m/s planar speed. It probes
forward by `dt + distance/speed` for distances .38, .85, 1.45 and 2.2 m. Source
level height, landing surface, water-side terrain, rooftop clearance and landing
cell rules decide whether the drop exceeds 1.5 m. Ordinary walking does not
manufacture a ballistic fall. Parapet/fence, tree-trunk and rim producers are not
invented by this port.

`Flight` owns absolute height, peak, vertical speed, inflation/open state and the
launch position/deck. The source world `levelAt` contract is `Ground::level_height`,
including its absent-level NaN and present-invalid-sample terrain fallback; it is
not `support::surface`'s unconditional fallback. Rooftop level 10000 dispatches to
the shared rooftop query. Water uses its explicit side height, preserving quay
and water separation. `support::landing` chooses positive decks and eligible roofs.

Closed flight steers/tracks and accelerates vertically using the actual source
equations, including its terminal speed. Deployed flight preserves source dive,
flare, turn, inflation and sink equations; `FlightPose` retains source body Euler
XYZ, harness-relative translation, canopy scale and visibility. Flight does not
advance the skeleton action clock. End/knock reset body transform and hide the
canopy while preserving its hidden scale, exactly as the source object does.

Landing on water restores the exact launch point and deck and emits a splash;
normal ledge splash does not search for a bank. Dry landing keeps the selected
surface and emits the source energy/drop-capped hurt points (100 at a drop of
25 m or more). `Support::place` mirrors source writes to level/gz/_tx/_ty before
sync, so the landing surface is not selected again in the same update. Other
support metadata remains untouched. Sync still tracks support beneath an active
flight; `Flight.deck`, rather than current support, records its splash return.

`PlayerOutcomes {landed,splash,hurt_points}` is an owned Copy result, stored as
`Game.player_outcomes` and cleared at each tick entry. It is skipped by save serde.
It reports actual transition results without inventing a health system or async
event bus; native consumers must copy/consume it when adding health/splash UI and
sound. The subsequent [native recovery adapter](rust-native-recovery.md) now
consumes actual dry-landing injury once and implements on-foot wasted/recovery.

The source host preserves raw aim during flight; street aim conversion applies
only while grounded. Looking can still turn the body before flight steering.
Interaction is blocked in flight, including the explicit quick path. TPV follows
the full airborne height and ignores ground-level walls under an airborne/roof
camera; eye view follows the full height and overhead follows airborne altitude.
The broader camera port and rooftop visual acceptance remain separate gates.

Native readiness adds an explicit transactional gate. Before actually used
queries, the world-aware update checks `Ground::ready`, including the grounded
body stencil; an unavailable current,
predicted next, ledge probe, blocked-move fallback, splash return or final sync
point restores the small owned Walker/Support snapshot for that step. An absent
water-side height (NaN) also defers. No zero height is substituted as a landing.
These checks are bounded and allocate no per-step collections. The host should
keep the 2.2 m ledge reach and the next motion point available through its existing
predictive loading policy. Ground.ready remains authoritative for absent tiles;
generic loaded flat test worlds may leave water_at=None (source-falsy).

`scripts/rust-reference-flight.mjs` runs actual `Walker.update/leaveLedge/fly/sync`,
`knock/endFlight`, `Anim` and procedural `parachute`, with AST-extracted actual
TileWorld level/landing/track/view helpers. Its worlds supply explicit geometric
inputs; no algorithm mirror generates expected movement. Twenty-six traces cover
3,900 steps: 30/60/120 Hz, ground/deck/roof takeoff, a complete captured jump into
flight, source held-jump deployment, blocked/too-high roofs, low/slow/negative
deck gates, splash return, water versus quay height, intermediate/fatal damage,
bridge/roof landings, aim, canopy inflation/pose and knock cancellation. Coordinates,
clocks, action states, support/height, body/canopy transforms and outcomes are
compared at 1e-9, with exact branch decisions. The host composition fixture now
has 216 actual-source ground/flight cases.

Additional CPU tests cover no invisible live deployment, clearing outcomes,
reset, rollback on missing tile/water height and airborne camera lift/collision.
Physical and pure support fixtures remain unchanged apart from the integration
owner's prerequisite landing-query extension. Native/GPU checks and measurements
stay with the integration owner and remain serialized per device.

Pending beyond the integrated native bridge route: wider flight acceptance,
health/recovery and splash feedback, helicopter ejection/nearest-bank producer,
full terrain/fence/trunk/rim semantics, all roof geometry sources (generated
facades/details/landmarks are not supplied by the current survey roof query), and
complete cameras/player transition integration. This slice does not complete
Stage 5 or qualify parachuting as a usable native transport feature.
