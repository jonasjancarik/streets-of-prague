# Stone facade CPU checkpoint

`building-stone.json.gz` executes the actual `facadeCoords`, `finishWalls`,
`paintWalls`, `packStreetWalls` and complete `buildStreetWall` functions in
Chrome 158.0.8127.89 with GPU/software rasterization disabled. Three r187 is
injected from the installed source. Function bodies are not replaced. Source
hashes, browser, Three core hash and explicit inputs are recorded by
`scripts/rust-reference-building-stone.mjs`.

The 20 synthetic wall inputs cover all five source styles, plain walls/passages
and rotated walls on sloping pavement. Their positions, ground function,
source colour and constant .63 sky input are labelled test inputs. The actual
source derives every facade/detail attribute; this does **not** qualify Rust
IPR decoding, the source terrain/sky producer or every wall/look in the city.
All 181,014 output vertices and all 17 surface kinds are retained, as are the
source footShade, steps, plateMounts, plaqueMounts, doorPlates and boards arrays.
The CPU helper indexes only codes 2–4, including both 44-byte legacy and 36-byte
facade streams in its identity. Legacy UV is unused zero padding, not a facade
coordinate substitute. Unsupported families stay in the complete packet.

There is no public module export, native replacement, `ReadyStone`, whole-wall
readiness or coarse-hide operation in this checkpoint. The caller supplies
source key/generation; validation does not authenticate a producer algorithm.
The private Arc distinguishes separate preparations of equal keys. GPU ownership
and source generation installation still require the later renderer contract.

Default preparation limits are 131,070 vertices, 64 MiB combined borrowed input,
complete owned packet, worst-case reserved indexed streams and scratch, and
20 million bounded work units (scalar scans/copies, vertex visits, fixed-size
20-word key comparisons). In-place heapsort has no buckets or per-vertex heap
nodes. Accounting includes stack metadata and the Arc header/payload; allocator
and driver overhead are separate. All field alignment/finiteness, triangle
surface agreement, variable board run lengths/ranges and limits are checked.
Failure after any tested work boundary releases allocated preparation buffers.

## Plaster candidate

The actual `loadFacadeFinishes` loader callback is executed using actual Three
Texture defaults, with only image loading intercepted. Its plaster descriptor
is NoColorSpace, repeat S/T, flipY, anisotropy 4, linear magnification and linear
mip minification, no premultiplication and generated mips. The canonical asset
is the original `public/street-plaster.webp`: 120,538 bytes, SHA256
`ac9af9b27af08c251e93ccf90122a7e3cb8465b2cd8b968a593f5eb536491138`.
Length, SHA256, exact RIFF/VP8 structure and 640-square capability are checked
without success-path allocations before `image` decoding. Replacements fail
before the decoder. Portable's 2048 profile admits this dimension.

The CPU image0.25.8 candidate base RGBA SHA256 is
`dbc6cfd15362dbbda2857b229a8f6ecbdd75edd25b997cb19be86de9a5e9526c`.
All channels are raw linear data; G/B hold relief slopes. There is no sRGB
conversion. Generated dimensions are 640,320,160,80,40,20,10,5,2,1, with
2,184,520 pixel bytes. Logical future GPU payload including the existing 65,536
R8 noise bytes and proposed 32-byte material uniform is 2,250,088 bytes, before
vertex/index streams or driver allocations. Source texture flipY is retained as
sampling policy, not a destructive change to top-row-first CPU pixels.

Measured requested heap allocations on the canonical native CPU decode/mip path:
2,867,200-byte peak plus 120,538-byte encoded input overlap; 2,184,896 retained
bytes including metadata; 169 allocations. This is a canonical-asset regression,
**not** an enforced arbitrary-image decoder scratch guarantee or performance
result. The immutable candidate pixels support later device recreation.

