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
