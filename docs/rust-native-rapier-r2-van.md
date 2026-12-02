# Owned Default Van in the shared R2 Scene

This opt-in slice adds the genuine Source Default Van to the existing dynamic
Original Hatch. It uses the actual owned City ID/lease, preformed Van body,
cabins, SELF driver and two front doors. It does not substitute a Sedan or add a
handling mode. The normal Physical baseline remains available without R2.

The authored profile is2200kg,5.2×2.0×2.3m,RWD, front/rear axles1.7/−1.65,
track1.69 and wheel radius0.34. Source weather is1.1 and toughness4.5. The same
existing four-wheel preparation derives COM,inertia,springs,damping,steering and
drive inputs from that profile. A coefficient above1 is valid; it is not a
normalized weather Condition. Wet/snow inputs still use the real Source road
multiplier on the retained four wheels. Wall damage is
`max(0,closing−toughness)*0.85`; landing damage retains its existing Source rule.

## Authority and ownership

The original Hatch and one owned Van are dynamic in the SAME CPU Scene. Both
controllers update before one world step; both full poses, origin velocities,
angular velocities and four wheel readbacks publish with the same epoch/sequence.
The existing post-boarding Core callback remains the only chosen car mover, after
the unchanged lane-assist/Satnav input filter. There is no copied logical Car,
second Scene step, new clock or parallel legacy advancement.

When Game hosts the Van, NativePlayerVehicle retains the original Hatch. At
Source LEFT/Rise/return, the same Van lease moves to NativeMotion; its external
readback bypasses legacy coast. The same controller persists through remount,
pause and GPU loss. Required support includes both cars and sleeping props.
Missing actual geometry/support/consumer capacity holds before stepping.
Whole logical load creates a new Scene. Source v1/v2 save fields are unchanged;
the occupied Van is saved, while transient wheel/backend state is not serialized.

Normal receipts name the actual source and other full body keys. A migrated
dynamic pair delivers gameplay/dent/collision effects once with `AlreadySolved`
and no second physical impulse. A still-legacy peer uses the existing normal-only
`LegacyRelay`, with its explicit frictionless, infinite-mass/one-dt approximation.
Police pair callbacks and the one cycle effect Step remain intact. Two chassis
touching the same person select its strongest real contact before consuming the
existing once-only full-ID witness. No speculative people/IDs/RNG are introduced.

One sealed mapped-prop batch includes both real body identities. Occupied dynamic
landing, own prop notices and Wall stay ordered; parked-owner notices retain their
actual emitter. Fixed-bin detachment still accepts one genuine source knock per
row, bound to the chassis which accepted it. It adds no second shove or event
family. Existing Source cooldowns and numeric thresholds remain intact.

## Presentation and bounds

The unchanged near body/cabin/plate data uses a fixed per-instance64B external
wheel bank. All four actual phases, steering and suspension values are used for
both controlled and returned-loose Van; rigid body tilt is not applied twice.
Legacy near pictures use the existing neutral external branch. The pose stride
remains144B. Both complete Source shader profiles and the legacy composed variant
are checked. Near-bank CPU capacities and its additional65,536B GPU buffer are
included in existing32MiB/512MiB bounds; no frame resource allocation is added.
CPU picture history retains the actual external phase/registration after return
so renderer recreation cannot seed it from a new position. This history owns no
Car or City lease. Van seated Eye keeps its existing chase fallback.

The real Home CPU pair measured 24,433,488 B shapes and 307,394 B owner records.
The fixed second-chassis shape reservation adds128B; complete accepted Western
geometry plus both canonical stem slots therefore reserves66,041,280B, below
63MiB by19,008B. Owner records stay within the existing1MiB part of64MiB Scene.
No source faces, population or global limits are reduced or raised. Real overlap
can still refuse admission. Worker/cache/source-map accounting remains unchanged.

## Practical qualification

Root runs the existing owned-vehicle observer with:

```text
node scripts/rust-sedan-smoke.mjs --vehicle=van --rapier-r2-check --binary=EXE --seed-profile=GENUINE_UJEZD_FOOT_PROFILE --seed-slot=hand:1 --near-traffic-cache=FILE
```

Its Source validator derives only the existing car/heading fields. The same
ordinary E exit, vacant-body picture, entry/cancel/same-ID remount, short throttle
and steering, pause, F5/menu/fresh and real Destroyed/GPU recovery remain required.
The flag checks the actual keyed pair, one Game/Scene clock, four wheel data,
returned lease/picture and both published source positions. It records full
physics status in the existing trace. TPV, on-foot Eye and normal overhead views
need Root's visual review; no per-ID GPU visibility counter is invented.

The initial runnable scope used genuine Ujezd stock geography. The later
[geographic startup correction](rust-native-geographic-startup-stock.md) prepares
Source's actual street/kerb stock before fresh owned/cycle adoption and adds an
explicit full-Praha observer proof. Its CPU source/support checks do not constitute
a live full-Praha Van qualification. Clamped far support or moving a live Original
for test convenience is not admitted.
Other owned classes/variants, additional dynamic City bodies, full police/officer
interoperability, upper wood/falling trees and high-speed/rollover qualification
remain required follow-ons. No native performance/audio-output claim is made.

