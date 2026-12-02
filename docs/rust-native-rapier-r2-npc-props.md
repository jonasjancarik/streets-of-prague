# Nearby dynamic Bike and mapped-bin gameplay

The real finite-mass NPC Bike roster now participates in the same mapped-bin
gameplay rules as the existing Original/owned bodies. This extends that roster;
it does not qualify every legacy NPC class or other furniture families.

Before the sole Scene step, the existing fixed dynamic-body table supplies actual
full City IDs, handles and point velocities for standing-bin knock selection.
After solving, the actual mutable Bike lease receives Source damage/dent rules
from genuine solver-manifold/contact-ID evidence. There is no physical impulse
relay into an already-solved body, second shove, rollback or world step. The
existing first-fixed-response fallback remains explicit.

The rules retain bin mass25, detachment threshold2.5, fixing damage
`speed*.05*.5*.85`, fixing dent force `speed*.05`, detached-body dent threshold3,
heard factor.3, the actual per-prop .25s cooldown and audible threshold1.2.
Standing contacts use actual Bike toughness and one largest Source Wall
notification per body. Quiet contacts can correctly have no damage or sound.
Rider fall/ejection, identity, Look, health and bags remain the existing single
reserved Cycle Step consumers. NPC density, constructors, RNG and AI phases do
not change. Existing player/owned prop batches and their event order remain.

## Bounded ownership and drain

Effects stream through actual borrowed leases instead of retaining a Cartesian
actor/prop archive. Up to32 props retain one fixing plus one cooldown-controlled
against outcome each; up to32 NPC bodies retain their largest Wall outcome.
Damage/dents from other contacts are applied immediately to the actual Car and
counted, with a bounded last-contact diagnostic. No distinct downstream sound
attempt is discarded to make a log fit.

A private non-Clone epoch/sequence batch drains once in Main immediately after
the Core callback, alongside the existing player/owned drain and before ownership
transitions. Unconsumed semantic outcomes block acknowledgement. Empty batches
may be acknowledged by existing CPU callers. Audio validates both batches before
any submission and uses the real City ID or disjoint mapped-prop emitter key;
actual no-device/queue/cooldown results remain visible. A retained last semantic
outcome carries epoch, sequence and full ID for polling, never a second delivery.

The selected Scene partition is2MiB owner records +94MiB shapes inside the SAME
96MiB reservation charged to the unchanged768MiB cache. Per-tile cook, worker,
geometry, source faces and support pins do not change. Final full Home/tree/Bike
records measure1,095,602B. The retained Effects, conservative two drained/ABI
copies and one streaming Event are charged; there is no per-pair Vec.
Historical absent-partition metadata still means1MiB records (64/63 or96/95);
the validator never silently admits an old receipt under the new partition.

## Checks and ordinary observation

The existing actual Home/neighbor source case now also exercises genuine mapped
row905 against a live90kg/two-wheel City Bike in the same Scene, with stable
handle, one step, exact owner, once-only source fixing and actual damage-before/
after. A controlled lateral CPU approach solves at2.881206611962427m/s and
applies0.06122564050420158 damage. Its audible threshold is not met; no sound is
invented. This is a real-geometry controlled fixture, not ordinary driving.

The earlier forward fixture is preserved as a finding: two quiet contacts around
.0253m/s did not detach the bin. It is not replaced by a claimed forward success
or physics tuning. A first fixture-construction attempt correctly refused rider/
velocity state before the genuine restored factory; those explicit initial
conditions now follow lease construction. Initial compilation also rejected a
missing leading zero in one float literal; corrected code is the checked result.

Existing actual north cook/install remains68,137,456B (68,142,960 with the full
R2 primitive reservation). Home+West retained shapes remain65,990,496B before
that reservation, including genuine retirement/recook/stale lifetime checks.
Both fit the selected94MiB shape share. The existing finite-mass pair/takeover/
missing-support case still passes. The audio receiver checks full-ID emission,
foreign epoch refusal before side effects and replay rejection.

Use the existing ordinary rider scenario with optional collection:

~~~text
node scripts/rust-rapier-r2-smoke.mjs --rider-contact-check --npc-prop-check --binary=FROZEN
~~~

The collector follows that same route and lifecycle. It creates no actor,
placement, shortcut, reroll or extra chase. A genuine outcome must retain the
actual live finite90kg/two-wheel owner, source row/digest, solved impulse, exact
numeric rule and audio-drain stamp. Epoch/sequence/full-ID deduplication prevents
polling a retained outcome from inventing deliveries. If no NPC/bin outcome is
seen, `npc_props.contact_qualified:false` and an explicit reason remain; passing
the other scenario does not qualify that contact. Root owns live replay and
TPV/Eye/top review. No lane game/GPU, release executable or performance claim.

Final focused results: actual Home/player+NPC rules PASS1/0.55s; north install
PASS1/0.62s; western retirement/recook/stale lifetime PASS1/0.88s; full Home/tree/
finite-pair/takeover/missing-support PASS1/0.24s; exact-ID audio receiver PASS1/
0.00s. Native all-target rapier-feature strict Clippy PASS17.84s after moving the
test module below its fixture items (the first strict attempt reported that
ordering lint). Node syntax, existing R2 observer contracts, NPC deduplication/
numeric/owner refusals and historical/new partition checks pass. Default Rust
behavior is unchanged by these feature-gated consumers; prior default evidence
is reused, with shared release/Wasm/integration checks left to Root's batch.