**Unqualified:** actual HTMLImage external-copy GPU bytes, generated mip bytes
(including UNORM tie rounding), filtering/anisotropy and material pixels.
The CPU candidate type cannot authorize GPU admission. The mip algorithm follows
Three WebGPUTexturePassUtils destination-center linear sampling, including odd
dimensions, but deliberately calls out actual-device rounding as a later gate.
The source facade atlas/shop textures are separate resources. Whole facade
materials, source lamps/shadows/AO producers and native visual/performance
acceptance remain open.

## Inactive stone math

`building-stone-material.json.gz` runs the actual TSL callback bodies from
`src/webgpu/buildings.ts` and `common.ts` in GPU-disabled Chrome 158.0.8127.89.
The fixture records source/Three hashes. Actual `buildingMaterial`/`shadeBuildings`
and street material factories execute using Three r187: both are opaque,
front-sided, fog-enabled **MeshLambertMaterial**, white material colour, black
emissive and vertex colours. There is no Standard/F0/roughness substitute.

The 1,386 cases cover kinds 2/3/4, dirt on/off, wet endpoints, two-tone, footprint
branch/fade boundaries, negative/ground/high facade heights, contact clamps,
plaster/ambient endpoints and strict cutaway comparisons. Explicit sampled
plaster values and derivatives are boundary inputs. The CPU TSL adapter executes
source arithmetic/If bodies; it is not a compiled GPU shader or hardware sampler.
It performs repeat-linear sampling of the actual executed source LATTICE, which
matches the retained R8 SHA256
`9d0e2c6d0549dc4b2adce364288b8580e5513bb76e1bcdd2756517b5ce2dc805`.

Four deliberately contradictory initial `facadeModules` outputs, varying the
unused bay count and close-relief uniform, give identical final colour, normal,
AO, UV and mask for each case. This proves the source stone overwrite removes
those dependencies; it does not execute/qualify the full facade atlas family.
Actual `streetGlassLight` returns exactly zero throughout this admitted kind
domain. The source normal result is qualified at its world-space boundary;
`transformNormalToView` is an identity adapter here for the static identity-model
mesh. Camera/model normal transforms still require the actual GPU family test.

`building_stone_material.rs` has an explicit 32-byte StoneFrame (cutaway vec4,
wet/dirt/padding vec4), finite/range validation, no Default and no native caller.
Source detail, facade, sky, colour, unit world normal, derivatives and already
sampled plaster must be supplied. It returns colour, relief normal, indirect-only
sky AO, mask, UV, footprint and a fixed eight-read diagnostic. It does not return
invented lighting or emissive radiance. Repeated valid CPU evaluation requests
zero heap allocations. At most eight lattice samples occur; source dirt/y/width
branches are retained. There is no per-frame geometry mutation/resource creation.

The new inactive WGSL is parsed and fully validated by Naga and its actual pure
IR is executed against the same fixture. It takes explicit sampled grime inputs;
a later GPU resource consumer must preserve the source branch-guarded texture
fetches. No entry point, pipeline, bind layout or production module registration
is installed. Source `distance(a,b)` is expressed as `length(a-b)` in the pure
mask helper. Its strict height/radius predicates are unchanged.

Maximum observed CPU colour absolute error is 1.44906242e-7 against the source
JavaScript callback; maximum sampled-noise error is 5.31463646e-6 from f32 math.
These are arithmetic fixture results, not shader/device precision acceptance or
FPS. Lambert illumination uses the already separate source light-model contract;
sky AO scales only indirect light and cloud factor scales only sun. Local lamps,
geometric shadows, complete wall-family readiness, actual texture upload/mips,
real native producers and overhead/TPV/eye GPU views remain explicit gates.

Reproduce source callbacks without changing fixtures:
`node scripts/rust-reference-building-stone.mjs --check` and
`node scripts/rust-reference-building-stone-material.mjs --check`.
Focused Rust tests are `building_stone` in sop-world and
`building_stone_texture`/`building_stone_material` in sop-render.
