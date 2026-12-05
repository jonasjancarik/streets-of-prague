# Native Source river boats

`--boats --boat-model-cache=FILE --ferries --ferry-model-cache=FILE` connects the
actual Source boat owner to the native shared world step. The initial data owner
is the already authenticated ferry RiverData Arc. There is no second river parse,
CityVehicle lease, car handling mode or independent physics/movement clock.

The prepared bank contains all four cruises and nine pedal/swan boats, the three
Source moorings, every body/detail/wake page, and the actual baked cruiser crew.
Cruises keep Source fairways, right-hand offsets, lock claims, turns, rise rate,
loading/refill policy and nonboardable semantics. Small boats keep Source bank
reach, height/fence checks, W/S pedalling, A/D turns and reachable-bank E exit.
There is no invented fare, timetable or engine sound. Existing ambience remains.

Boats update immediately after Ferries at the original city phase. Held Contacts,
TramDoors, Brigade/Medical and late Fires retain their existing prefixes. The
actual active boat suppresses walking and its contact proxy, hides the Source
Walker mesh and supplies the same lightweight owner/epoch credential. Inspector
`onFoot=false, inVehicle=true` is distinct from Police `riding=false`.

The camera keeps Source's existing Walker terrain/support reference plus eye
height; the boarding reach's 0.4m reference is not an invented standing floor.
Actual boat transforms, water, terrain, roofs and bridge slabs share the ferry
camera volume predicates. A real first attachment initializes the lens. Semantic
leave/reset clears the association; GPU recovery preserves the CPU owner and
shared clock. Source saves retain current geography and `car:null`; they add no
boat fields and restore through the existing 150m walkable-bank rule.

## Resource ownership

The canonical boat artifact is 3,323,174 bytes. The native worker reserves 8MiB
before fetching it. Its actual raw Vec capacity, decoded geometry, eight times
the 8,254-byte descriptor and a 128KiB coordinator allowance must fit before
decode. Even a full 4MiB raw capacity gives a 7,714,582-byte bound. The raw bytes
are dropped before publication; one monotone permit shrinks to actual prepared,
native and renderer retained capacities. The borrowed MapIndex/RiverData owners
are not duplicated. Source course state reserves its actual Graph memory before
allocating its vectors.

Production layouts are Native State 488 bytes, renderer Ready 312 bytes and
Instance 144 bytes. The actual bank needs 39 instance capacity and 25 material
rows; the packed GPU row is compile-checked at 144 bytes. The exact production
capacity recipe is reused for the CPU preallocation guard and retained report.

All geometry occupies 3,314,856 GPU bytes. The complete resident buffers with
rows are 3,318,456 bytes; resident plus upload is 6,633,312 within the approved
8MiB boat family. Ferry remains 4MiB. Shared atmosphere/noise/texture owners stay
in their existing counters. Aggregate buffer reporting includes boats; this is
not a claim that the entire renderer is globally enforced below 512MiB.

The authentic cruiser has seven collapsed cap triangles in each LOD. Exact zero
normals are accepted only when every incident triangle has exactly zero area;
zero normals on visible triangles still fail. No geometry is removed or replaced.

## Checks and ordinary scenario

Actual source-ground island and wide-bank CPU preflights exercise all three
moored identities, real dry/fence/height-qualified banks, ordinary boarding and
pedalling. The wide bank `[-4011.4125089311196, 1735.1710945044194]` admits all
thirteen Source boats naturally, including four cruises. The initial island
bank excludes cruises through genuine Source cut margins, rather than a native
population cut. Actual pedal/swan Eye and third-person camera consumers pass
against their real prepared models. The complete body/glass/crew/wake shader
passes Naga validation. Core, World, App, Render and Native production strict
metadata checks use coherent dependencies and no game/device invocation.

Root owns device acceptance with:

```text
node scripts/rust-boat-smoke.mjs --binary=FROZEN --near-traffic-cache=FILE --ferry-model-cache=FILE --boat-model-cache=FILE --rapier-r2
```

The observer uses an isolated Source-format Foot clone at the actual wide bank,
the normal Source placement policy, genuine walking directions plus bounded dry
local controls, E, W/S, A/D, all three views, same-owner pause/GPU recovery,
mid-ride F5 and menu/fresh Source restore. It creates no actor or boat poses.
`--self-test` launches no game. Asset paths, hashes, Source seed provenance and
bounded receipts are recorded by the existing observer pattern.

