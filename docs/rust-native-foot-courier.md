# Pedestrian Courier connection

This slice connects the Source `src/footCourier.ts::courierWalk` and
`src/missions.ts::handParcel` branch of the existing Courier job. It adds no
movement controller or new job family. The native application still uses
Physical as its only selectable handling mode.

The first prerequisite, `sop_core::foot_courier::plan`, accepts the actual
`WalkGraph`, the complete ordered `near(me,30)` query, the real walker point,
and required fallible access/name/RNG providers. Edge identity is deduplicated
before stable nearest sorting; foreign and retired query edges are refused.
It preserves Source ground-edge filtering, start access, contact side order and
three standing-room tests, adjacency order and preference for footpaths, four
attempts, 64-edge loop guard and Source RNG consumption. Output retains actual
sender/recipient names, points and travelled delivery distance. The randomized
85–140m value is a minimum interval, not an upper bound on the returned distance;
the actual subsequent valid contact determines pay and deadline.

The operation reserves 2MiB temporary scratch and the bounded complete output
on the same graph memory budget. It caps the complete near query and adjacency
scratch at 16,384 entries, names at 4KiB each and work at 100,000 visits. Whole
input refusal never truncates the Source choices. A required native preflight
checks genuine owned local coverage before Source access or RNG; its radius is
Source 200m contact travel +30m start projection plus actual graph-side offset
and standing room. This is a readiness check, not a geometry substitute. A
fully evaluated null result is distinct from missing coverage and allows the
Source classic recipe fallback. A complete query with no eligible start needs
neither World access nor RNG.

Native connection remains pending: same-Crowd protected capacity and real
sender/recipient construction, retained `courierLook`, exact stationary Flee
intent, ordinary E handoff before bag/car interaction, shared parcel overlay,
recipe-specific one-line briefing, and sealed mission receipts. The existing
classic Courier remains unchanged by the planner prerequisite. Actual native
admission must not be enabled merely because this helper compiles.

Core also provides `crowd::courier_look` over the five actual pre-constructor
randomLook samples, and `Crowd::source_hand_parcel_hold` for the exact Source
stationary/facing Flee intent. The latter restores the contact x/y every tick,
including drift below the Taxi waiting helper's three-metre threshold. Release
uses the existing `source_passenger_release`: time zero, same actor/lease, no
retirement or resurrection of a Down person. These are shared actor operations;
native reservations, presentation admission and E wiring remain required.

The shared Courier scheduler retains the non-Clone walking receipt in its
private recipe. `Plan::pedestrian()` distinguishes that recipe from a genuine
classic fallback; existing `from()`/`to()` remain the real two contact spots.
`Plan::briefing()` returns the actual recipe text: one pedestrian line, two for
classic Courier/Taxi. The foot recipe uses Source travelled distance for pay,
120s pickup and `90 + ceil(distance/1.4)` delivery. New `courier_outcome` and
`courier_plan_end` Host seams retain old classic implementations by delegation
while permitting genuine contact failure/cleanup. `HandoffInterrupted` is the
Source Down-contact outcome, not a fictional passenger injury or successful
exchange. Native UI and actor integration are still required before admission.

`native_mission_handoff::NativeMissionHandoff` now owns the bounded actor half.
It reserves two genuine future City leases and Crowd slots after checking the
installed aggregate people-picture capacity, including actual mounted rider
obligations. The ordinary Crowd cap remains eight. A parked pending constructor
keeps its exact request/Look/serial across appearance unavailability and genuine
protected rider ejections. Sender and recipient use the actual Source jacket
colours; no NPC visual seed is claimed.

`availability` is the same pure predicate used by `exchange`: a real non-Down
contact, not already exchanged, actual on-foot eligibility, strict 2.8m reach,
the Source Eye-facing cone, and real NativeKnown foot access. Missing support
is typed Unready. Successful E changes only the shared parcel overlay and
releases the same contact to Flee time zero; the following mission tick returns
Done. The underlying carried bag is retained. The bounded `last_release` receipt
contains the real person ID, state, time and Look. Cancellation completes a real
pending appearance before releasing its source role, never discards/rerolls it.
Only whole-epoch teardown may abandon construction.

The Source 75m distant-contact release leaves its person in Crowd. A later
constructor may reserve only genuinely spare capacity after protected ejections;
otherwise it remains honestly Pending while the mission clock continues. It
does not evict people or lower density. Runtime/Host composition and ordinary E
wiring remain the integration owner's work; these actor APIs alone do not open
pedestrian job admission.

Normal Stop and confirmed give-up first call the pure `preflight_end` while the
original context exists. It checks the exact pending constructor, staging,
native support and pictures without RNG/adoption, allowing temporary refusal
before Core mutates or fuses. Actual `end_step` still owns Source cleanup.

