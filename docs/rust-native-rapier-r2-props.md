# R2 mapped-bin contact notifications

This adds genuine solved-contact gameplay/audio notifications to the existing
Original Hatch and mapped-bin Scene. It adds no solver, movement owner, clock,
RNG, spawn, collider or logical save field. Existing rider/trunk/other-actor
restrictions remain. The default legacy mover and dry observer stay available.

Actual `src/looseFurniture.ts` defines bin mass25kg, toughness2.5m/s and fixing
give0.05. Accepted detachment applies numeric car damage
`closing * .05 * .5 * .85`, calls existing `Car::knock_dent` with force
`closing * .05`, and attempts Bin sound with heard speed`closing * .3`.
The existing dent threshold is3; `impacts.ts` delivers sound only at heard>=1.2.
Thus the old3.673m/s accepted knock should have neither an audible Bin event nor
a visible/new dent. Neither threshold is widened to manufacture a demonstration.
Source furniture returns collision scalar0; it does not become an intrinsic
wall collision merely because the accepted prop hit is audible.

The pre-overlap game rule remains. The one Rapier step then supplies actual
`solver_manifolds`, deduplicated contact IDs and positive accumulated normal
impulses for at most32 admitted props. Receipts copy the actual row, Home,
source digest, point/normal, impulse to the prop and presolve point-relative
closing speed. Pending fixing intent is confirmed only by a real solved pair.
If the first solved pair was still fixed, a genuine presolve closing>2.5 accepts
detachment immediately after that sole solve. The existing first fixed reaction
is retained; it is not rolled back or integrated again. That initial physical
reaction differs deliberately from Source's padded overlap/momentum shortcut.

For already detached pairs, the unified Rapier-body consumer uses Source
`against` notifications once per pair/step: dent force above relative3m/s is
`relative * sqrt(25/150)`; sound requires relative>1.5, the actual per-prop
0.25s cooldown and the global heard>=1.2 threshold. Scalar damage stays0.
It does not also perform Source's earlier `shove` pass or apply another impulse.
Even a quiet attempted Source sound updates the actual cooldown. Its clock is
the same advancing Scene step count times1/60; pause/GPU waits do not advance it.
Below-toughness still-fixed contacts join the existing wall maximum instead.
Spill/landing/debris sounds and other mapped furniture families are not added.

A private non-Clone32-slot batch drains exactly once after the existing Core
callback, before ownership transitions. Occupied Original audio order is
landing, props, wall. If a genuine City body is Game.car, its intrinsic batch
stays first and the prop notices still name the separately hosted Original.
Accepted fixing notices use Original as emitter; incoming-body notices use the
stable mapped row key and Original as the other body. Mapped row keys reserve
low bit31, with checked row<2^18 and actual epoch<=u32::MAX. This is disjoint
from Original slot2 and actual CityIds' <=2^20 slots. No current-City emitter
substitution occurs. The existing Sound.crash Bin recipe receives real input;
mute/no-device/voice rejection remains explicitly recorded, not retried on GPU
recreation. Source load drops old batches/cooldowns with the old Scene.

Damage and source DentState/blow records use their existing real consumer/save
rules. Original Hatch WGSL explicitly lacks dent deformation; this feature
does not claim a new visible dent shader. On-foot Source saves omit the parked
car and reconstruct fresh startup stock on load; backend prop poses remain
transient as before.

The existing63MiB shape allowance and64MiB Scene total remain. No shape is added:
the complete Western+Home shape reservation remains65,995,872B. The focused
source case measured245,160B known record reservation and266,481B Home owners
before adding the explicit16B existing-audio sequence guard; final logical
figures are245,176B and266,497B, inside the existing1MiB records allowance.
Fixed retained receipts, simultaneous drained batch copies and32 presolve
snapshots are included. No per-step allocation/IO/RNG is introduced by contact
capture; existing requested diagnostic JSON remains separate. These are logical
reservations, not measured opaque backend heap/RSS or performance claims.

Root practical command adds `--prop-impact-check` to the existing
`scripts/rust-rapier-r2-smoke.mjs` command. It follows the already traversed
Petřínská segment east, reverses ordinarily to the authenticated clear run-up,
then approaches genuine row16071 under ordinary feedback controls. Target cruise
is4.8m/s; the actual accepted speed, damage, dent force, source-audible gate and
actual audio delivery are recorded honestly. It then reverses clear, waits for
natural sleep, captures TPV/top and a later actual pedestrian Eye view, and
continues the same pause/GPU/F5/menu/fresh lifecycle. No fake impact, body/heading
patch, map edit, reroll or forced sleep exists. `--weather-check` can run first
on the same route; Snow remains actual if selected. A quiet accepted knock is
reported as quiet. A road-clear run does not qualify these encounters.

Focused CPU evidence: real2_1/2_2 whole capture/cook plus source-row detachment
and once-only/foreign drain checks pass. An explicit primitive setup using the
real source bin model/row/rules exercises the first fixed solve, genuine incoming
dent, immediate sound cooldown and a new contact after ordinary fixed cooldown.
Receiver-only fixtures verify landing/prop/wall order, hosted Original identity,
disjoint row keys and stale/replayed/reset rejection. Physics carrier and feature
bin strict Clippy, Node syntax/source/prop checks pass. One earlier test setup
asserted it must hit the fixed fallback, but its genuine pre-overlap fast path
accepted first; that failed fixture assertion was corrected and the fallback
was exercised separately through a real primitive solve. No lane game/GPU,
release, performance, audible-output or live visual acceptance was performed.

## Combined native acceptance, 2 December

The shared frozen `eccde8a5` / source `c92472d5` passes
`docs/evidence/rust-rapier-r2-smoke/1796181458359-35104` with actual Rain/Snow
driving first, then genuine mapped row16071 contact. At Scene sequence19,336,
the first fixed response records4.71498m/s closing speed and a positive solved
normal impulse. Source fixing rules apply0.100193 damage, dent force0.235749
(below threshold3), and heard1.41449. Exactly one Bin event names the actual
Original key8589934594 and mass1100; delivery is `no_device`, not heard audio.
The scalar collision return stays0. No new dent deformation is expected.

Ordinary reverse clears the bin by1.0444m in102 steps, followed by natural
sleep and genuine retained bin pictures. The same run completes exit/remount,
paused GPU recovery without replacing physics, logical Source save/menu and
fresh launch, with two clean exits. Selected current Eye/bin and unchanged
same-binary contact TPV pictures were reviewed. Recovery/fresh precipitation
exposure remains a separate visual limitation, documented with the weather
acceptance. The earlier failed overhead-turn observer tail remains failed.

Incoming moving-prop/cooldown behavior retains focused CPU evidence only.
Other furniture families, spills/landing notices, visible dent deformation,
legacy-body impacts, audible output, performance and full R2 remain open.