Device appearance, full ordinary lifecycle, crew close views, long cruise courses,
broader river/bridge/lock streaming and performance remain unqualified until
their real integrated checks. The failed isolated-provider and unsuitable-bank
preflights are retained as diagnostics, not relabeled passing results.

The ordinary observer now asks `boat_approach` for the current live moored row
and scene epoch. The read-only query uses installed authentic WalkGraph paths
and the same GroundView/Foot access predicate as WalkingWay, with explicit dry
water checks. Its bounded local connector search creates no graph edge, actor,
boat pose, clock step or RNG draw. It replaces the former fixed bank list.
The returned entry is on the real walking network; existing ordinary walking
directions reach it, then normal controls follow the checked local legs.

The existing 4 MiB navigation scratch bounds all temporary arrays and the reply;
the limits are 60,000 local samples, 8,192 path samples/output points and
2,000,000 charged World queries. Missing support has an explicit residency
request; the current proved corridor stays required through traversal, with at
most 16 real tiles. This requests CPU/render residency, not a physics cook or
another World publisher. Explicit cancellation, retirement/replacement of the
mooring, boarding or semantic scene reset releases the request. GPU recovery
retains its CPU owner. The added 64-byte demand fits the existing charged boat
coordinator allowance and is included in its actual retained size.

The latest captured bank in tile53_61 resolves to an authentic footway with
three points: 26,841 visited samples and 1,381,031 charged queries. The actual
Source World includes its requested terrain/fences/land-use/static-tram and
41 standing trees; the returned legs also pass its 11 real bench receipts.
The one CPU case took 242.8 ms with the query at opt1 and dependency leaves at
opt0. This is a correctness timing diagnostic, not native release performance
qualification. Each live reply exposes `query_wall_ms`; the existing 15-second
server/20-second client deadlines are unchanged, and live event-loop cost still
needs the combined device check.

`--swan-only --seed-slot=auto --seed-profile=DIR` continues from the exact
accepted pedal document without changing geography, season, clock or bytes.
It copies that document into a private manual launch slot, lets Source reset and
place boats naturally, and performs only the swan/save/menu/fresh lifecycle.

## Current-bank Swan continuation

Receipt `1796363069926-25424` completed the pedal controls, views and bank
return, then failed the former observer fixed-bank catalogue before Swan
boarding. Later `1796372712613-21880` reached the live Swan access query but
failed its bounded standing-tree maneuver before boarding. Neither receipt
proves a Swan motion or landing failure. The accepted current-bank query and
ordinary walking consumers remain in use; no mooring coordinates or shore
connectors are inserted.

A separate Source exit discrepancy is corrected in the actual Native E path.
Source `main.ts` assigns the selected dry bank terrain height and level0 before
Walker sync. Source sync calls grid.view and normal TileWorld.track. Native now
seeds that same actual terrain/gz and level0 before its existing track call,
preparing the Support before releasing its boat owner. It preserves previous
position and legitimate deck transitions; stale boat-water height cannot
authorize a transition that the current bank height would reject.
Nonfinite bank support refuses before changing the rider or Walker. Boat motion,
clock, RNG, money, identity and save schema are unchanged; no floor/body is added.
The focused declaration `source_boat_bank_exit_seeds_actual_terrain_before_deck_tracking`
uses a synthetic overlapping-deck semantic case, not an actual-world geometry
qualification: the old water6m/bank5.8m/deck7.4m case wrongly reaches the deck
from stale height, while Source seeds5.8m and keeps terrain. A genuinely nearby
7.2m deck still transitions through ordinary tracking.
There is no retained CPU/GPU allocation or record-layout change.

The existing ordinary observer now checks that E consumes no clock/RNG or boat
pose update, commits actual Source-selected support before the next tick, and
walks back to its authenticated real footway after Swan as well as pedal exit.
A changed/obstructed bank fails the same real dry-corridor checks; it is not
bridged by invented access. The existing `--swan-only --seed-slot=auto` path
continues an immutable accepted pedal document and performs Swan boarding,
W/S/A/D, all three views, mid-ride Source save, paused GPU recovery, actual
bank E/ordinary return, menu reload and fresh-process restore.

JS parser and existing observer self-test pass without launching a game. The
Native unit declaration/execution and current-bank Swan device acceptance remain
with the combined Root batch. Existing accepted pedal behavior is reused, and
old failures remain preserved.
