# Native on-foot injury and hospital recovery

The native host consumes actual `PlayerOutcomes.hurt_points` after each admitted
movement step. Status, captures and paused steps do not apply damage again. The
shared source recovery coordinator updates Clock, freeze, then Health before
movement. Wallet retains its separate real-frame update; this host currently
admits one unscaled game step per frame or explicit replay step. Later time
scaling must keep those clocks separate.

`Game::step_ready` shares existing pause/boarding readiness admission with the
host, so preparing a tile does not advance progression before a rejected step.
Landing damage resets health quiet/flash after that prefix, preserving source
regeneration order. Death applies the actual knock, down=99, wasted count and
3/3.2-second recovery/freeze timers. Recovery retains the source timer overshoot,
resets Health, plays idle with the source crossfade, and advances Clock by
`(4 + seeded() * 8) * 3600`. It charges no fee.

Native now owns the source session Park–Miller stream, initial seed 11, separately
from asset/wardrobe/audio randomness. The first 1,024 values match the extracted
actual main initializer exactly. Future live city constructors and gameplay
effects must consume this same owner in source order. Current foreground-only
draw counts are not evidence of full populated-city RNG equivalence.

Hospital selection uses the existing strict geographic bbox/nearest projection.
For an available streamed target, the walker is relocated and held while
collision/coarse resources load. A worker runs the existing source-qualified
150-metre nearest-walkable search over owned collision snapshots, then installs
the placement. Clock/Health do not rewind on a failed placement. Unsupported
target coverage is explicit. Stale placement results cannot replace a different
host scene. The unrelated parked car and its audio/save lifetime survive.

The current native host admits no active missions, arrests, transport or city
responders. The on-foot adapter acknowledges their known absence; it does not
provide active handler stubs. Occupied-car injury/exit, rider throw-off, active
transport/mission/arrest handlers and full source teleport population resets
remain gates. Killed telemetry is a local owned outcome count, not an external
analytics integration. Source splash feedback/audio, red hurt overlay, complete
localized banners, down-state camera behavior and detailed avatars remain open.

Manual/automatic saves respect the source settled guard during death. A dead
exit preserves the last settled slot instead of writing an invalid position or
preventing closing. Any valid snapshot already owned by the worker finishes
first; ordinary failed-final-write protection remains in effect.

## Executed evidence

`scripts/rust-reference-recovery.mjs` now records 15 actual-source lifecycle
traces/312 steps and 60 hospital selections. The new native adapter test checks
its real Health, Clock, freeze, knock/animation, counters, hospital target and
session stream against those traces. Shared recovery, boarding, flight and
control tests, strict native Clippy and shared app/render Wasm checks pass.

`node scripts/rust-recovery-smoke.mjs` runs actual native Centrum geometry. A
source-format save supplies low health; ordinary walking/jump controls leave an
actual survey rooftop at approximately (94.23,-373.42), producing a real 100-point
dry landing. The scene passes once-only death, paused holds, frozen interaction,
settled-save rejection, exact source clock advance, no fee, actual streamed
placement at Všeobecná fakultní nemocnice, retained parked-car identity and a
second dead exit with the last good automatic save byte-identical.

TPV/normal overhead/eye captures are inspected under ignored
`docs/evidence/rust-stage5/recovery-smoke/`. HUD state is readable; source fall
and idle crossfade run. The current TPV camera crops part of a fallen body, and
the source hospital coordinate places the player in a courtyard near walls.
These views do not qualify complete camera, urban-detail or avatar presentation.
The muted scene is correctness evidence, not audio or performance acceptance.
