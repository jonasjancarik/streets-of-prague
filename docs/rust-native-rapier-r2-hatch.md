# Opt-in first Hatch Rapier slice

## Native Scene partition, 2 December

The real northern rider encounter on frozen `6276c103` cooks its required
`52_62` source, but Scene installation refuses. An actual-data reproduction
confirms Home `52_61` needs 32,441,888 B and northern `52_62` 35,695,568 B:
68,137,456 B total, already above the old 63 MiB shape allowance before R2
primitive capacity. The old failed receipt and CPU reproduction are preserved.

The next candidate reserves 96 MiB for the native Scene, including its existing
1 MiB owner-record allowance, from the **unchanged inclusive 768 MiB cache**.
This changes that cache's partition; optional scenery has correspondingly less
room. Exact source triangles/support and existing per-tile cook, worker, GPU,
collider-count and ownership bounds are retained. Direct source cooks clamp
their available allowance to the existing per-tile limit. Observers accept only
the explicit historical 64 MiB or new 96 MiB charged partitions and validate
actual shapes against the selected share.

This solves a measured required-pair capacity problem, not an FPS optimization
or a full-city residency proof. Longer routes, multiple retained support owners
and more spatially local collider preparation remain required qualification.
All 42 affected `native_physics_main` checks now pass at `2eba07e0`, including
the actual northern pair, charged ownership/cancellation/reset, Van braking and
the real bin-contact loop after R1 already stepped. The first 40/41 result
exposed that late Original admission started a private sequence at zero; it now
joins the existing Scene step. Both failed logs remain preserved. The next
combined build and connected replay remain pending.

The additive [rider consumer](rust-native-rapier-r2-riders.md) connects actual
count-reserved Source ejection to the same contact pass. Its ordinary encounter
observer is prepared; live rider acceptance remains separate from the dry,
weather and prop receipts below.

This bounded first R2 implementation has the connected native acceptance below;
it does not replace the existing default Physical mover yet. Build
with `rapier-physics` and request both `--rapier-r1 --rapier-r2`; a flag/feature
mismatch refuses. There is no handling menu or additional simulation clock.

## Connected native route, 2 December

Frozen `f9711f89` (source `5d45b0f2`) passes
`docs/evidence/rust-rapier-r2-smoke/1796178165435-42920`: genuine unchanged Praha
foot save, ordinary walking/E and timed entry, three-point turn,214.10m forward
and167.38m reverse driving, full western collider crossing/return/retirement,
exit/remount, paused genuine Destroyed callback, retained CPU body/wheels,
Source F5/menu load and fresh process. Both processes exit zero; all route phases
record zero collisions and damage. Reverse travel explicitly opposes the mapped
one-way; it is not legal DriveWay acceptance.

The same Scene advances9374 steps alongside156.2333s of Game time. All four
wheels retain actual contact; full Home/West shapes rise to65,995,872B and return
to32,447,264B after the unused western owner retires. Six selected TPV, normal
overhead, pedestrian Eye, recovered parked, remounted and fresh images were
reviewed. Close door-side Eye framing, coarse western facade coverage and fresh
Source startup-stock/curb presentation remain visible limits; this is not complete
appearance acceptance. No live legacy impact occurred: Person/Walker proxies
were observed, but normal-contact delivery remains focused CPU evidence.

The combined strict Native all-target, release and shared Wasm checks pass in
`.codex-attachments/build-native-r2-shader-batch-20261202/result.json`. Practical
commands cover160.78 simulated seconds in31.87 command-wall seconds (about5×),
with fixed1/60s and single-step driving feedback. This is behavior evidence,
not frame-time, audio, hardware-input or full driving qualification. The earlier
test-only constant-assertion lint and CRLF startup failure remain preserved.
Wet/snow, rider effects, real trunks, prop-impact notifications, police and all
other admitted vehicle classes remain required before default migration.

The existing Core `Game::tick_with_car_step` callback replaces exactly the old
car advance. Source boarding consumes controls first; lane assistance and Satnav
stay immediately before the same chosen mover. The callback updates the real
four-wheel controller, steps the existing Scene once, and publishes full pose,
origin velocity, angular velocity, four wheel contacts/rotations/steering and
suspension lengths. Existing prop dynamics use that same step. The later
`finish_owned` hook acknowledges contacts and publishes props without stepping.
Crowd/missions/body contacts and the deferred bike life/refill phase keep their
existing order. No RNG or actor movement is added to snapshot preparation.

