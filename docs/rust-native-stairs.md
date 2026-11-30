# Surveyed stairs in streamed native ground

The first native route drove north beyond Všehrdova's mapped car-road end at
(-3.6, 36.27), across pedestrian stairs towards Říční. At the captured car position
(-1.3942218, 40.0505259), the original TypeScript terrain sampler and native support
both return 11.240533724224294 m. The local label-zero lattice drops roughly 2.4 m
in one 4.03 m cell. Flattening that location would erase the actual stair descent.
The initial successful controls/streaming route did not establish road or visual
ground fidelity; its rectangular route was inappropriate here.

The actual tile `ujezd/2_2` contains two nearby 13-tread surveyed flights. Their
height ranges are 9.71–11.57 m and 9.73–11.59 m above the map reference. Source
`ground.ts` draws them through `surveyedStairGeometry`; the native tile builder
previously omitted those layers.

`surveyed_stairs::prepare` now ports that factory's ground-relative lift, neighbour
smoothing, tread triangulation, authored normals, riser blocks and narrow raised
nose strips. It preserves the packed source stone coordinate. Streamed `World`
appends both meshes with source stairStone/stairNose base colours, using the same
real Native/MVP ground-height callback as gameplay. It does not change collision,
support heights, roof lookup or vehicle handling. Current native FlatLit rendering
does not implement the source stair stone pattern shader.

Cold preparation checks finite source coordinates/reference, at most 4,096 flights,
65,536 treads, 262,144 points and 512 points per row. Conservative output/scratch,
expanded Mesh and input-capacity allowances must fit 128 MiB, and a quadratic
preparation estimate must fit 100M. Output Vec growth is reserved fallibly; the
existing Earcut library's internal allocations are not a general fallible
allocator or process-memory guarantee. Failed height providers abort unpublished
geometry; certified nonfinite numeric heights follow the original finite guards.

Focused CPU verification executes the unchanged original TypeScript factory with
the same ordered real native height observations. All eight actual tile flights
match, including 2,460 body vertices / 3,348 indices and 400 nose vertices / 600
indices. Authored normals, positions, indices and stone coordinates agree, and
the real fetched tile's draw chunks contain every generated stair face. Malformed,
oversized and unavailable-provider inputs refuse preparation. No browser/GPU run
or performance measurement is made by this check.

The integration owner separately qualifies the corrected driving loop: an ordinary
parking turnaround, then Zborovská south, Petřínská east, Janáčkovo nábřeží north,
Vítězná west and Zborovská south to the starting area. It uses connected directed
car-road edges across tiles 2_1 and 2_2. The former north-end stairs remain a useful
walking/eye-height visual check. Adaptive subdivision and complete native ground
layer composition remain separate work; this slice installs the missing visible
surveyed stairs without substituting new terrain heights.

The follow-on ground lighting correction matches source `ground.finish()`:
ordinary streamed earth (lattice or TIN) and draped street/pavement layers use
upward normals. This removes artificial triangle-by-triangle lighting facets
without moving a vertex or changing a height query. Step walls, buildings,
authored stair risers and nose strips keep their own normals.

The subsequent eye/TPV captures still showed coarse green/road planes crossing
the treads. Source `surface.ts` gives higher solid ground layers priority through
`onceAPixel`, depthWrite=false and a ground depth prepass below the visible ground.
The native ordinary meshes instead write their actual depth; their road/pavement
lifts can exceed the stair factory's 2 cm clearance. Correct authored stair faces
and up normals alone therefore did not qualify the visible result.

`stair_ground::Mask` removes the union of the final rendered up-facing tread and
nose triangles from ordinary earth and road/pavement meshes. The tiny nose strips
are included; a flight bounding rectangle is never used as a cut. Existing bounded
supporting-line arrangements split intersecting triangles; union classification
retains all outside pieces and any hole between footprint parts. Convex overlap
tests leave untouched triangles' vertex bits unchanged. New edges interpolate all
44-byte Vertex fields, and source material, sidedness and visibility ranges retain
their ownership. Structures, retaining walls, bridges, tunnels and buildings are
appended afterwards, so this operation never removes their faces. Stair positions,
normals and gameplay ground/support queries are unchanged.

Preparation admits at most 4,096 projected top triangles, 1,048,576 input/output
vertices per replacement, and one shared 128 MiB logical buffer / 100M work budget
across the earth and road calls. The budget charges borrowed stair arrays, the
footprint owner, input/output mesh capacities and range metadata, temporary
arrangements, candidate/plane lists and allocation overlap. Returned output owners
remain charged for subsequent calls. This is a preparation-buffer contract,
excluding allocator overhead, the surrounding World assembly and process RSS.
There are no new frame-time buffers or resources. An optional retained cancellation
token checks before allocation, every 1,024 metered work units and final handoff;
the current World builder has no such token and keeps TileJob's existing stale
publication check. Any failed replacement aborts the unpublished tile job.

