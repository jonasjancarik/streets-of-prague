# Shared source health state

`sop-core::health::Health` ports the actual Health class from `src/guns.ts`.
It owns only the source `value`, `quiet` and `flash` numbers. `new`/`Default`,
`dead`, `hurt`, `update`, `reset` and `resume_value` allocate nothing.

`hurt(points)` ignores a dead player and nonpositive damage. Otherwise it reduces
health with the source lower clamp, resets quiet time and accumulates the capped
flash. It returns true when that blow kills. There are no callbacks: the caller
observes the completed mutation, then dispatches its death flow. Repeated damage
to a dead player returns false without altering state.

`update(dt)` takes game simulation seconds, as `main.ts` passes them, including
accelerated simulation time. Flash decays before the dead-player early return.
For a living player, quiet time advances; healing starts only when it is strictly
greater than seven seconds. The entire crossing frame's `dt` counts toward healing,
at five points per second, with the source upper clamp. No separate heal method,
damage producer or wall-clock timer is introduced.

`resume_value(saved_health)` applies the actual `main.ts` resume clamp to `value`
only. Quiet time and flash remain unchanged. The raw SaveData remains authoritative.
`reset` restores all three source fields. The separate `damage_allowed(unhurt,
wasted_t)` function is the pure source guard from main's damage closure; the root
consumer owns those arguments and must check it before invoking `hurt`.

This component does not implement hospital transport, hospital time jumps, arrest,
ambulance work, invulnerability state, HUD drawing or native recovery. It invents
no fall, collision or injury event. The integration owner connects actual player
outcomes and other producers, controls update order and invokes death exactly when
an admitted `hurt` call returns true.

`node scripts/rust-reference-health.mjs` executes the actual Health class and
constants without importing tracers/three.js, and extracts the actual main damage
guard and resume assignment. Source SHA-256 hashes record provenance. The fixture
has 39 traces with 185 state observations plus 28 guard outcomes. Two CPU tests
compare every numeric observation exactly, preserving signed zero and recording
NaN/infinities with fixture-only tags. These abnormal-number cases document source
component arithmetic; native admission rules and finite save validation remain
separate.

Evidence covers the strict healing threshold, full crossing-frame healing, repeat
damage, fractional injury, one-time lethal returns, flash decay while dead,
reset/resume transient behavior and negative/nonfinite inputs. This is component
evidence, not native gameplay, UI, visual or performance acceptance.
