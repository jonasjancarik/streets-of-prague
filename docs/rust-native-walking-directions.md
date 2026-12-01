# Native walking directions for real mission approaches

`native_mission_walk::query(&Navigation, &Coverage, &impl Ground, &Game, goal)`
is a synchronous read-only command adapter around the existing Core
`WalkingSearch` (`src/walkingDirections.ts`). It changes no actor, boarding,
support, mission timer, RNG, stream demand or game clock. Root installs the
application/HTTP command separately; normal walking controls remain the only
movement path.

`goal` is the actual Core `WalkSpot {x, y, level: Option<i32>}`. `None` preserves
the Source omitted/undefined level; it does not guess ground 0 or borrow a car
level 40 m away. The classic mission Spot supplies no level. Start coordinates
come from the actual walker, with `Some(game.walker_support.level)` and finite
retained support height required. Missing data refuses; it never creates 0 m
support. Driving, active boarding and ledge flight are unavailable query phases.
`Support.grounded == false` is a normal native foot state and is not rejected.
Pass the actual raw `GroundView`, not a guessed-level wrapper.

## Reply and identity

The tagged reply states are `ready`, `missing` (actual graph TileId), `unready`
(actual world/support/actor), `outside`, `no_route` and `error` (typed kind/reason).
Missing provider data cannot become an empty graph, clear corridor or authoritative
no-route result. Navigation receipt/revision ownership is unchanged. The tiny
`Near::walk_shared()` accessor borrows the same real Arc edges in source receipt
order; no duplicate graph or fabricated edge owner is built.

Ready returns `profile: native_known_foot`, actual `from`/unchanged `goal`,
`revision`, `start_access: true`, `start_gap`, `world_queries`, and the genuine
Core `points`, `stations`, `turns`, `length`, `streets`, `reached`, `nearest_path`
and endpoint-to-goal `gap`. Source follow begins at its projected path hit and
can omit a zero-length first leg. The adapter therefore separately certifies
the actual walker-to-**actual first emitted point** connector through the same
native access test. A consumer may follow that proven connector with normal
controls; it must not make up a different point or road-to-path shortcut.

`reached` and `nearest_path` keep Source meanings: a blocked pin can be reached
via its nearest path without walking through its wall. The mission's unchanged
12 m goTo radius remains the completion authority. A final foot approach is not
permission to drive through a pedestrian area.

## Access profile and limits

Source candidate windows are 30 m at start and 20 m at goal. The bounded access
callback samples short connectors every 0.4 m, checks actual level heights with
the Source 0.75 m adjacent-height limit and 0.25 m shoulder checks, plus the same
five-point ±0.3 m foot clearance currently used by native Game. Every sampled
coordinate must belong to real map coverage and a ready native World. Missing
world support is Unready; a known missing deck or blocked cell is not declared
clear. Full Source fences and other NativeKnown world gaps remain explicit.

This profile certifies the short off-graph connectors, not every dynamic actor
or every future world tile along the graph polyline. The Source graph supplies
the path; live collision/support and streaming remain authoritative while the
player walks it. All returned points are finite and inside actual map coverage.

There are at most 16,384 candidate references per callback, 8,192 output points,
1,024 route legs, 4,096 turn records, 256 KiB turn names and 2 MiB serialized reply.
Actual world ready/height/cell calls are capped at 131,072. Short access segments
cap at 64 m; the actual start connector is capped at the 30 m Source window.
Existing Core search iterations and memory bounds remain in force. At most 256
resumes use a real monotonic
CPU scheduling clock; this is not a second gameplay clock or skipped physics.

The existing 128 MiB GraphBudget also owns a conservative 794,624 B query reservation
for tile/candidate buffers, plus Core's search/output reservation. A Ready reply
keeps its actual `WalkingWay` allocation until serialization/drop. Refusal and
drop return temporary charges; no graph/input/World receipt is retained or
retired by the query. Status is serialized only on explicit command/capture.

## Focused CPU evidence

The reported Anděl road endpoint `(-4498.67660754,1326.74400398)` and unchanged
goal `(-4496.9603449,1366.5748773)` were checked against actual installed Praha
tile 51_57, prepared by the normal `TileBytes.build` CPU path and its own graph
receipt. The real walking graph returns a 205.8492579 m detour through 11 streets
via Nádražní, with a certified 8.7968785 m first connector and 0.1411274 m final gap.
It is not a 40 m invented straight line. CPU geometry is not GPU/playable readiness;
live ordinary exit/walk/deadline validation belongs to the application lane.

Focused cases also check actual support level 1, normal grounded-false support,
missing graph vs missing support vs blocked goal, outside points, unchanged Game
and graph revision, shared-budget refusal and output lease retirement.

## Application connection

The opt-in native command is `walk_route {x,y}`. Main derives the start from the
actual on-foot Game and GroundView, leaves the classic unqualified goal level
omitted (`None`), serializes the checked reply and adds ordinary status. Driving,
boarding, flight and load/quit transitions cannot masquerade as an on-foot query.
This command performs no I/O, movement or gameplay-clock/RNG update.

The existing bounded metadata-interest service now follows the actual walker
as well as the occupied car while a real mission target exists. This keeps the
same graphs, budget and cancellation owner; no far terrain is demanded merely
to obtain walking directions. The assembled native checks and shared Wasm
compilation pass. Actual ordinary exit, pedestrian delivery and remount remain
live-scenario gates, not consequences of the CPU route proof.
