# Source wasted and hospital recovery coordinator

`sop-app::recovery` ports the `main.ts` wasted/comeRound lifecycle as an isolated
application coordinator. It depends on shared Health, Clock and geographic
projection, not Game, rendering, native UI or storage. It creates no damage,
ambulance, mission, arrest or transport producer.

## Admission and damage

The caller supplies explicit current `Context` activity and `Capabilities` for
real handlers. Context has no default. An active mission, funicular, ferry, bus,
boat, helicopter, occupied car, inspector, police or arrest requires its qualified
handler before admitted damage can mutate Health or consume random numbers.
Inactive dependencies may be acknowledged only when the host has actually
established their absence. Recording test hooks are not production qualification.

`RecoveryState::hurt` preserves the source unhurt/wasted-time/Health guard. A
nonlethal hit returns Hurt; an ignored hit returns Ignored. A lethal hit mutates
Health first, then emits source effects synchronously in source order:

1. Notify missions, leave each active transport/PID ride, clear the boat; copy an
   active helicopter position/support to the walker, clear the helicopter and
   sync; exit an occupied car through its actual transition owner.
2. Show the walker, consume two injected seeded draws for the knock, and request
   down=99.
3. Reset the inspector/owed amount, forgive police, increment wasted statistics,
   emit killed telemetry, assign frozen=3.2 and wasted-time=3, then show the banner.

`RecoveryEffects` owns both synchronous effects and `random()`. A mission or exit
handler can consume the same stream before knock draws, preserving source global
ordering. No draws are precomputed or moved ahead of those handlers. The host
owns actual actors, transitions, animation, statistics, telemetry and text.

Source callbacks can throw. A synchronous effect error stops at that stage and
does not roll back earlier effects or the lethal Health mutation. Errors after
timer assignment retain those assigned timers. Admission is therefore separate
from callback execution: qualify handlers before beginning the transition.

## Simulation ordering and recovery

For each game simulation step, the host uses this exact order:

1. `before_arrest(&mut Clock, game_dt)` advances Clock, then decrements positive
   frozen time and returns whether the entire current step's controls are frozen.
   Apply source control suppression: move/turn=0, aim=null, run=false, brake=true;
   source does not clear jump here. The timer is not clamped when it crosses zero.
2. Run the actual arrest update in its owner, which may also affect shared freeze
   state. This coordinator supplies no arrest update or cancellation.
3. `after_arrest(&mut Health, &mut Clock, game_dt, position, index, effects)` updates
   Health, decrements a positive wasted timer, and comes round when it crosses
   `<= 0`. Do not separately advance Clock or Health a second time.

Source Wallet/PID UI timers run once per real frame outside simulate, while these
Clock/Health/frozen/wasted timers use scaled/substepped game seconds. Fast-forward
and crash slow motion must retain that distinction in the host.

ComeRound selects a hospital before resetting Health or drawing time. It resets
Health, advances Clock by `(4 + random * 8) * 3600`, sets down=0, plays idle, then
requests a teleport if an eligible hospital exists. No hospital still means
Health/time recovery in place. No fee is charged, and the coordinator receives
no Wallet reference. Wasted/frozen timer overshoot is preserved rather than
clamped; approximately 0.2 seconds of the initial freeze can remain after recovery.

The source assigns the teleport promise without awaiting it. The injected host
returns Pending, Completed or Failed as the explicit outcome. These completion
states do not rewind reset Health or Clock. A synchronous teleport request error
still stops at that point. The host owns actual world loading, relocation, support
and visibility; a request is not proof the player reached the hospital.

## Hospital selection

`select_hospital` is independently callable. It uses the actual eight source
coordinates and Czech names, strict interior comparisons against bbox_wgs84,
the source local CRS without an origin offset, and nearest Euclidean local
distance. Equal distances retain catalogue order; no tolerance is added to the
decision. Coordinates are qualified with the shared projection's reference
tolerance. A point exactly on the map edge is excluded as source does.

## CPU evidence and open integration gates

`node scripts/rust-reference-recovery.mjs` executes actual source wasted,
comeRound, hurt and the first six simulate statements with actual Health/Clock
classes and proj4 hospital expression. Recording actor accessors expose plain
assignments; one marker records source `inHeli = null` after it executes. Source
hashes identify the original logic. These stubs observe effect ordering, not
the full transport, arrest, mission or actor implementations.

Three CPU tests compare 12 lifecycle traces/66 steps and 60 hospital selections,
including source callbacks before/after timer assignment, shared seeded-stream
interleaving, strict edge exclusion, empty maps, freeze overshoot, repeated hurt,
healing, unhurt protection and pending/failed teleport. Every active dependency
is separately tested to reject unsupported admission with unchanged Health,
timers, random stream and effect list.

Per-step timer operations and bounded hospital selection allocate no payloads;
the host effects own their work. No performance gain is claimed. Native on-foot
flight injury/knock and real hospital teleport, all active transport/arrest/mission
handlers, camera/animation/presentation, localized font/banner work and normal
gameplay scenarios remain integration gates. The subsequent
[native on-foot adapter](rust-native-recovery.md) now executes actual landing
injury, freeze/death, streamed hospital placement and settled-save guards.
Active transport/arrest/mission handlers and full recovery acceptance stay open.
