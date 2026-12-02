# Local Rapier responder and bus interoperability

This native R2 slice connects the existing one-star police/officer/arrest and
Inspector owners to the same physics world as Original, the actual owned vehicle,
nearby admitted road vehicles and loose props. The ordinary integration scenarios
are the existing police patrol/crime/arrest/cell route and scheduled Bus/Minibus
boarding, travel, inspection and alighting route, now with `--rapier-r2` on their
existing observers. Physical remains the only handling choice. Root owns the
combined build and actual native acceptance; this document does not claim that
the pending combined runtime checks have passed.

## Actual owners and phases

Traffic patrols remain in their real road roster. Separately leased chase cars
are appended once, with full CityActorId identities, actual Source profiles,
support, pose and velocity. They remain explicit kinematic legacy participants;
existing NormalRelay/HitCop/Wreck consumers deliver their real gameplay effects.
No additional impulse or new driving authority is installed for them or buses.
Officers use a bounded box from their current actual Rocketbox evaluator palette
and real actor placement. Inspector uses the existing Source Figure envelope.
These people have zero-mass kinematic proxies, not invented rigid person mass.

Officer bounds reuse the installed source/controller pair, exact skin weights,
mesh correction and palette. A repeated palette reuses its retained bounds.
Work is limited to eight actual officers and 16,384 source vertices per officer;
the current actual uniform has 2,285 vertices. Status records per-owner scans and
vertices. No second animation evaluator, game clock or visual RNG is advanced.

Full-ID officer/Inspector retirement witnesses survive the real Source retirement
until the post-person effect phase. Each strongest solved person receipt is
consumed once, using existing knock, crash, crime and free-grid correction
consumers. Finite R2 vehicles are excluded from the duplicate legacy person scan.

An actual opaque OriginalRetired/City retirement notice removes that exact
chassis/proxy once and cancels only its matching queued effects. The same Scene
continues stepping props, riders, actual owned vehicles and Walker after arrest
confiscation. Logical Game.car storage is never admitted as a physical actor.
An omitted Original at cold startup likewise creates no chassis. With no actual
vehicle, genuine Walker support supplies the physics preparation anchor and pins;
sleeping props and other retained bodies keep their support leases.

R2 admission runs after the real Source arrest prefix. If new destination/support
data causes an IO hold, a retained epoch/dt/control prefix prevents replaying the
already-consumed recovery/arrest timers, money, RNG or actions. Retries resume only
the existing arrival readiness operation. Game and Scene retain the same pending
fixed-step credit. Scene reset clears it; pause/GPU recovery preserves CPU owners.

Bus time scaling uses a fractional scheduling remainder to emit exact 1/60s
Game/Scene substeps. The existing TransitFrame retains the unfinished substep.
Wallet, PID and other real-frame consumers keep their original once-only,
unscaled real_dt. Pause and Scene replacement discard only scheduling debt.

## Bounded local reservation

This is a local playable envelope. It is not full shared-1,024-lease city parity.
The named Source-derived bounds are 32 road peers, 16 separate chase cars, eight
civilian people, eight officers, one Inspector and one Walker: 66 actor slots.
Original and the actual owned city body are separate, giving 68 possible bodies
and 2,278 pair records. An owned city body is excluded from peers, and a patrol
transferred to police ownership is not counted twice. Full IDs cannot appear in
two actor roles. Overflow is an explicit refusal, never silent truncation.

Both full contact tables remain charged. The named 192-byte host-record ceiling
is compile-time checked against production Option<ExternalContact>; its measured
size is 168 bytes. Both host tables are cold heap-backed and the live producer
streams into a bounded transactional scratch table, preserving pair order and
avoiding a new 328 KiB fixed stack temporary.

The final production layout, measured by optimized constant LLVM IR without
linking or running the game, is:

| Record | Bytes |
| --- | ---: |
| Complete known local R2 records | 1,856,553 |
| R2 inline / Scene inline | 97,680 / 10,048 |
| Fixed solved-contact heap bank | 382,704 |
| Inputs / proxy inline | 16,920 / 17,976 |
| Officer skin cache, each | 5,216 |
| External-person witness, each | 136 |
| Trunk records | 5,368 |

Praha's actual 139×105 pin map plus the existing conservative 64 KiB + 128 KiB
Home/host reservation is 211,203 bytes. Combined with known R2 records it is
2,067,756 bytes, leaving 29,396 bytes inside the existing 2 MiB owner partition.
The aggregate is checked before admission and exposed in status. The conservative
Scene-owned upper bound with current configured capacities, all collider handles
and trunk records is 1,901,468 bytes. Primitive shape reservation is 8,704 bytes.
The 94 MiB shapes / 96 MiB Scene / 768 MiB cache partition is unchanged.

The named footprint-input envelope is 103; distinct tile pins retain their
existing configured Scene limit (currently nine) and hard maximum of 64. No
renderer visibility or awake-only filter releases support needed by parked or
sleeping bodies. Global density, full city-union admission and representation
reduction remain required/open; rail collision banks are also still required.
Higher-star native police and the other existing explicit native police limits
are unchanged. No performance gain or broad platform/audio qualification is
claimed.

## Focused checks and integration handoff

Lane checks: opt-in Main and affected physics, police and motion carrier metadata
+ Clippy with warnings denied passed against immutable warm dependencies, without
Cargo, linking or GPU use. The cached dependency graph already has Root's Funicular
command and PreparedTile shell fields; the diagnostic temporarily adapted that
unrelated exhaustive arm and those inactive navigation fixture fields, then
restored exact source bytes. Actual test execution remains pending the shared batch. Police and bus
observer self-tests passed without launching a game. Whitespace checks passed.
The broad R2 self-test could not finish in this isolated worktree because its
ignored Praha data/index fixture is only present in the integration checkout;
its bounded R1 contract portion passed before the missing-file refusal. The
affected historical/local owned-Van observer self-test passed separately.

The existing genuine-home owned-vehicle case now checks actual chassis retirement,
same-world continuation with the same leased body, once-only retirement, unchanged
inert storage and cold no-Original admission. The existing contact-relay case now
also refuses duplicate streamed pairs without publishing partial state. Existing
Source arrest, ownership, police/person, Inspector and bus regressions remain the
affected runtime checks; no new standalone lifecycle corpus was added.

Use the existing `scripts/rust-police-smoke.mjs` and
`scripts/rust-bus-passenger-smoke.mjs` commands with their real frozen binary,
near-traffic cache, actual bus cache and unchanged Source seed; append
`--rapier-r2`. The observers preserve preparing captures and allow at most three
explicit-ready capture attempts; final owner/readiness checks remain strict.
They record the actual local scope, aggregate budget, original presence, support
anchor and external-person witnesses.

Root must retain its already-integrated Funicular changes: suppress_foot in the
Inspector policy, real passenger contact credential, and funicular_frame_steps
immediately before this R2 scheduling adapter. The Main retirement/effect/prefix
hooks are the proposed narrow integration patch. No frozen failed receipt,
existing worktree, Source save schema or prior accepted evidence is relabelled.