The actual default Hatch profile/axles supply dimensions, 1100kg mass, CG shares,
ride frequencies, compression/rebound ratios, travel, brake/engine/grip and
inertia. Map f64 east/north/up maps to backend east/up/negative-north. The model
origin is distinct from COM: initial linear velocity adds omega cross rotated
CG, and readback uses `velocity_at_point(model_origin)`. A genuine model-ground
pose seeds the body. Public Rapier ray suspension uses a load-derived neutral
sag and symmetric ray-travel clamp; this is an explicit native adaptation,
not a claim of legacy suspension equivalence. Actual Source road inputs now
reach the same four retained tires: `wet=conditions.wet`,
`snow=conditions.cover`, and `street_snow=1-conditions.cleared`. The actual
post-boarding callback determines driven versus parked. The existing Source
`RoadConditions::multiplier(real PhysicalSpec)` scales each cold dry
`friction_slip` baseline; the lateral stiffness baseline remains unchanged.
Rapier's combined forward/side impulse limit consumes that coefficient. This
is an explicit native grip adaptation, not legacy handling parity. All four
finite/nonnegative targets are checked before any field changes, always from
the retained dry baseline rather than the last scaled result. A genuine grip
change wakes the same body; unchanged coefficients do not repeatedly wake it.
No wheel rotation, steering, suspension, contact, body or controller is reset.
The legacy/default mover keeps its existing actual weather path.
First-use static AABBs and wheel
scratch are prepared without another world step or consuming island flags.

The same dynamic Hatch persists during boarding, occupation, exit and parking;
legacy `native_car` and parked/coast advancement reject/skip that external owner.
The original shared Hatch pose remains144B. Its one existing bank gets a retained
64B four-wheel uniform: actual wheel rotation plus one retained cold source phase,
actual travel and actual steering. No second wheel-distance integrator exists.
The full body basis supplies tilt, so the legacy wheel/body tilt is not applied
again. The source registration/coachwork/doors and all other vehicle banks remain
owned by their established consumers. GPU loss recreates resources and retains
CPU Scene/body/wheels; logical Source saves omit backend handles and wheel state.
A real load creates a new Scene/epoch and reconstructs source startup stock.
A foot save's `car:null` never proves confiscation.

Legacy interoperability is deliberately temporary. Up to32 actual nearby City
cars and8 actual Crowd people plus the on-foot player have bounded authenticated
proxy slots. The snapshot is taken before the Core car callback from the same
actual admitted owners, full IDs, source primitives, transforms, support and
velocities. Held Traffic/loose actors use their real retained pose and zero
velocity. A kinematic proxy advances for this dt; the real legacy owner still
advances exactly once in its existing later phase. That one-dt approximation and
infinite proxy mass are explicit. Source idle geometry provides upright height;
Down/Getup use a cold envelope over every retained canonical VAT row/vertex,
including native linear interpolation endpoints. This is a conservative animation
envelope, not a ragdoll or skinned-exact collider. Near unsupported walker flight,
perch/nonstandard scale or absent models/support cause a typed pre-step hold.

Only authenticated legacy proxies use friction0/Min. Rapier solves the migrated
pair once. The normal receipt reads accumulated `point.data.impulse` from actual
`solver_manifolds()` and active deduplicated contact IDs. Collider order determines
the sign; the opposite solved normal impulse is delivered once to the same actual
legacy car, along with existing Source shunt/dent/crash rules. The dynamic Hatch
never receives legacy separation or a second legacy impulse. Full world tangent
impulses are not exposed by the pinned public API, so no guessed tangent is
relayed. Static/prop/tire grip is not replaced. A later legitimate legacy pose
change is not mistaken for a foreign ID; duplicate/stale full-ID receipts refuse.
Crowd Source retirement is witnessed for this exact frame: the same live ID gets
its effect or the actual already-retired ID gets an explicit retired-before-effects
outcome. A reused slot is never substituted. Police/officer/Inspector and actual
confiscation consumers remain unavailable until their separate real owner/proof
adapters are installed; this slice does not qualify those contacts.

Requested standing trees still have NativeKnown disks but no authored rigid
wood envelope. Before Scene/Game movement, the conservative actual and swept
chassis footprint checks the same admitted disks/provenance and holds explicitly
on possible contact. No guessed tree height, break threshold, removed occupancy
or fake collider is used. A road-clear demo does not qualify tree contact, fall
or TreeEscape. Required support pins, including parked/sleeping bodies, retain
the actual source World/IR through the existing cache and stale-worker lifetimes.

The existing Scene64MiB reservation is unchanged: at most63MiB shape allowance
plus1MiB owner records. Current fixed R2 primitive reservation is5,376B; known
full-capacity records are225,104B (including retained/temporary host receipts
and168B of retained tire baselines/applied receipt),
inside that1MiB. The prior complete western65,990,496B shapes plus this reserve
is65,995,872B, below66,060,288B. Actual Source Home R2 CPU probe reports245,233B
owned records and24,433,360B shapes before the168B tire record addition.
Whole-source faces and all existing
worker384MiB/tile96MiB/cache768MiB limits remain. Opaque backend heap/scratch/RSS
is not measured or claimed by this logical reservation.

