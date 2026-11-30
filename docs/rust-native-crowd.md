# Ordinary native walking cohort

`sop-core::crowd` ports ordinary `Crowd.add`, `sides`, `lane`, `spot`,
`place`, `follow`, `avoid`, `turn`, nearest-segment rejoining and the
walk/flee/rejoin update from `src/people.ts`. It uses `WalkGraph`, the source
`Anim` state and shared non-Clone `CityIds` leases; it does not reuse `Walker`.

The initial native profile is one explicitly placed civilian; an explicit
preview limit may allow up to eight. This is not full source population/density
qualification. The first retained candidate has source group 1/person 0,
choice 9 (`m013`, `male-adult-07`). Its five constructor locomotion draws and
five wardrobe draws occur once. A missing actual model or Look keeps this
candidate without rerolling or allocating another identity. Readiness must
identify this actual candidate; the independently qualified controller test
rig is not a fallback model.

`AvatarController::new_civilian` / `PreparedAvatar::civilian_controller`
preserve the source non-SELF speed smoothing and omit player-specific gaze,
footing and stride-yaw corrections. The existing player constructor keeps its
source behavior. Each stable city actor owns an independent controller; its
appearance ordinal and GPU slot are separate from the actor's generation.

## Host order and query ownership

The source host first freezes traffic obstacle membership/positions, including
the **pre-Crowd** people; then Traffic advances, then Crowd reads frozen car
circles with **live** car velocities. Ordinary traffic is not a flee threat.
Player cars and eligible loose cars are. Existing car/body passes follow Crowd;
the source car/person capsule leap/push pass is a subsequent integration slice.
`traffic_people` implements `state != walk || edge.side == 0`; a future actual
pavement-driver producer must supply the separate `pavementNear` extension.

The core `Environment` requires collision, fences, optional carriageway and
ordered obstacle callbacks. Missing required data is an error. `road=None`
means the source's optional callback is absent, not missing data masquerading
as a clear road. Actual source comparisons use a certified empty fence
registry. NativeKnown uses the current native game's actual collision policy;
it does not certify source `land.cells`, complete fences, pavement driving or
all effective source colliders. Source footfall/scatter, tours/hold, transit,
driver ejection, injury/down, umbrellas and responder producers remain absent.

The native adapter owns support/height readiness and must hold each unavailable
person individually, retaining the exact lease, support and pose. The `ready`
callback skips that person's logical and animation clocks; it must not freeze
ready neighbors or the foreground game. `seen` preserves source offscreen
animation freezing. An Eye player input is only supplied when the actual
first-person gait producer is active; it is not supplied for ordinary TPV.

## Bounds and failure

Defaults: 1 person, at most 8 explicitly; 8,192 indexed edges, 65,536 segments,
4,096 stations/edge, 16 MiB side-cache envelope and 100,000 query/neighbor/RNG
work units per call. These are explicit refusal boundaries, not geometry or
population cuts. The source 48-span algorithm and 4,096 bucket table are
preserved. Fixed people links and retained turn scratch avoid per-step list
allocations. Side caches allocate only when sampled/refreshed; graph-index
reconstruction is a residency-change operation, never a frame scan.

GraphBudget reserves conservative logical container/Arc/scratch storage,
including replacement-index and side-cache staging overlap. This is not an RSS
or allocator-overhead measurement. Graph edge allocations stay charged until
actual Arc destruction; retired actors retain their edges and reverse at a
retired dead end. `sync_graph` is the native complete-residency refresh; exact
source receipt-specific cache invalidation remains an effective-world adapter
concern. A retained graph anchor rejects foreign graph substitution.

Before callbacks, invalid frame/input/limits refuse without movement. An
unexpected callback/resource failure after execution begins latches a fatal
cause: no later callback or retry on that owner, no silent clear sample or RNG
rollback. Earlier source-ordered people may already have advanced; the failing
person's candidate state is not published. Owner replacement is deliberate.
Dropping a pending candidate, actor, index or entire cohort releases its real
storage and identity; it never releases somebody else's graph receipt.

## Checks

