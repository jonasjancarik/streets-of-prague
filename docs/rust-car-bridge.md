# Copied source Car.overSide state

The standalone ordinary four-wheel helper ports actual Car.overSide. It follows
the same Car/Physical owner and does not provide an alternate controller, new
handling mode, bridge world, traffic actor or native admission.

`driving::bridge::State` retains source overboard, fall_peak, last_deck, ashore,
splashed and numeric dropped (source reset value 0). `Car::bridge()` exposes a
read-only snapshot. Four-wheel snapshots carry a serde-default bridge field;
legacy undisturbed snapshots remain unchanged. Restore validates finite stored
positions/heights, positive remembered deck levels and nonnegative dropped.
Two-wheel snapshots cannot acquire ordinary bridge state.

`Car::over_side(&mut impl bridge::World, touch_driving)` reads origin height,
planted, wheel contact flags and speed only from actual owned Physics. It must run
after the same source Car.move. The returned `Step { impact, shore }` preserves
the source -1 splash sentinel: the outer update returns its existing movement
impact for a splash, otherwise takes max with the true returned fall speed.
This slice does not wire that outer update yet.

World preparation is required. Every callback receives the current Car, including
the source overboard/down mutations that precede water queries. Actor surface is
current level/gz; height, rim and water return `Result<Option<_>, Error>`.
None means a known absent optional source callback, with its actual source
fallback (ground 0, no rim, water NaN). Missing data is Err(Unready), never None.
Known clear rim remains Some(Clear), dry water Some(NaN). Query and mutation order
is source height then rim, or source height then overboard/down/peak then water.
No per-step heap storage, world scan or asynchronous event bus is introduced.

The first positive-level edge after remembering that same deck copies its level
and exact gz, then starts the fall peak. Level changes cannot reuse another
deck's memory. Down uses the strict z < deck_z - 1.2 test. Water uses strict
z < water + .3. A splash clears overboard/last_deck/Physics and plan velocities,
and restores the exact historical shore pose if it exists. Without a remembered
shore, the source body stays at its current plan position; no nearest bank is
invented. Dry landing requires the source height/contact/speed tests and computes
sqrt(2 * 9.81 * actual_peak_minus_z), with actual source damage above speed 5 and
the .7 touch/.85 ordinary damage scale. There is no surrogate impact estimate.

`Step.shore` carries historical x/y/h/level/gz. `Shore::previous_xy()` gives the
source _tx/_ty. The host must apply all of them to external Support without
resampling gz; current Support::place performs a query and is unsuitable for this
historical restore. The returned surface is not written into a second hidden
Car support owner. `take_bridge_outcomes()` returns and clears source splashed
and dropped together, corresponding to the main loop's one-shot consumption.

Preparation errors leave the owner unchanged. After preparation, unexpected
Unready/Invalid/Limit callback failure poisons the Car's owned bridge state with
a read-only fatal cause. That gate survives Physics clearing/recreation and Car
serde restore, and refuses further callbacks or movement. Only explicit owner
replacement or chassis admission/reset clears it. Finite overflow is invalid,
never a resumable partial frame. Current velocity/update_player/move_body APIs
also refuse an active overboard state with Unready: their old no-rim movement
cannot advance a falling body without the required shared providers.

## Evidence and remaining wiring

`node scripts/rust-reference-car-bridge.mjs` calls actual transpiled Car.overSide
with explicit Physical getter snapshots. This qualifies the helper's branch,
query, mutation, damage and restore semantics, not Physical trajectories or a
native bridge provider. The complete bounded fixture contains 162 traces / 630
steps / 1,080 ordered height/rim/water callbacks across nine ordinary classes and
both source damage scales, 36 splashes and 90 dry-landing returns. Each callback
checks current source state, and every step checks body/damage, phase, surface,
historical shore support and one-shot outcomes. It covers adjacent-double down,
water, contact speed and damage thresholds, multiple levels, absent callbacks,
air versus wall edges, missing shore and serde continuation. Inflation is capped
at 2 MiB. A public-API test uses actual owned Physics getters; separate failure
tests prove clean preparation, fatal persistence, invalid restore rejection and
active-state movement refusal. The dry Hatch golden is unchanged.

Shared MotionWorld still needs current actor level/gz/overboard-aware ground,
prepared Physical rim callbacks, source collideGrid open exemptions, source
overboard bypass of furniture/glass/posts/fences, and exact Support synchronization.
Source rollover handoff must clear overboard before move. Actual streamed rimAt,
water and full potential probe/movement footprint residency belong to the world
owner. Existing 8 m actor readiness is insufficient. Native shore application,
splash/health handling, saved source adapters and rendering remain independent
gates. No nearest-bank, roof, water or empty-producer fallback closes them. This
does not complete Stage 5 or qualify native performance.