Root practical command (feature binary, serialized real device only):

```powershell
node scripts/rust-rapier-r2-smoke.mjs --binary=YOUR_FEATURE_EXE "--facade-cache=.codex-attachments/portable-praha-20261201-27f3/Streets of Prague (native 27f3) & Praha/assets/native/facades"
```

The runner copies the genuine unchanged Praha foot seed, uses ordinary walking/E
and timed entry, then a real three-point turn and Physical feedback on actual
Petřínská points. It explicitly reverses west against the mapped one-way, crosses
into the complete51_61 collider owner, returns forward on the same street, and
requires unused-neighbor retirement. It records actual forward/reverse distances,
steps, collisions/damage, proxy keys and any genuine normal contacts. No encounter
is fabricated; a run with no contact records does not qualify live legacy impacts.
It checks backend/renderer wheels, same body across exit/remount, TPV/pedestrian
Eye/normal overhead, pause, real Destroyed callback/recovery, Source F5/menu load
and fresh-process reconstruction. Tree/consumer/support/budget refusals remain
explicit failures. Existing R1 scenario controls/defaults are preserved.

The next streaming candidate keeps the existing384MiB cooking reservation idle
inside the unchanged768MiB cache before ordinary/fine data fills residency.
Source capture or normal-to-R1 replacement borrows that same token; cooking
uses one shared worker lane and the other job slot remains available. A finished
replacement must prove its final residents leave room to restore the token
before publishing new owners. Cancellation keeps its real worker charge until
completion. Diagnostics report idle credit separately from captured work.
This changes admission order, not source geometry, actor counts or memory caps;
its actual city-boundary qualification remains pending in the next shared build.

Focused CPU evidence:17 physics cases pass, including actual Home/neighbor/Praha
cooks, first-query visibility, real-profile drive/steer/brake/readback and glancing
normal-only receipt. A native Motion case proves the real same lease receives
one normal impulse after legitimate later movement while Hatch pose/velocity
are untouched; replay refuses. Existing Core callback, Crowd generation witness
and source/standalone Hatch shader/Naga checks are reused. The observer syntax
and source/refusal checks pass. No lane game/GPU/performance run or live R2
handling/contact/visual claim has been made. Root performs combined acceptance.

The later first-query check also proves that new AND moved authenticated
kinematic proxy shapes are visible to real wheel-ray queries at the actual
body×local-collider pose before any world step. No CollisionPipeline is run or
island modified flag consumed to obtain that visibility. This adds one focused
case to the17 prior physics cases; unchanged real-source cook checks are reused.

Final consumer restrictions: near ridden/courier cycles hold before the Scene
step until real ejection/person/bag resources have their own early consumer.
An existing cycle-effect owner must be ready and have no active unsupported bag
frame. Four-wheel and riderless peers preflight the actual0.05s consumer
readiness plus conservative next-step support coverage, including the Source
controller's ±3.2m lateral offset. Held peers use their genuine retained pose.
A real Source route-end retirement is recognized only by the existing current
NativeTraffic full-ID retired_mask; its receipt is counted as
`external_retired_before_effects`. An unknown missing owner still faults.
The focused Motion case verifies both outcomes and replay refusal; the support
case verifies missing swept coverage and unsupported rider refusal before step.

Mapped-bin detachment, rigid response and solved-contact damage/DentState/audio
notices now share the Scene; see [mapped prop impacts](rust-native-rapier-r2-props.md).
The optional `--prop-impact-check` adds one genuine mapped-bin encounter to this
same route. The default road-clear run does not qualify prop gameplay/audio.
Rider effects, canonical trunk physics and
other prop families/spills remain required before default
driving migration. Actual braking controls do publish the real brake flag for
the established body/lamp consumer.

Public-only helper provenance (independently reviewed/compiled by Root):
vehicle candidate `public-rapier-vehicle/candidate/src/lib.rs` SHA256
`2fa24bf036cc3adcbad7e6dcb6bdf53b05f71c64b3deac84fab6f0e34d682c17`;
solved-contact API assessment `public-rapier-contacts/candidate/src/lib.rs` SHA256
`5c76d2649a280e5cfb42575b88bf2219c9961f9f6d0f17b6adabbbcb1eeda1be`.
The actual adapter uses the pinned installed0.36.1 public API and genuine
source profile/owner data; prototype constants and unsupported tangent receipts
are not installed as driving policy.

