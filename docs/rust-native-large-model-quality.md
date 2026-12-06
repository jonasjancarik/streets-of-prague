# Native large-model Source detail reach

Native presentation now consumes the existing cached Effective.street row for
these already admitted Source model families. Whole presets, Street-tier and Auto
controls stay gated; no individual slider or new preference/save field is added.
The canonical fewReach values remain 1, 1, 1, 1.25, 1.6 and 2.4 for
Lowest/Low/Medium/High/Ultra/Max.

| Consumer | Source entry | Source retained detail |
| --- | --- | --- |
| Tram picture | 57m × fewReach | 68m × fewReach |
| Boat body fittings | 50m × fewReach | entry × 1.15 |
| Ferry body fittings | 50m × fewReach | entry × 1.15 |
| Funicular body fittings | 50m × fewReach | entry × 1.15 |
| Player and Police helicopter fittings | 60m × fewReach | entry × 1.15 |
| Cruise occupants | min(32m, 1.5 × avatarReach) × fewReach | entry × 1.15 |

Tram's distinct 57/68 rule is preserved. Its existing picture updater already
accepted a scalar; Native formerly passed literal 1. All other listed body
consumers used a fixed High value. Shared pure Street::few_near implements the
exact Source streetNear strict squared-distance comparison for the normal
finite, nonnegative domain. Infinity (including the above-view sentinel), NaN,
negative distance/base/scalar and overflowing bounds cannot reveal detail.
Cached preference changes reach the existing next actual-camera update; there
is no new clock, sampler, route query or RNG draw.

The main application changes are four existing presentation-call arguments.
The shared aircraft view updates both existing Police and player entries using
their actual snapshots, preserving player wreck suppression and every existing
foreground/body-key rule. It does not touch Police births, flights, health,
contacts or actions. Boat/ferry/funicular model transforms and support, Source
water/rail motion, tram doors/opening interpolation, passenger timing and all
actual movement authorities are unchanged. Independent shadow/reflection passes
continue to consume the same accepted Source scene/model packets and their own
existing visibility; no secondary camera overwrites primary LOD state.

## Cruise state and resource ownership

Cruise occupants have a separate inline occupant_close:[bool;13] in the same
boat State, alongside the existing body flags. The authentic Source list has
four Cruise rows and up to thirteen boats. Flags use that same owner/map/epoch
and stable boat index, never a CityActor raw slot or another namespace.
The body and occupants retain their different thresholds independently; the
one existing primary-camera distance is reused. Above-view calls clear both
shown states. GPU loss does not advance clocks or reset the retained owner;
actual State/map replacement initializes both arrays false. Same-owner semantic
reset retains them like existing body flags.

The raw new payload is 13*size_of<bool>; the actual aligned State delta is
reported by the compiled type, not guessed from that raw count. Existing static
and runtime 128KiB coordinator assertions include size_of<State>. The retained
cold-credit check precedes the existing instance allocation; the later retained
Cache loan shrink also includes actual State size. No new credit manager or
unfunded Vec exists. The existing maximum three instance rows per source boat
(39 slots), all real model pages and GPU/Queue banks remain unchanged. Actual
payload fields now drop before the retained boat CPU token. Current/worker and
old/replacement owners otherwise keep their existing loans and refusal paths.

Existing status now reports the cached source_detail_policy for each family;
boats also expose both thirteen-flag arrays and the independent occupant radii.
These are configuration/diagnostic fields, not fabricated accepted-frame or
physics receipts. Existing actual render packets, identities, frame readiness
and captures remain the evidence for what drew. No actor, model, draw bank,
capacity, geometry, material, lighting or mass was added or clipped.

## Focused checks and ordinary routes

The existing App graphics module adds
persistence::graphics::tests::large_source_models_keep_exact_street_near_hysteresis_and_reject_invalid_distances.
The existing Native boat module adds
native_boats::detail_tests::cruise_occupants_have_separate_source_hysteresis_in_same_paid_boat_scope.
The latter checks independent body/occupant thresholds, another row left
unchanged, same-owner reset/scope preservation, overhead and actual State-end
initialization. Existing constructor/retained-size assertions remain in place.

Existing ordinary boat, ferry, funicular, tram and player-helicopter observers
verify source_detail_policy against the actual cached graphics inputs on entry
and on their existing captures, including their existing pause/recovery/save
paths. The Police response observer checks the same shared aircraft policy when
its genuine aircraft draw owner is present. The small shared assertion helper
only checks those returned snapshots and passes the original shot result through;
it does not launch a scene, alter controls or add waits.

Reuse the recorded ordinary command arguments with the next frozen binary:
rust-boat-smoke.mjs (pedal/Swan), rust-ferry-smoke.mjs (P2),
rust-funicular-smoke.mjs, the existing tram passenger/manual/shift route,
rust-player-helicopter-smoke.mjs and the existing three/five-star response.
Their seed/bank/placement and model prerequisites remain mandatory. No actor
placement, frozen NPC, forced heat or alternate boarding is introduced.

Lane checks: eight Rust parser passes, seven Node syntax passes; 30 canonical
family-policy packets, 30 wrong-policy refusals and 30 unchanged-shot results;
existing ferry/funicular/tram observer self-tests pass. No Cargo, link, GPU,
private SOP graph or performance run occurred. Coherent compilation, CPU filters,
actual quality changes/picture recovery and Eye/overhead visual review remain
Root's combined acceptance. Metro's separate 7df return remains required; this
family batch does not imply full-preset/Auto or other missing consumer completion.
