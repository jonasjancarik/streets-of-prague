# Entry after an actual traffic contact release

Active traffic remains occupied. Source `main.ts:1556–1621` finds the actual traffic
agent and retains its implicit driver through GetIn before spawning the evicted
person, DriverExit and crime effects. Native does not implement that four-wheel
eviction flow. Ordinary E on an active AI car therefore still refuses `Occupied`.

A completed source body-contact release is different. In the high-closing branches
of `main.ts:2790` and `main.ts:2857`, the source releases the agent, sets that same
Car to loose and appends it to the loose list. `throwRider` immediately returns for
four-wheel cars (`main.ts:1661`). CarPool no longer draws their implicit driver
(`car.ts:3074`), and subsequent E computes `driver = !!agent` as false. This is the
source game's ordinary loose-car policy, not a new person evacuation or theft rule.
The audited main/car/getin/traffic files match source pin `aeab7ce`.

## Checked same-body path

`Traffic::detach_after_body_contact(id)` moves the real agent's existing body and
lease, like ordinary detach. Only the currently supported Sedan/default base-Van
profiles, with no rider/courier/door transition, receive private **pending** contact
provenance. Pending does not authorize entry. Generic `detach`, retirement and
manual transfers keep Unknown; two-wheel and other profile behavior is unchanged.

NativeTraffic's existing `take_for_shunt` delegates this checked source release.
NativeMotion seals `CityVehicle::complete_source_contact_release()` only at the end
of a successful active or standing pair, after actual resolution, source smash,
events and real pose preparation. The zero-hit centre-release branch also retains
its genuine pose before sealing. A failure before that point leaves pending proof
unusable; existing latched Motion failure prevents retry or continued gameplay.
Completion is once-only and never changes the Car, creates an actor or allocates
another identity. Proof follows the same non-Clone lease through parts/join, coast,
holds, entry cancellation, seating and return.

No Main/Bridge call signature changes are needed. Root keeps its existing order:
Game tick → guarded loose advance → actual traffic snapshot/controller → crowd →
active/standing body contacts → actual pose refresh. Ordinary E then uses the same
nearest-body selection, private vacancy check, real cabin readiness callback,
reserved return destination and shared Game/GetIn approach as player-left cars.
No fake parked actor, force-vacancy command, driver removal, new controller, crime
substitute or source/catalog edit is supplied.

## Readiness and bounded checks

Vacancy does not imply a usable undamaged body. Existing actual support, profile,
near/far body, cabin and SELF readiness remain required. Root's nonempty-blows
deformation refusal stays in force; damage is never deleted to make entry pass.
An actual contact can therefore release a driverless body that is still unavailable
for native entry. Other vehicle classes, active-agent carjacking, natural parking
generation and passenger/responders remain separate gates.

The new work is an existing enum state and fixed checks on an actual detach/pair
completion. It adds no per-frame world/graph scan, buffers, RNG, queries or IDs.
An exceptional centre-release with zero pair hit may prepare the same bounded real
car transform that post-contact extraction needs; ordinary positive-hit paths
reuse the pose they already prepared. Existing body/event/loose caps and reservations
are unchanged.

Focused CPU checks use the existing actual source traffic constructor fixture and
the real NativeTraffic/NativeMotionBridge. A supported base Van is first refused
while still an agent, then receives one source-certified proof after an actual
oblique contact without generated dent blows. The original car brakes with normal
Physical inputs while the Van coasts. An unavailable cabin callback refuses before
reservation; the owner-only fixture then checks ordinary E approach/cancel returns
the same ID and proof with the slot released. A separate real standing pass checks
the same completion. Generic detach, pending/repeated completion, other classes and
two-wheel behavior are covered without a new corpus. CPU foot positioning is a
geometry fixture, not a live gameplay qualification or asset-readiness capability.

Root's observable acceptance is ordinary driving into a naturally selected supported
traffic car, coasting/stopping, timed exit, walking to that actual body and E to
approach/enter or cancel/remount it. The same ID must leave Traffic exactly once,
remain in loose/controlled ownership exactly once and survive pause/GPU recovery.
Use the real no-blows/cabin gates; report a damaged or unsupported candidate rather
than rerolling, spawning or clearing its state. This lane performs no GPU run.