First live R2 receipt `1796177860786-43716` on frozen
`ffba6493` / source`9e0d57fa` remains failed: native exits1 during GPU
preparation with `external wheel suspension contract`, before any fixed step.
Root/QA checkouts include the actual Hatch WGSL with64CRLF lines; the lane
checkout usedLF. The new multiline source-fragment matcher had not normalized
those bytes. The repair normalizes the actual complete shader assembly toLF
before the same strict matches. No WGSL geometry/material/hinge/wheel math or
resource limits change. The focused case now feeds both original and CRLF
encodings through the actual standalone, SourceScene and atmosphere assemblers,
requires identical resulting source and validates each with Naga. This is a
text-assembly regression check, not a pixel corpus or live recovery claim.
Root owns the corrected combined build/device replay; no lane game/GPU run.

Root's corrected dry run on frozen`f9711f89` / source`5d45b0f2` passed in
`1796178165435-42920`:214.10m forward,167.38m reverse,9,374Scene steps exactly
156.2333sGame, complete West install/retirement, same body across exit/remount,
real Destroyed callback/CPU retention and logical F5/menu/fresh reconstruction.
Six selected views were reviewed by Root. There were no actual legacy contact
receipts; this does not qualify those impacts, audio, performance or all R2.

Weather CPU evidence reuses the real default Hatch/profile and same controller.
Three focused cases pass: Rain/Snow/Clear coefficient restoration without
changing a complete body/wheel snapshot, invalid last-wheel target rejection
before any actual wheel changes, and a real stepped lateral-slip case where
the Source snow grip limit yields less lateral speed reduction than dry.
The latter uses an explicitly synthetic primitive floor, not Prague geometry
or handling parity. The existing record/shape headroom case and affected
physics carrier strict Clippy pass. No lane game/GPU/performance run was made.
`physics.r2_weather_supported` advertises the consumer capability;
`physics.r2.tires.applied` records the exact pre-Weather-update conditions,
multiplier and four coefficient arrays consumed by that step. Current Progress
conditions may be one Source frame newer. Parked policy uses driven=false,
so its multiplier remains1 even while actual wet/cover persist.

With the complete native fixed-weather/precipitation slice installed, append
`--weather-check` to the same R2 command. The default observer is unchanged.
It reuses the shared ordinary `selectWeather` pause-menu helper, after the
already qualified dry street return. Rain and Snow each accumulate through
unchanged Source updates (at most9,000 ordinary1/60 steps per choice, with a
90s real-time bound), then reverse/forward over the midpoint of the same
already-traversed authored street segment. This is a local review target,
not an invented graph/access certificate. Each phase checks one exact
pre-step Conditions→four-tire receipt, actual wheel rotation, unchanged
body handle, and third/normal-overhead precipitation captures. The same
subsequent exit, pause/GPU, logical save/menu/fresh lifecycle runs while Snow
remains selected; parked grip policy is checked after exit.

Weather selection is gradual `Weather.set(kind,false)`: cloud precedes Rain,
wetness accumulates over40s and snow cover over90s. The observer waits for
actual Conditions thresholds rather than assuming an instant kind change.
It does not select Clear and pretend that old wetness/cover vanished; Source
drying/melting and kind-only save/load settling remain unchanged. The shared
helper/precipitation implementation is required for this optional flag; absent
menu or consumer readiness is an honest refusal. This prepares a practical
Root scenario, not a lane live handling/visual acceptance claim.

The subsequent combined Root run on frozen `eccde8a5` / Rust source `c92472d5`
passes `1796181458359-35104`: real Rain/Snow accumulation and progressively
reduced four-wheel grip, actual mapped-bin damage/event, retained physics across
GPU recovery and logical Source menu/fresh lifecycles. See [weather acceptance](rust-native-weather.md#combined-native-acceptance-2-december)
and [prop acceptance](rust-native-rapier-r2-props.md#combined-native-acceptance-2-december).
Recovery/fresh pictures still have exposure preparing, and event delivery is
`no_device`; ready restored precipitation and audible output are not claimed.
This extends the first-Hatch opt-in acceptance, not default or complete R2.

For subsequent muted correctness batches, `--fast-control-batch=6` reuses the
ordinary route's bounded cruise sampler. Native physics remains fixed1/60s;
eligible straight cruise holds input for at most0.1s, with single-step sharp
turns, endpoint approaches, bin contact/retreat and interactions. The default
remains1. The receipt records the chosen limit and count histogram; trajectories
are intentionally not identical. Proxy-contact samples are only the last step
of each command and do not qualify unobserved legacy impacts. Existing genuine
native readiness holds remain authoritative. Parser/controller/readiness checks
pass; measured throughput belongs to the next combined candidate, not this edit.