Only after successful real GPU/aggregate admission does the private handoff
owner capture the existing opaque `ModelIdentity`. During GPU-bank absence its
future contacts may use authenticated CPU FigureParts for that same model and
valid actual Look. The certificate is a small identity Arc, not a cloned Model
or GPU owner, and release/reset drops it. Foreign models (even identical source
bytes), foreign parts and invalid Looks refuse. New acceptance and ordinary
Taxi/general person admission remain strict; no manually supplied readiness
flag opens this path. This avoids turning accepted-job GPU recovery into an
artificial pending-appearance timeout/cleanup fault.

The intended ordinary check uses a genuine same-map foot save, Eye view,
J/accept/one-line briefing, actual walking directions to the sender, E pickup,
the real connected neighbourhood walk and recipient E. It then verifies the
existing Source Courier reward/reputation/save path, cancellation, pause and
GPU recovery. The integration owner performs the game/device run; no visual,
performance, stage or release qualification follows from the CPU helper checks.

`native_foot_courier::plan` is the synchronous native planning handoff: the
actual Navigation, Coverage, Ground, Game and shared RNG are borrowed for one
call. It obtains the complete Source near(30) once and pins that graph revision.
Only plan creation constructs StreetNames from actual drive raw objects followed
by walk raw objects; unnamed contacts use the real names.at(x,y,35), including
genuine None. Updates and HUD proximity never rebuild that index or scan graphs.
All name/query/planner storage contends with the same 128MiB GraphBudget.
The native name snapshot limits build work to 20M and each query to 2M;
planner and native clearance each retain their existing 100k work caps.

Before Source RNG, the planner checks real native World readiness across its
conservative contact rectangle and complete metadata coverage including the 35m
name radius. The rectangle must fit the current actor's adjacent tile envelope;
this adds no far terrain demand. Missing owners are Unready, not classic fallback.
Only a fully evaluated null recipe permits that fallback. Unexpected missing
support after actual random draws is a partial-effect Invalid error, avoiding a
silent retry/reroll. These are NativeKnown support/collision checks, not a claim
of complete Source effective-ground/fence/country parity.

## Connected runtime

Main now uses the full foot-aware host in all three mission update/action paths,
including the before-contact hook and CPU fallback. A single shared frame also
handles ordinary E before bag/car selection. Only a genuinely eligible contact
consumes E; it changes the same parcel overlay, releases the same actor and
publishes/acknowledges its own sealed receipt. It never copies the preceding
Core event batch or pays directly. The next ordinary mission tick advances.

The actual availability result drives HUD prompts and diagnostic status. Scene
stop includes retained cleanup ownership even when the scheduler is idle.
Normal Stop and confirmed give-up preflight a pending constructor before Core
mutation; actual end still owns release. Private model-identity admission lets
accepted contacts use authenticated CPU pictures across GPU absence while new
admission keeps its real renderer/capacity checks. Save import and scope changes
retain the existing progress/standing receipt owner and clear obsolete witnesses.

Planning preparation now ends before its first RNG draw, during Core's pre-key
family seam. The per-call snapshot retains the actual start, name index and
budget leases once. Missing data therefore refuses before definition-turn
mutation; a completed null still permits the Source classic fallback. A focused
assembled regression proves repeated missing graph requests consume no RNG,
leave Core unfaulted and do not manufacture E receipts; later genuine requests
remain usable. Existing classic Courier and Taxi receipt regressions, strict
native all-target Clippy and shared App/Render Wasm checks pass. The release
build and first live sender/recipient exchange were pending at that CPU checkpoint.
The later frozen `601f468f` now passes the actual sender/recipient E route and
exact174 Kč reward, Source F5/menu/fresh reload, GPU recovery and ordinary R
without replay. See the [bounded live receipt](rust-native-foot-courier-observer.md#first-connected-lifecycle-1-december)
for reviewed appearance, acceleration and remaining acceptance limits.

The current custom Physical solver remains the interim baseline under the new
Rapier R1/R2 decision. This gameplay/ownership integration adds no replacement
rigid-body solver and claims no new physics, audio or performance acceptance.

For native ordinary J, call `prepare` from Core's existing pre-key family
preflight and retain its non-Clone `Prepared` only within that synchronous key
call. It pins the actual graph/support owners, name index and bounded candidate,
scratch/output charges. This performs the deterministic Source prefix through
actual start access without any RNG capability. A second family check reuses
the same value; `courier_walk` consumes it with `Prepared::plan(shared_rng)` after
Core's definition turn selection. Missing inputs therefore refuse before Core
changes its turn or faults. No name index/query is rebuilt at consumption and
no recipe is selected twice. Drop cancels preparation and releases its charges;
a genuine null remains distinct from Unready. The old complete `plan` function
is retained as a convenience wrapper with unchanged Source call order.