For the HTTP observer, `traffic.state.profiles` is a status-only snapshot of actual
agents: `{id,class,body_style,variant:{id,name}|null,supported_player_four_wheel}`.
It is bounded by the existing 1,024-agent limit and never serializes full Cars.
Support means exact profile support, not vacancy or render readiness. Join to poses
and `held_actors` using the full ID including generation. Held actors must remain
kinematic until their real terrain footprint is ready. Observe the actual source
variant ID, not an engine-name suffix; the catalogue's `Schade|Tavo Wide|1.6 D`, for
example, genuinely uses source ID `sedan`.

An ordinary-control intercept should retain one real target ID, approach on the
actual connected road, and align behind its observed heading. Use its live velocity
to aim for modest relative closing (roughly 4–5 m/s), with an oblique lateral contact
where the actual drivable width permits it. Centre closing and deepest-circle normal
closing differ; the latter can remain below dent generation without altering damage.
That is a scenario possibility, not guaranteed clearance or a new collision rule.
Step feedback individually near actors so the release event is observed in its real
frame. Stop/report on unavailable support, unsupported profile, retired target,
wrong contact or generated blows instead of injecting, rerolling or changing state.

## Ordinary-input smoke attempt

After building the current qualified release, Root runs this under the shared game
lock with no other GPU check active:

```powershell
node scripts/rust-contact-entry-smoke.mjs `
  --seed-profile=docs/evidence/rust-traffic-smoke/1796071307065-18068/profile `
  --near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin `
  --facade-cache=.codex-attachments/cache/facade-route
```

The seed's `hand:1` bytes are validated by the actual source save validator and
copied unchanged into a new evidence profile. No car, clock, radio, heading or other
field is patched. Public map/assets/cache inputs remain read-only. The first
supported actual Sedan in the initial profile/pose snapshot is selected once and
pinned by full ID; the optional `--target=slot:generation` selects an explicit
existing actor instead. Neither mode replaces a retired/unavailable actor or
rerolls a population. Actor IDs can differ between a foot seed and an owned-car
seed because the latter already allocated a City slot.

The smoke uses fixed 1/60 s simulation steps, muted audio and 5 Hz preview rendering.
It walks to and enters the real original Hatch, makes the proven ordinary three-point
turn, and follows connected directed paths from actual local drive JSON through the
original `DriveGraph`, lane offsets and junction helpers. It does not use the
approximate offline-city collision raster. A bounded harness route search is test
navigation, not a claim about source satnav cost/tie policy. Before a near parallel
glance, the declared actual road width/lane offset and source Sedan width must fit
both body footprints. Otherwise it follows behind until space exists or times out.

Driving feedback is single-step so actual release events cannot disappear inside
an idle batch. After a genuine release, it checks the actual private vacancy and
native dent snapshot, brakes/coasts through real updates, exits normally, walks to
the actual authored door, and exercises ordinary E approach/cancel/re-entry with
the same lease. It captures TPV, actual pedestrian Eye and overhead, then checks
pause and GPU recreation preserve the controlled ID. Shutdown's actual captured
save must still pass the source validator with the same class/variant. No station
is assigned or assumed; the source radio state remains whatever that actual body
owns.

The attempt is bounded by map/edge/point/route, 300 s wall-clock, step, evidence and
4 MiB child-log limits. Only its confirmed dynamically-port-owned child receives
commands; cleanup targets only that child and observes pipe closure. Evidence
records input/binary/source/harness hashes, actual arguments/PID, selected profile,
event/owner snapshots, captures and failure. Wrong contact, generated dents,
missing support/cabin readiness, target retirement, a narrow/unreachable route or
failed cleanup is a failed attempt with retained receipts, never a weakened gate.
`node scripts/rust-contact-entry-smoke.mjs --self-test` only checks bounded observer
identity/dent refusal; it launches no game and is not live acceptance.
