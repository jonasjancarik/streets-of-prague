# Timed foreground boarding

`boarding::Boarding` ports the actual `src/getin.ts` clock and movement, sharing
the previous `interaction` door/seat/goal geometry. The foreground Physical hatch
now walks to a clear front door, reaches for the latch, ducks into its seat, and
reverses the captured get-in action on exit. This is a bounded Stage 5 slice;
other vehicle classes and real driver/passenger producers remain pending.

`Game::interact` is the source player's timed E action (`enterOrExit(false)`).
When a door is unavailable on entry, source main falls back to immediate seating;
that explicit `Plan::Enter {approach: None}` behavior remains. A second E cancels
only the walk-to-door phase; later phases ignore it. `Game::interact_quick` is an
explicit internal/test setup path. It retains the current safe exit plan rather
than pretending the missing moving bail-out and nearest-walkable fallback work.
Existing geometry/driving tests use that setup path; dedicated boarding tests use
the timed player action. Native keyboard E must keep calling `interact`.

The source host captures `getIn.active` at the start of each simulation step,
zeros input, and advances/cancels boarding **before** vehicle physics. That start
snapshot suppresses the regular walker update for the whole step, including a
step that finishes boarding or cancels after a knock. The Rust host follows that
order, so action animation advances once. Jump input is suppressed during the
transition; entering from an already captured jump zeros z on the next boarding
update, as the source does. Knock cancellation preserves the source's own idle
action reset, then resumes knock recovery on the next regular player step.

The source approach jog is 4.2 m/s and gives up strictly after four seconds. The
car's planar velocity and yaw rate decay by `exp(-5*dt)` before seating. The latch
opens at .15 seconds, its action lasts .36 seconds, and seated movement lasts .5
seconds. An exit opens immediately, changes occupancy at .16 seconds (the source
`left` hook), then rises for .42 seconds. Unconsumed time is not carried into a
new phase, matching the source. During seat/rise the source uniform base scale
moves between 1.35 and 1 with the captured smoothstep equations, independent of
the global street-view figure size. Source clips retain their actual camel-case
names and 24 fps asset durations via `Clip::as_str` and `Clip::duration`.

`Boarding.play` owns serializable phase/time/door/from-heading state; no world or
render references are retained. `Events` records seated, left, and driver-eviction
hook requests. The optional `evict` callback supplies the actual occupied actor's
shared-door answer during update; the live empty foreground hatch passes false
and starts with `driver=false`. Cancellation reports any remaining driver request
to its caller. The source pull/.30-second eviction and passenger/shared-door
branches are fixture tested, but no live traffic, theft or driver is fabricated.
`DriverExit`'s actual pelvis matrix blend still needs its actor/presentation contract.

`Walker.base_scale` defaults to 1.35. Presentation consumes its ratio to 1.35 when
the avatar mesh already carries the source base scale. Source visibility remains
`!Game.driving`: hidden during the initial exit-open wait, visible from `left`,
then hidden again on the seated hook. Animation is the copied walker action
snapshot; it must not be replaced by a generic walk phase while scripted.

`Car.door: Option<[f32;8]>` preserves the source Float32Array layout: current angles
0–3, targets 4–7, indexed by door number minus one. `Boarding.open_doors` records
target commands, applied only when that command changes. Reapplying targets every
step would incorrectly reopen a source door that speed auto-closed. `open_door`
uses 1.1 radians; `swing_doors` eases by at most 5.5 radians/second, auto-closes an
ordinary hatch above 1.5 m/s, counts real shut events and drops all-zero state.
Every write rounds through f32 as source JavaScript writes its Float32Array.

Source hinge easing runs in `CarPool.render`, not physics. The host must call
`Game::advance_presentation(render_dt)` once per rendered refresh, including an
explicit scripted render refresh; `Game::tick` does not ease doors. The method
returns a shut-event count for later audio. Renderer extraction copies current
angles (or four zeros when absent) without an extra sign flip or another easing
clock. The separate presentation slice owns exact asset hinges/pivots.

Native streaming adds one explicit readiness gate: an active transition waits
before its simulation clock/car movement if the car, current walker (entry),
current goal, seat or beside footprint is unavailable. No unavailable sample is
substituted as valid ground. On the `left` hook the walker inherits the car's
selected support, then tracks that support through the rise. A hidden walker's
retired old tile is not required to exit. This differs from the TypeScript helper,
whose host already supplies synchronous grid queries; it preserves the native
collision readiness requirement rather than inventing fall/terrain results.

`scripts/rust-reference-boarding.mjs` executes actual `GetIn.enter/exit/update/cancel`,
actual `Anim`, `Walker.knock/sync`, loaded hatch geometry and `Car.open/swing`.
It records action clocks, position/heading, scale, car damping, hooks, every phase
and f32 current/target angles. Each trace explicitly renders once per source step.
The 25 traces (2,907 steps) cover 30/60/120 Hz, both doors, walk/open/pull/sit/rise cancellation,
driver/shared-door hook timing, timeout, moving poses, speed auto-close and scale.
Fixtures use recorded hook responses without constructing live crowd actors; they
do not establish ownership, live eviction, full rendering or gameplay qualification.

CPU checks cover those source traces plus actual timed Game input/occupancy order,
knock cancellation, pause, streaming wait, deck inheritance, reset and old serde
defaults. The Physical and pure support fixtures remain unchanged. Native visual
checks and device measurements stay serialized under the integration owner.

Remaining gates include native animation/door integration and visual acceptance,
real driver identity and `DriverExit` poses, theft/ownership, traffic and passengers,
moving bail-out/health, burnt/overturned producers, flight/rooftop/water queries and
full player transition/arrest integration. The shared door path should be reused
when those systems are added; they must not invent independent boarding motion.