CPU regressions cover overlap/nose union, a retained central hole, outside coverage,
all interpolated attributes, untouched signed-zero bits, range ownership, shared
budgets and cancellation. The actual `ujezd_now/2_2` tile checks four interior
samples per rendered top/nose triangle against every ordinary ground draw triangle,
as well as the unchanged original TypeScript factory comparison. Daylight normal
overhead, TPV and downward eye-height captures remain the integration owner's
visual acceptance step; CPU geometry checks alone do not establish readability.

The daylight native smoke now exercises a real manual save, changes only its
clock in a fresh evidence profile, and resumes it at noon before ordinary walking.
`docs/evidence/rust-stairs-smoke/1796056184479-41804` records the current binary,
eleven TPV, eye-height (including downward), and overhead captures, finite support,
camera readiness and an 8.5 m walk through the flight. No terrain height was
changed. The source-geometry review explains the broad diagonal strips: this
flight's thirteen tops progress east across x -2.69 to 3.00 while spanning
y 38.10 to 41.32, with skew noses running roughly (+1.3,+2.2). The northward walk
crosses its width rather than ascending all thirteen treads. Those diagonal stone
strips are authored steps, and the reviewed captures show no obvious ordinary
ground plane covering their tops. Retained green landing/outside wedges lie
outside the actual footprint. This qualifies the narrow missing-stair/layer repair
at these views, not surrounding adaptive terrain, stone-pattern material or full
scene fidelity. Do not replace this flight with northward rectangular steps.
The earlier failed noon launch (resume combined with `--at`) and the first upward
pitch captures remain separate evidence. The harness now omits `--at` on resume
and uses negative pitch for downward views.

## Centrum preparation work

The first native stop-walking scene failed on actual `centrum_now/4_10`:
`docs/evidence/rust-departures-smoke/1796073218053-11960` remains a failed record.
A local CPU-only reproduction reached 100,000,001 work units against the existing
100M cap, with 42,048,252 peak logical buffer bytes against the unchanged 128 MiB
cap. This was a preparation-work refusal, not missing stair data or exhausted
memory. No map data, ground heights or stair geometry is modified by this repair.

`stair_ground::Mask` now prepares a worker-local balanced AABB tree over at most
4,096 tread/nose triangle footprints. Median splits and eight-entry leaves bound
tree depth and the fixed traversal stack; node/ID buffers, sorting, queries,
allocation overlap and cancellation remain on the existing shared budget.
Candidate IDs are sorted back into original tread/nose order before the same
convex-overlap, supporting-plane and classification operations. The tree is
retired with this unpublished preparation mask; there is no per-frame lookup or
new terrain/support field. Focused comparison against the old linear selection
retains all vertex bytes and material, sidedness and visibility ranges.

Local selection alone still reaches the work cap on this tile, after 22,344 input
triangles and 114,085 arrangement parts. That failed diagnostic is retained too.
It is a prerequisite, not a complete qualification. The remaining supporting-line
arrangement work must pass the same caps before this scene is accepted.

The completed repair adds a separate stair-only retained arrangement. A polygon
that a plane does not split keeps its existing vertex span, even while other
polygons split. Actual intersections use the original distance/EPS and
interpolation arithmetic, with the same left-then-right part order. Dead vertex
history is compacted between planes when it exceeds live vertices, and final
parts are flattened in that same order. Arena vertices, live vertices, both span
lists, distance scratch, compaction overlap and all actual scans/copies remain
metered under the existing caps. Generic terrain arrangements keep their old
implementation. No-split preflight and cached-distance-only experiments also
refused at 100M work; those intermediate failed CPU records remain preserved.

Actual `4_10` now prepares all 22 flights with 93,995 terrain triangles, 52 render
chunks and 149,575 retained chunk vertices. The same normal worker probe prepares
all 25 wanted tiles successfully. Local records are
`.codex-attachments/stair-ground-spans.json` and
`.codex-attachments/stair-ground-wanted25.json`; baseline and intermediate
refusals have separate filenames. Focused byte/range comparison includes the
original linear selector AND original copying arrangement. Existing stair union,
attributes, range ownership, untouched bits, resource/cancellation and actual
Prague/source-factory tests also pass, along with exact terrain regressions.
The probe's immutable source index SHA-256 is
`ddfc80fb6438cdf35802174b7ba1b4a77abd59934246bfb775762c3d4fcd3f5d`;
tile `4_10.json` is
`649e32f61de21475d5fc315089fec5a0265d430cc8cfd52ba786ce054bcc902e`.
The 25 prepared tiles contain 118 flights and 501,464 terrain triangles. Their
summed tile-budget figures are not a measurement of simultaneous process memory.

`sop-native` example `stair_ground_probe` accepts a local Centrum directory, a
fresh JSON evidence path and either `4_10` or `wanted`. The latter prepares the
actual 25 stop-scene tiles (columns 2–6, rows 6–10), one owned tile at a time, using
the normal native/world readers and worker builder. It opens no window, network
or sound device. It records every failure and never reports absent geometry as a
successful empty tile. CPU success does not establish visual acceptance or frame
performance; the integration owner reruns the ordinary stop-walking scene.