## Checks

The real Home pair retains its actual lease, source World/support and two distinct
bodies through120 single Scene steps, genuine dynamic-pair contact and foreign-ID
refusal. It also checks cold first-use query visibility without an extra step.
The existing legacy-relay receiver and new AlreadySolved receiver check one event,
no duplicate solver response and stale replay refusal. The near renderer checks
actual independent wheel data, rigid tilt, unchanged registration and no second
distance clock, alongside existing composed Naga/layout and bounded-driver cases.
The owned observer Source/self-test passes. Root owns combined build/device/live
acceptance; CPU checks alone do not qualify the practical route.

Final Native all-target feature Clippy passes. The real pair and first-query
checks pass together with the existing capacity case; the keyed audio receiver
passes its real full-ID emitter/order/replay checks. The near renderer batch has
11 passes and one existing cache-dependent ignored case, including all composed
shader variants. Both actual external-car receiver cases pass. Shared release,
Wasm and device acceptance remain Root's combined batch. Default Native bin
Clippy also passes.

Early private checks failed on a stale test type path, the real profile weather
range assumption, one old test literal, test float syntax and style/borrow issues.
These are retained as failed development results, not live receipts. No lane
game/GPU/release run was performed.

## Initial owned-pair bootstrap

The cold owned scene has no initialized Traffic population yet. Its genuine
Original/Van pair can already produce a solved contact on the first Scene step.
Admission therefore checks the actual hosted pair and picture capacity without
requiring the later legacy population phase when no legacy proxy exists. Any
real legacy proxy still requires the complete existing Traffic/graph consumer.

At the ordinary initial contact tail, the actual already-solved hosted four-wheel
receipts pass through the same Motion pair gameplay rules once. This path cannot
query or advance legacy vehicles, construct actors, draw RNG, or age Bags/Cycles.
Both original body identities, support and external owner/sequence are validated;
LegacyRelay and stale/replayed batches refuse. Contact audio uses the actual Scene
sequence in both initial and later R2 contact phases. The focused initial receiver
check covers one real lease, no legacy movement/query, and no replay. Native
all-target feature and default bin Clippy pass after this correction.

## Returned-Van authority correction

Live `1796198935666-33736` on immutable `f9dccb44` passed startup and Source
LEFT/Rise, then failed the observer's required authority check after112 Scene
steps. The exact returned Van lease remained dynamically owned by Scene while the
host's loose-cohort loop also sent its full ID as a legacy kinematic snapshot.
Traffic/hosted cohorts already excluded that ID; the loose cohort did not. This
was a real duplicate contact authority, not a harmless diagnostic alias.

The loose-cohort builder now excludes the actual retained `r2_owned_id`. Scene
also rejects that ID in contradictory proxy input before pin/backend preparation
or stepping, and owned admission refuses an existing proxy alias. The SAME Van
controller/body/readback and exact City lease continue through LEFT, Rise, loose
coast exclusion and remount; no source pose, solver impulse, timing or observer
gate is changed. All bounds and source content remain unchanged.

The actual Home dual-body check still completes120 shared Scene steps with the
same supported bodies/lease. It now deliberately submits the contradictory real
Van snapshot and verifies refusal with unchanged body/collider counts, steps,
readbacks and proxy status. A focused Source cabin receiver separately completes
LEFT/Rise/loose/remount using one frozen external readback, proving no legacy
coast, wheel reset, replacement lease or second physical controller. That receiver
is an ownership check; it does not pretend to run another physics world. Root
owns the immutable ordinary lifecycle retry; the original failed receipt stays
failed.

## Actual RWD handbrake receiver correction

The full-Praha receipt1796204356481-8628 on frozen6276 remains failed: after
ordinary exit/cancel/remount and a real drive, Van stayed at2.454m/s with all four
wheel contacts, braking=true and no Scene/support fault. The QA stop helper at
that revision issued204 ordinary handbrake ticks (24+180).

The exact pinned Rapier0.36.1 controller chooses nonzero engine_force instead of
brake on each wheel. Source pedal smoothing decays asymptotically, leaving tiny
positive rear engine commands on the RWD Van and suppressing its real rear
handbrake. This was not a mass, gravity, world-contact or observer-distance issue.
The command adapter now sends exactzero engine force ONLY to wheels under the
actual rear handbrake. Logical pedal smoothing and actual front drive remain
unchanged. No body velocity, braking coefficient, solver step or budget changes.

The actual DefaultVan controller fixture failed first:4.397559m/s after204 brake
ticks, initial4.856942m/s; first rear engines1794.529603N each despite positive
203.303789Ns brakes. With the correction, the SAME dynamic body stops below.05m/s;
first rear engines are exactlyzero with unchanged brake commands and positive
logical smoothed pedal. The same focused check preserves FWD front power during
a rear-handbrake request. All six affected Hatch/Van controller checks pass.
This CPU receiver proof does not replace Root's real-Praha lifecycle replay.
