# Owned base Van

This slice admits the actual source default Van through the existing owned
four-wheel path. It adds no movement controller, boarding implementation, handling
selection or traffic vacancy rule. Physical remains the only player handling mode.

The source has **no named Van variant**: `src/car.ts:112` defines `TYPES.van`,
`VARIANTS` has no Van entry, `Car.refit` therefore keeps the base type, and
`Car.modelName` returns null (`src/car.ts:1980`). The generated Rust catalogue has
one default-style Van profile, `variant: None`; traffic's Van variants list is empty.
No named petrol/diesel Van is invented, no name is discarded, and no constructor
selection is rerolled. The source base profile retains its real dimensions, wheel
rig, mass, power, brakes and door geometry. Source-compatible saves use type `van`
and null variant. A supplied unknown name must refuse native restore with the raw
document retained, rather than silently selecting the base profile.

`CityVehicle::supported_player_four_wheel` now admits the unchanged Sedan policy
or that exact default Van profile. It compares the actual catalogue specification,
axles, toughness and full interaction geometry. Other classes/styles remain gated.
`validate_restored_four_wheel` rejects generated dent blows and armour before body
budget or City ID allocation; this does not change the separate live profile check
used to capture truthful damaged saves.

Vacancy remains private `RestoredPlayer` provenance owned by the linear body lease.
Generic detach does not make a traffic Van empty. The separately qualified completed
source contact-release transition can establish driverless loose provenance.
No natural parked-car producer,
theft, occupant deletion or passenger system is supplied here. The original Hatch
retains its own body and identity when the restored Van is controlled.

## Shared transaction and host boundary

All existing APIs remain in use:

- `CityVehicle::from_restored_four_wheel` performs checked cold construction.
- `NativeMotion::reserve_control_return` reserves the real destination before the
  original Hatch and owned body move.
- `NativePlayerVehicle::adopt_restored_four_wheel` uses the common quick cold-seat
  source path and actual SELF look. Ordinary E uses the existing timed GetIn path.
- `prepare_boarding_step`/Game tick/`reconcile_boarding` preserve the same lease,
  actual role and source loose insertion order through entering, cancellation,
  seating, LEFT and the remaining exit Rise animation.

`native_four_wheel_scene::prepare` consumes the save lane's typed
`Resume::owned_four_wheel_class`, verifies the returned real Car has that same
class, checks the actual class's far/near geometry and both donor-parity cabin fits,
then prepares the complete fresh candidate. It never substitutes a Sedan or Hatch
body. Missing support/assets or failed reservation drop the candidate before auto
write. Original live scene, graph budget and old lease remain intact.

The presentation lane supplies actual class-aware BodyFrame and SELF cabin inputs;
the save lane supplies class-aware source capture/import. Root owns Main adoption,
audio/readiness wiring and the ordinary-control lifecycle harness. No new feature
flag is needed beyond the existing actual traffic and near-body resource gates.
Van cockpit is unsupported by `NativeCockpit`: Eye intentionally keeps the existing
vehicle chase path until a genuine Van cockpit is implemented.

## Checks and acceptance

Focused CPU checks cover exact base profile/door admission, corruption/dent refusal
before identity or budget mutation, linear lease retirement, and the same timed
exit/cancel/remount/short Physical drive path as Sedan. The explicit real-asset cold
scene carrier uses the existing prepared near-traffic cache and Prague assets to
check matching Van body/cabin/SELF, original-Hatch retention, one reserved return,
source save/radio preservation and no auto write before the candidate is complete.
No new reference corpus or GPU run is part of this lane.

Live acceptance remains Root's ordinary cold Van load → timed E exit → walk and
cancel/remount the same ID → short Physical drive → save/menu/fresh load → pause/GPU
recovery sequence, reviewed in TPV, actual pedestrian Eye and normal overhead.
These checks do not qualify all vehicle classes, a Van interior camera or a natural
parked-car population.

## Connected native checkpoint, 1 December

Root integrated the factory, save, scene and presentation slices at `c6dc709a`.
Release executable SHA-256
`01bafc24261e5ac3d89b0ef1a4960aa2f3b46e804079c744da609b0fc9aad810`
passes `scripts/rust-sedan-smoke.mjs --vehicle=van` in local receipt
`docs/evidence/rust-van-smoke/1796097011506-39796`. Ordinary timed exit,
walking, entry cancellation, same-ID remount, Physical throttle/steering/wheels,
pause, source-compatible saves, menu reload, fresh process and actual GPU recovery
pass. Both owned processes exit cleanly. The 1,188 fixed steps advance 17.8 seconds
of unpaused simulation, with no readiness retry. These muted accelerated commands
are correctness evidence, not sound or frame-rate qualification.

TPV, normal overhead and actual pedestrian-eye captures were reviewed. For the
longer Van the observer walks along the street to see its front and then returns
to the same door; the earlier close side view only filled the frame with bodywork.
No actor is moved by a placement command. Eye while seated retains the existing
chase view and leaves SELF/glass masks clear. The genuine base body, cabin seats,
mirrors, lights and registration are present; complete interiors, deformed dents
and all other classes remain open.

The first live receipt `1796096878018-43780` remains failed: its observer required
explicit null in the diagnostic Car variant, which actually omits unnamed variants.
Only that observer was corrected; source save JSON still requires `variant:null`
and the native Van writer omits the source-undefined `ram` field. The initial
successful lifecycle receipt `1796096906572-8408` remains separate from the improved
pedestrian framing. Affected formed Sedan/cockpit receipt
`docs/evidence/rust-sedan-smoke/1796096934961-47504` also passes on the same binary
(800 steps, 12 captures, two clean processes). Strict native all-target Clippy and
the release build pass. No overall stage is closed by this checkpoint.