`node scripts/rust-reference-crowd.mjs` executes the actual source controller,
real WalkGraph and Anim with only figure instance writes omitted. Seven focused
traces cover 1,860 steps: corners/junctions, parked-to-moving car references,
walls/thin obstacles/stuck paths, meeting people, threat/jump/flee/rejoin,
carriageway side sampling, and real Újezd 2_1 graph data. Rust compares every
logical/animation field and per-step RNG consumption (1e-8 numeric tolerance).
These controller checks are not native-world or full population readiness.
Focused ownership tests cover retained asset waits, independent per-person
holds/resume, source-edge retirement, accounting cleanup and fatal query errors.

## Native application wiring

`NativeCrowd` is an additive CPU child; main owns its lifecycle alongside
NativeTraffic and NativeMotion, keeping all three through device recovery.
Create it with the SAME host `CityIds` and `nav.walk`, limit 1. On graph revision
changes call `sync_graph`. `prepare_first` uses actual nearest-segment lookup
around the requested player-area coordinate; `pending()` exposes the exact
appearance/position for streaming and authored asset preparation. `admit` waits
for both that actual asset callback and the actual ready support footprint.
Main retains `PreparedAvatar::civilian_controller` keyed by the admitted ID;
the renderer receives its existing actual `AvatarDrawPacket`, never an FG rig
substitution. `poses()` provides the unscaled source transform and animation.

Per fixed step: Game tick → guarded loose advance →
`crowd.prepare_frame(ground)` →
`bridge.step_traffic_with_people(..., crowd.pre_traffic(), ...)` →
`crowd.update(..., traffic_receipt.updated, ...)` → existing body passes →
bridge's one post-contact car-pose extraction. `prepare_frame` updates individual
terrain holds BEFORE the frozen person hash. Person circles retain actual
source `vx/vy` (walk has zero, flee/rejoin can be nonzero); NativeKnown held
snapshots explicitly use zero. They have kind Person and no CarKey/body alias.
The native hook refuses duplicate person/car identities and combined slot
overflow. The existing no-people Traffic/bridge APIs keep their behavior.

Crowd's car query visits raw frozen moving/resting circles in source order, with
a retained full-generation ID velocity table populated from actual Traffic and
loose owners after the traffic controller. It neither clones Cars nor performs
a whole-agent scan per circle. The foreground driven car stays source kind
Player, so Crowd avoid ignores it and the separate threat logic handles it.
`update` refuses sequence replay; false receipt/pause advances no person clock
or RNG. A ready neighbor proceeds when another person is held. The bounded
native path-import test executes real Traffic, Crowd and bridge owners and
checks genuine pedestrian braking, hold/resume, IDs, pause and phase integrity.

No GPU check is claimed by this CPU slice. Main/renderer registration and the
actual Prague route are root-owned follow-through; full source population and
effective world colliders remain named gaps.

## Source car/person pass

`sop-core::person_contact::Capsule` reads the actual tagged Car's dimensions,
radius, mass and cabin/roof values. It implements the source strict 4 m box,
3 m deck separation, rounded-box closest point, 1e-6 normal fallback and
`Car.topAt` roof/bonnet/boot profile. No model raycast or alternative car
controller is introduced. Cars and their leases are read-only throughout.

`NativePersonContacts` runs after **both** car/body passes. It captures current
car fields once in a full-generation keyed table; each person's candidate keys
are collected once from the existing frozen moving/resting hash, in source
order. Each next candidate tests the person's current, possibly pushed position.
The source 120 m civilian filter remains. Held bodies keep their genuine stored
geometry/support and zero actual velocities; held civilians retain their pose
and lease and do not consume leap RNG.

Civilian contacts leap at speed >3 only for non-Traffic cars, then push to the
outline only where the actual native raw cell is free. The leap changes state,
velocity and animation; its height updates on the next Crowd animation step.
It never invents a civilian injury, car damage, crash sound or crime event.

The player follows the source stationary-car scramble, top profile and perch
rise/drop, carried position/yaw, >8 m/s throw-off, and fast impact knockdown.
An ordinary fast hit calls Walker.knock then records, in order,
`PlayerHurt { points: speed*2.5 }`, `Shake { amount: .6 }`, and
`PersonCrash { car, point, speed, mass }`. A carry throw-off records only shake
after knock. Ordinary push/leap/carry writes are separately typed diagnostic
`Mutation` records, not invented source event-bus messages. Root consumes the
actual ordered effects through existing recovery/audio before final
pose/camera/fire work. Landing outcomes are not repurposed. Knock has already
set down>0, preventing a second hurt in the remaining car loop; there is no
further RNG in this pass, so the ordered same-step recovery handoff preserves
the supported on-foot wasted/knock result.

