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
actual Prague route are root-owned follow-through; full source population,
effective world colliders and car/person capsule contacts remain named gaps.