Main uses `crowd.update_before_contacts` (same arguments as `update`) to defer
its render extraction; after body passes call
`contacts.step(&mut crowd, &mut game, &traffic, &motion, ground, dt,
traffic_receipt.updated, rng)`, consume effects, then `crowd.refresh(ground)`
and the ordinary final car/player extraction. `PlayOptions.external_person_contacts`
defaults false and leaves old Game fixtures unchanged. Only when this actual
native path is initialized does main set it true, removing the old foreground
car rectangle from Walker.update so the source capsule/perch pass can own it.
The world/body stencil is retained. Pause/false receipts do no movement or RNG;
sequence replay is refused. `reset()` is for actual Game replacement, not GPU
recovery. A carried car is referenced by full stable BodyKey plus prior pose;
missing current body data refuses rather than creating a ghost carrier.

Defaults allocate at most 1,025 car/candidate slots and 20,480 cumulative
effect/mutation records, with 100,000 charged query/candidate work units per
step. Scratch arrays and record storage are preallocated; no per-person whole
agent scan, Car clone or per-frame candidate allocation is needed. Mid-pass
resource/provider failures latch, retain their diagnostics and refuse retries;
earlier source mutations may exist, and the failing next write is not applied.
Missing terrain is blocked, never a sampled fabricated floor. Complete source
fences, transit bodies and officer/crew handlers remain explicit NativeKnown
gaps.

`rust-reference-person-contact.mjs` executes verbatim main.ts bump, civilian and
player caller blocks with actual Car.topAt/Crowd.leap/Walker.knock. Thirteen
focused branches include exact speed/deck boundaries, blocked pushes, airborne
and down guards, roof/bonnet/side climbs and a three-step carry/throw episode.
Native CPU checks compare source fields, animation and ordered hurt/crash/shake,
and check held IDs and fatal partial-record failure. These are direct
current-frame callback fixtures; they do not claim the complete source spatial
population or native GPU scene. Default Game, flight and Physical goldens remain
unchanged. Live player injury from a moving car remains a separate encounter.

## Installed native checkpoint, 30 November

`--stream --traffic --crowd` now connects one real nearest-footway civilian to
the running native game. Its actual first appearance is M013/male-adult-07,
with the source Look resolved to a stable outfit without gameplay RNG. It has
its own retained civilian controller and shares the host CityIds allocator
with cars. The actual pre-Crowd people feed Traffic; ordered car/body and person
passes precede the final poses. Loaded saves retire the old cohort while GPU
recovery retains it. This remains an explicit one-person preview, with full
population, source world providers and overhead figure LOD still outstanding.

The owned noon run `docs/evidence/rust-traffic-smoke/1796063133367-7700`
passed movement, pause, three camera modes and actual GPU destruction/recreation.
The same slot 0/generation 1 civilian survived, with its pose/controller frozen
during pause/recovery. The original north-facing street captures placed it
outside the camera; ordinary camera orbit then produced the inspected
`civilian-facing-third.png` and `civilian-facing-eye.png`. The real pedestrian
walks beside the foreground player with its authored textures and skeleton.
The overhead capture also contains it, using the temporary detailed-model path.

The night run `docs/evidence/rust-traffic-smoke/1796063192788-21944` additionally
passed the ordinary parked-hatch route: 23.89 m walked, a Space jump, 1.45 m
maximum perch, retained foreground carrier key 2, then step-off to perch 0 and
no carrier. Health stayed 100. TPV, eye and overhead roof views and the night
civilian were reviewed. Both runs used binary SHA-256
`79b52a20bd3060d5d8f16670c51d4c645469c30d6cfc87cb38c779eab747a0d2`.
The civilian bank retains 263,840 GPU buffer bytes and 38,098,248 texture bytes;
the same 41,933,969-byte prepared CPU avatar is reused on recovery.

The automation is `rust-traffic-smoke.mjs --crowd`, with `--person-check` for
the parked route. These are correctness and visible integration receipts,
not full density, global source RNG, moving-car injury or performance results.
Night local lights/shadows and the surrounding source ground finish remain gaps.
