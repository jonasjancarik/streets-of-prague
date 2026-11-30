# Source life-size avatar preparation

The native streamed foreground uses the source Rocketbox life-size avatar in
street views and retains `figures.glb` for overhead. The bounded Stage 2/3 viewer
keeps its earlier figure path. Stage 5 movement and Stage 8 presentation remain
separate completion gates; one qualified identity is not full character coverage.

## Qualified identity and CPU foundation

The first qualified test identity is explicit catalogue index 0/seed 0,
`female-adult-01`. This is a deterministic MVP selection. The source game normally
uses its saved character name or chooses someone new each game, then maps the
seed modulo the 14-entry catalogue. No shared city random generator is consumed
by `AvatarChoice`. Catalogue selection is independent of resource ownership.

`models::avatar::AvatarSource::decode(choice, glb)` prepares source geometry,
skin hierarchy, inverse bind matrices, material ranges and embedded texture
metadata/bytes. This is a CPU foundation, not `PreparedAvatar`, GPU readiness,
or permission to retire the simple kit. Clips, retained mixer/gaze/footing and
complete renderer resources must follow before native admission.

The selected source contains 3,051 vertices, 13,344 indices and 80 skin joints. Body,
head and masked hair/opacity primitives remain separate. Actor vertices stay 68
bytes, with a 12-byte UV/vertex-alpha sidecar; world vertices stay 44 bytes and the
formed hatch APIs are unchanged. Normalized integer positions, normals, UVs,
colors and skin weights preserve the actual Three loader semantics, including
normalization written back into its quantized weight attribute. All 80 joint
names and inverse bind matrices are retained. Unused facial morph targets are
not retained, exactly as the source life-size loader clears them.

The loader sanitizes bone names as Three does and checks parent/scene/skin/index
references, hierarchy cycles, material/catalogue correspondence and source
texture roles. It keeps the authored root/quantization/inverse bind transforms;
flattening the rest pose and reusing the 64-joint kit would lose this behavior.
Three binds these attached skinned meshes with identity `bindMatrix`; its
`bindMatrixInverse` follows the current mesh-world inverse. The oracle records
that distinction for subsequent pose evaluation.

The bounded native meshopt boundary now has a separate avatar purpose. It admits
the actual additional `ATTRIBUTES/NONE` strides 4/8/64 and `OCTAHEDRAL` stride 4,
with the existing triangle decoder. Generic `Model::decode` still rejects the
required avatar extensions it does not implement. The avatar path retains
`KHR_mesh_quantization` and `KHR_texture_basisu` metadata for its explicit
interpreters. Unknown modes/filters, external URIs, sparse layouts and malformed
accessor ranges fail. Other catalogue choices are not qualified by the index 0
oracle; for example, an unused sparse morph layout must be handled explicitly
before admitting a source model that contains it.

The native SSE octahedral filter's approximate reciprocal square root changed
some normal bytes by one quantization unit compared with shipped Three WASM.
The avatar OCT4 postfilter uses meshoptimizer's scalar sqrt/round equations
instead; all 550 selected decoded views now match the actual Three decoder
byte-for-byte. Existing hatch filter behavior remains unchanged.

Resource preflight caps encoded/expanded views at 8 MiB, JSON at 4 MiB, nodes at 256,
skin joints at exactly 80, primitives/materials/images at 8, vertices at 65,536,
and expanded geometry at 8 MiB. All primitive attribute counts and image output
dimensions are checked before the aligned meshopt output allocation. Decoded
texture payload is capped at 32 MiB per image and 48 MiB in aggregate.
`retained_bytes()` reports owned
source payload/capacity below 2 MiB for this identity, excluding allocator/Arc
control overhead. Expanded view bytes are transient and reported separately.

## Authored textures and material metadata

`avatar::texture::TextureInfo::inspect` preflights embedded KTX2 dimensions,
full authored mip chains, ranges/non-overlap, DFD transfer function, source
codec family and Basis global data before constructing a codec. Plain 2D,
dimensions up to 2,048 and at most 12 mip levels are admitted, including authored
non-power-of-two chains. Compression family is independent of material role:
ETC1S/BasisLZ and UASTC/Zstandard are decoded as RGBA32; the DFD transfer must be
sRGB for color and linear for normals. UASTC frames must be single-segment and dictionary-free, with
exact bounded content sizes, so the decoder window is checked too.

The cached pure-Rust `basisu 0.1.0` decoder transcodes every authored mip to RGBA32.
The selected avatar has three 1024 x 1024 color chains and two 512 x 512 normal chains:
19,573,412 decoded RGBA bytes. Existing mips are preserved rather than generated
from mip 0. `AvatarSource::decode_textures()` revalidates aggregate output bounds
before decoding. Source CPU pixels remain explicitly owned and can be dropped
after future complete GPU preparation.

The actual first civilian candidate, catalogue choice 9 (`male-adult-07`, source
M013), also prepares without substitution: its body normal is ETC1S with linear
transfer, and its head color has an authored 1280-to-1 chain (including 5-to-2).
Four images retain 38,098,244 RGBA bytes. The complete CPU bundle is 41,933,969
bytes and controller storage is 46,316 bytes, inside the unchanged 64 MiB
bundle/controller budget. Existing GPU upload keeps color sRGB and normals
linear, and uploads every authored level without rescaling or swizzling.
Actual civilian GPU readiness and normal TPV/eye/overhead views are separate
integration checks; these CPU results do not qualify every catalogue identity.

M013 also contains 175 unused facial POSITION morphs. As in Three's GLTFLoader,
non-sparse accessors without `bufferView` are zero initialized. The bounded
avatar decoder admits the actual normalized-short VEC3 neutral deltas without
allocating them; it validates target counts/types and zero mesh/node weights.
Active weights, sparse targets, unknown semantics and malformed ranges still
fail. `src/rocketbox.ts` clears morph attributes and influences before rendering;
the existing external named clips animate skeletal bones. Generic `Model`
does not gain zero-accessor or avatar-extension admission.

The actual Three material result is retained: DoubleSide Standard materials,
roughness 0.6200000047683716, metallic 0, alpha MASK0.5 for the opacity primitive,
and normal scale (1,-1). The latter differs from reading only JSON's default
normal scale. Texture references preserve Basis image mapping, source glTF
flipY=false, repeat U/V and linear mip sampling. This foundation does not yet
execute Standard/GGX shading, normal mapping, dye, cutaway, street lighting,
fog, shadows or a native material pipeline.

## Independent source oracles

`scripts/rust-reference-avatar.mjs` uses actual Three GLTFLoader/MeshoptDecoder
and SkinnedMesh weight/bind handling. It exports all 550 decoded views plus the
normalized attributes, triangles, hierarchy and skin/material metadata of all
three primitives. Its texture wrapper is a metadata stub and is labelled as
such; no pixels or rendering are inferred from that stub.

`scripts/rust-reference-avatar-textures.mjs` runs the shipped Basis WASM on CPU.
Every authored mip has a whole-output hash and sampled RGBA pixels. Production
Rust matches all five chains. The fixture includes source GLB, Basis JS and WASM
hashes. Malformed dimensions, layers, ranges, overlaps, color/codec families and
inflation/window headers are regression cases. These scripts open no browser
or GPU. No performance or visual parity follows from CPU fixture agreement.

## Source packed clips and fitting

`AvatarClips::prepare(&source, clips_bin, actions_bin)` now prepares the actual
per-avatar clip set. It preflights both packed files before float-track
allocation: bounded JSON/alignment, unique names, known rig nodes, frame/rate
profiles, track counts, exact byte consumption, aggregate encoded/decoded
budgets and nondegenerate quantized quaternions. Prepared data stays below the
8 MiB clip budget and retains the source owner's opaque identity.

The selected female set has 38 clips; the male reference has 39. Gaits, standing
variants, umbrella/left-arm overlay, all fitted named actions and sex-specific
riding variants preserve their actual source order. `inPlace` keeps Float 32
track writes, source hip scaling, root travel removal, capture stride, duration
and contact phase. Named actions keep their source duration and hip-scaled root
travel; the final getin root position supplies seated hips. Frame times and
constant joint tracks remain distinct. Source models without vertex colors
(the male reference) use the actual uncolored/white multiplication convention,
recorded per draw; no replacement outfit is introduced.

`scripts/rust-reference-avatar-clips.mjs` executes the actual TypeScript packed
reader, `inPlace`, and the `LifeSize.load` fitting block on the real female and
male skeletons. Compact whole-Float 32-track hashes and head/tail samples check
all 77 fitted clips, including every rotation, root position and key time.
Malformed names, rates, dimensions, missing/duplicate joints, truncated/trailing
data, corrupt quaternions and foreign owner checks are regressions.

This prepares animation data, not the retained live mixer or character state.
No native detailed avatar is admitted by successful track parsing alone.

## Retained low-level mixing and palettes

`AvatarClips::evaluator(&source)` prepares reusable local/global transforms,
two property accumulation buffers, rest state, binding flags and all registration
slots. `sample(&source, &clips, &[AvatarClipSample { clip, time, weight }])`
evaluates explicit source clocks/weights into one shared `AvatarPalette` of all
80 matrices. It advances no gameplay clock and creates no action transition.
Both asset and clip-set identity are checked before changing state.

The sampler follows Three's Float 64 property mixing, quaternion interpolation,
sparse-track rest contribution, changed-value caching and two alternating
accumulators. Non-action tracks are bound at preparation. A first named request
establishes logical registration order in existing storage, even at weight 0;
this preserves nonlinear quaternion accumulation without first-use allocation.

The actual Three AnimationMixer oracle contains 34 forward/reverse/repeated
frames: gait/standing blends, sparse jump/fall/getup/getin/bike, rest restoration,
multi-action blends and the weight 50 left-arm overlay. Every 80-joint Float 32
palette and all 3,051 attached-skin positions/unit normal directions match within
2 e-5. Normal reference math includes the actual current mesh inverse and normal
matrix, rather than assuming quantized root turns are perfectly orthonormal.
These are source mixer and offline matrix-equation checks, not shader execution.

First named use and 2,048 reordered samples allocate zero CPU heap blocks after
construction; retained storage stays fixed. Foreign model/clip reuse and invalid
sample requests preserve the last valid palette. The native visual controller,
source root/seat placement and GPU pose resources remain separate
requirements before detailed-avatar admission.

## Source gaze and skeletal footing

`AvatarCorrections::new(&source)` prepares three source gaze joints and both
three-joint legs/toes. Frame order is `restore` -> retained mixer sample ->
`apply`. This returns animated local keys before unchanged-value mixer caching
can leave a prior correction in place. `release` restores the keys and resets
gaze/plant/surface state. Asset ownership is checked throughout.

`AvatarContactInput` supplies the final double-precision display root matrix,
unit camera forward direction, render delta, gaze freedom, actor floor,
grounded weight, contact phase and planting strength. A height callback is
borrowed only during `apply` in render-world x/z; the host maps it to the
selected support/level view. No tile reference or callback is stored. The source
algorithm asks at most six heights per correction update.

The port preserves camera-follow limits/shares/smoothing, original knee bend
side, ankle/sole planting, two-bone reach, terrain-normal smoothing, and source
drop/missing/steep-surface behavior. Three's vector rotation, unit-vector turns
and matrix decomposition conventions are explicit, including imported nonunit
quaternions. Global matrices refresh after each dependent bone change; one
final palette is shared across subsequent consumers.

Actual `PlayerGaze`/`PlayerFooting` class fixtures cover 32 frames and 162 ground
queries: constant mixer poses, camera turns/behind/vertical, slopes, a step, a
drop, missing ground, jump disabling, release/reuse and a nonuniform root while
corrections are off. All query counts/coordinates and all 80-joint palettes
match within 2e-5. First use and 2,048 restore/sample/plane-query/apply cycles
allocate zero heap blocks and retain fixed storage. Foreign owners and invalid
inputs fail. No GPU shader, native camera/body or physical world qualification
is implied by these CPU checks.

## Source seated placement and phone

`AvatarSeat` is a copied, read-only `DriverExit` descriptor: the actual pelvis
seat matrix, world door x/y, elapsed time and duration. The host retains seat
selection, reseating and gameplay clock ownership. `standing_weight` and
`seated_phase` supply the exact source controller weights. `place` reproduces
the source quadratic door path, facing slerp and nonuniform cabin scale easing,
returning the root before stride yaw and the source +Y 90-degree `avatar_front`
turn. A seated driver uses elapsed zero rather than a hidden walking slot.

`AvatarPhone::prepare` retains the actual source 14.5 x 0.8 x 7 cm box,
right-hand local offset/scale and dark `#15161a` Lambert color. It has 24 vertices,
36 indices and 2,064 GPU stream bytes using the unchanged actor/surface streams.
CPU retained accounting uses capacities separately. `pose` uses the same sampled
and corrected right-hand rig, final display root and inverse-transpose normal
matrix; hidden phones return no packet. Source state is FrontSide opaque with
neither cast nor receive shadows. GPU geometry/material preparation must happen
before Ready; a phone idle cannot introduce resources on first visibility.

Actual source `DriverExit` and extracted `take` phone construction fixtures cover
18 ordinary/pulled seat/exit placements and 10 phone poses, including a fully
seated nonuniform cabin, jump, fall and running. Geometry/indices match exactly;
posed matrices/normals match within 2e-6. First visibility and 2,048 repeated
placement/attachment updates allocate zero heap blocks. Invalid transforms and
foreign source/evaluator ownership fail. GPU preparation and native seated-driver
visibility are still integration gates.

The agreed future full uniform binding is 5,376 bytes: a 5,264-byte body prefix
(model, attached-skin normal factor, dye and all 80 bones) plus a 112-byte phone
model/normal suffix. One prefix write when hidden, one full write when visible
will retain bindings and resources. This CPU slice does not implement that GPU
path or claim its runtime behavior.

## Retained foreground visual controller

`AvatarController::new(source, clips, group, person)` prepares the source mixer,
gaze/footing and fixed-capacity visual state. Group/person are explicit source
presentation identifiers; they do not choose a replacement catalogue identity.
`update_with_idle_choice` reads `AvatarVisualInput`: target body matrix before
TURN and without simple-kit scale, authoritative `AvatarAction`, optional
`AvatarSeat`, render delta and unit camera direction. It borrows a presentation
RNG callback, invoked once only at the actual source idle handoff with a nonempty
eligible successor set. There is no per-frame random draw or constant live choice.
`AvatarIdleDraw::new` validates [0,1); `from_u64` maps caller-owned top53 random
bits to that range. The host owns its independent presentation RNG, separate from
session/gameplay randomness. Legacy `update`/input.idle_choice remain for fixture
convenience; live hosts use the callback method. The 215-frame actual source
fixture records exactly two Math.random calls, matching the callback; 2,048
standing updates exercise event-only draws without heap allocations.
The optional ground callback is borrowed for that update only. All named
action clocks, loop flags, gait and phase are copied inputs; there are no jump,
injury, boarding, recovery or driving transitions in this layer.

The controller ports actual `LifeSize.claim`/`pose`/`frame` visual behavior:
immediate first-claim and mounted contact weights, lazy named binding order,
source time clamp/wrap, speed braking, backward-step hysteresis, eased stride
yaw, measured travel cadence/contact stretching, idle succession and phone
visibility. It restores source joint corrections before mixing, then applies
gaze and ground contact to the final source-turned root. Seated/exit poses use
the real DriverExit placement and release gaze/footing. One retained 80-joint
evaluator serves all subsequent body/attachment/pass consumers. `release` resets
contact state and allows source spare-person reclaim without rebuilding buffers.

`samples()` exposes the actual effective clip/time/weight snapshot for evidence;
`state()` provides final root and source visual speed/phase/yaw/contact fields.
`evaluator()` shares the already-corrected rig with the prepared phone. No palette
clone or per-frame sample vector is needed.

An actual source `LifeSize` fixture runs 215 frames through gait transitions,
side/backward travel, braking, jump/from clocks, held fall at 99, idle recovery,
bike/moto foot-down, seated/exit handoff, idle succession with 99 visible-phone
frames, and release/reclaim. Renderer-only pool collaborators are inert; source
claim/targets/frame, mixer, gaze and footing execute on the real selected rig.
Registration/order/clocks/weights, final roots and visual state match within
1e-10; ground queries and all 80-joint palettes match within 2e-5. First named use,
mount changes, seat updates and 2,048 updates/reclaims allocate zero heap blocks.
Foreign source/clip owners and invalid input fail before mutating the pose.

## Prepared CPU admission bundle and shared skin packet

`PreparedAvatar::prepare` assembles the chosen source skin, complete named clips,
all decoded authored KTX mip chains, immutable wardrobe, explicit resolved
appearance and real phone. It checks a 64 MiB aggregate owned CPU bound before
pixel decoding, reserving 256 KiB for one foreground controller, then checks
actual capacities again. `controller(group, person)` prepares the retained
evaluator/contact state before GPU Ready and enforces the same aggregate bound.
Decoder temporary/aligned view budgets remain separate preparation limits;
`retained_bytes` reports owned persistent capacities, not an unmeasured decoder
peak or allocator/driver overhead.

The selected texture payload is 19,573,412 bytes. Initial native integration
retains these immutable authored chains within the CPU bound for straightforward
surface/device recreation and reports them explicitly. After successful complete
GPU preparation, optional `release_upload_pixels` can free CPU mip payloads/
headers while retaining source skin/encoded data, clips, appearance, wardrobe
and phone. A later preparation needs rehydration through `source.decode_textures`
with the existing owner; missing chains fail rather than silently replacing
textures. Runtime view changes retain already prepared GPU resources.

`AvatarDrawPacket` is constructed from the checked source/evaluator, final root,
dye and phone. Its immutable owner-qualified packet exposes a byte slice for
one buffer write: 5,264 bytes for the body prefix, 5,376 when the phone is visible.
`AvatarBodyUniform` is model64 + attached-skin normal factor48 + dye32 + all80
bone matrices5120. The full uniform appends phone model64 and normal48. The
renderer retains the full binding in both cases. No actor/world vertex stride
or old64-joint/hatch contract changes.

The source attached skin applies the current mesh inverse, drops weighted
homogeneous w, then applies mesh/model transforms. Its compact equivalent is
`root * (weighted.xyz + meshTranslation * (1-weighted.w))`. Current asset-space
mesh translation occupies the three previously unused normal-column `.w`
components. Normal xyz stores
`normalMatrix(root) * normalMatrix(mesh) * inverseLinear(mesh)`, preserving the
source bind/normal space under cabin scale and imported rig transforms.

Eight rooted source shader-equation fixtures cover every real vertex and normals
under gait/jump/fall/phone poses and nonuniform seat roots. The real asset has
1,438 vertices with small non-unit Float32 weight sums (maximum difference
4.85e-8). An explicitly labelled controlled weight-scale case amplifies the
weighted-w correction to catch an omitted term; it is not a changed asset.
Packed Float32 positions/unit normals match the actual rooted Three palette and
attached-bind equations within 3e-5. Layout offsets/upload sizes, foreign owners,
full CPU preparation/released pixels and first/repeated packet updates are checked.
Shader/device execution and native skin/material admission are still separate.

## Retained GPU admission path

`Renderer::prepare_avatar(&prepared)` builds an inactive `ReadyAvatar` with all
five authored texture/mip chains, shared pose binding, immutable material/dye
bindings, body/phone streams and pipelines before activation. Color textures use
RGBA8 sRGB; normal textures use linear RGBA8. The source glTF repeat/repeat,
linear/linear-mip sampler and anisotropy1 are preserved without flipping KTX UVs.
A retained four-byte neutral normal serves materials with no normal map; that
material flag keeps the actual geometric normal. No mip regeneration occurs.

The shared WGSL preserves 80-joint attached skinning, source UV/vertex alpha,
MASK .5, DoubleSide body and derivative tangent-frame normal sampling (including
the actual loader's [1,-1] normal scale). It applies source dye regions/keys/
brightness after diffuse map/vertex color, matching the default WebGPU source
material path; a zero dye pair keeps the original diffuse color. The real phone
uses a separate FrontSide opaque Lambert entrypoint. Both pipelines and every
binding are retained. Current native ambient/sun illumination is an explicit
approximation; source environment, local lamps, shadows, weather and eye cutaway
remain independent consumers/qualification gates.

`install_avatar(ready, source, initial_packet)` checks renderer/model/packet
ownership and installs atomically. It retains generic actor0 and its atlas.
`detailed_avatar_visible(bool)` selects the detailed actor independently of old
walking-slot visibility, allowing a real seated player while driving. When
selected it suppresses only the generic avatar; false restores the already
prepared overhead path. `avatar_pose` makes one prefix/full uniform write and
updates phone visibility without creating geometry, textures, bindings or
pipelines. Native readiness must prepare the source controller before installing
the full path. GPU error-scope guards are both popped LIFO before either future
is awaited, keeping the native preparation future Send.

Selected logical GPU payload is 306,624 buffer bytes + 19,573,416 texture bytes =
19,880,040 bytes, excluding opaque driver/pipeline overhead. This includes all
phone streams/materials and the full 5,376-byte pose binding. Both existing
renderer buffer and actor-texture totals include the detailed actor; detailed
line-item accessors must not be added again to those totals. The retained simple
overhead kit/atlas is additional and remains in the totals. Ready records CPU
upload-chain payload separately. Initial native retains PreparedAvatar pixels
explicitly; releasing them later is a separate measured memory decision.

CPU preflight checks actual device limits, filterable texture formats and
complete owner/streams/material/mip/phone inputs before GPU creation. Selected
data fits Native and Portable negotiated CPU limit checks. Naga validates shader
entrypoints and exact 80-joint/5,376-byte/material layouts without requesting a
device. Existing hatch, canopy and tunnel CPU shader regressions pass. These are
component checks; actual device preparation, cold traversal, view changes and
native avatar/material images belong to the integration owner.

## Source material math qualification

The detailed shader now uses Three187's default WebGPU material roughness:
`min(1, max(base, .045) + max(abs(dNormalView/dx), abs(dNormalView/dy)))`.
It previously used a fixed .0525 floor and omitted geometry roughness. The
normal derivative is taken from the normalized, unperturbed view-space skin
normal, not a normal-map result or a camera-independent world-axis maximum.
Core's centered perspective VP rows reconstruct view rotation per vertex; one
extra view-normal varying keeps this exact space without changing camera80,
body5264/phone5376, vertex strides or Ready APIs. The five-varying requirement is
included in device preflight and fits the negotiated Portable CPU limit check.
This reconstruction is qualified for Core's centered perspective camera, not
off-axis/VR projections.

The GGX helper preserves current source alpha/floor, Schlick, correlated Smith
visibility, distribution and operation order. Normal-map derivative frames
preserve actual tangent/bitangent back-face treatment, mirrored UVs and the
degenerate-frame path. That sign behavior was already correct; its source
provenance is now tested directly. Native ambient/sun/environment inputs remain
an explicit lighting approximation rather than full source scene illumination.

`rust-reference-avatar-material.mjs` extracts and executes the actual installed
Three187 TSL callbacks with a numeric CPU-node adapter. It records source hashes
and 24 roughness, 36 GGX, 12 normal-map/front/back/mirrored/degenerate and six
camera cases. A separate test-only evaluator executes the actual parsed WGSL
Naga helper IR, rejecting unsupported operations instead of substituting a second
handwritten shader formula. Geometry roughness matches within 2e-7, mapped
normals/view rotation within 2e-6 and GGX within 2e-5 relative-plus-absolute bounds.
These are CPU math checks, not GPU pixel/image or performance acceptance.

## Eye-view source audit

Source `cutAway('rocketbox')` uses the shared world `CUTAWAY` cylinder. Ordinary
eye view sets that radius to zero; it is not a self-head mask. LifeSize retains
the self actor even inside the crowd's near-camera exclusion. Source main places
the on-foot camera .30 m ahead normally, easing at rate14, or .16 m ahead near a
wall; eye height follows ground + walker lift/perch +1.75, with source gait motion.
Near is .2 m on the street and .055 near a wall. The producer handles this before
material rendering. The separate headset path disables self life-size drawing;
that policy must not be generalized to ordinary desktop eye view.

The integration owner owns the source camera producer and actual eye-view images.
There is no invented per-head discard in the detailed material. World cutaway,
headset support and first-person camera correctness remain separately qualified.

## Source player seat/cabin fit

`AvatarDriverSeats::prepare(car_drivers_glb)` reads the actual three baked donor
position buffers and computes their source geometry bounds. It retains only
three heights (24 bytes), not a proxy driver mesh. The GLB input is bounded at
1 MiB; donor names, single primitives, real Float32 position data and required
color attributes must match. There is no invented or fallback donor height.

`seat(fittings, variant, officer, car_root, dent)` maps the actual hatch cabin
layout exactly as source `SeatedDrivers.put`; `put_at` handles explicit source
driverSeat metadata. Ordinary variant selects donor modulo2; officer selects
the actual third donor. Size derives from source roof/pelvis clearance, optional
inward displacement and retained-height share, then the local seat matrix is
multiplied by the actual physical/render car root. Dent clearance is a copied
source result; this helper owns no dent, physics, movement or boarding state.

The integration owner reads the additional 616,000-byte `car-drivers.glb` during
CPU readiness. A source seated player uses the fitted matrix in AvatarSeat with
elapsed0/duration.62; ordinary exit uses the authoritative captured seat/clock/
door data. Source `CarPool.seatPlayer` holds fitted `getin` at its end and reseats
as the car moves. No simple-figure base scale is applied.

Actual `SeatedDrivers.prepare/put/putAt` and `DriverExit.place` fixtures cover
all three real donor bounds, 30 hatch/variant/officer/clearance placements and
three side-sign/zero/clamped-clearance controls, with the selected real avatar's
seated hips. Matrices match within 1e-12; first/repeated calls allocate zero heap
blocks. Native transition ownership and driving/seated body images remain host
integration checks.

## Remaining life-size contract

Ordinary life-size placement ignores the simple figure's base scale; prepared
driver-exit placement has its own source matrix/clock/weights. Nonuniform placement
also requires a retained inverse-transpose root normal matrix. Native extraction
and fixed actor lifetime/reset policy remain the integration owner's contracts.

Source dye is prepared separately by `AvatarWardrobe::prepare(choice)`, from a
checked generated copy of actual `dyeRegions`/`wardrobe` output and its source
SHA-256. All 14 region and outfit palettes are represented. The immutable shader
region packet is 384 bytes; `wear(resolved_source_outfit)` emits the 32-byte
per-person pair of color vectors (or zero vectors for the unchanged original). CPU
retained bytes include strings and palette capacities. Bounds/finiteness and
catalogue identity are checked before returning the prepared wardrobe.

`AvatarLook::from_hex` reproduces actual Three color conversion followed by the
source `Figures.look` Float32 storage, retaining sleeves separately. Fixtures
check 43 complete looks, all 602 source-resolved choices and every outfit palette,
plus all region uniforms. With the default Walker Float32 look, catalogue index 0
uses source outfit 0: both dye vectors stay zero and original pink top/jeans
remain. Passing unrounded Double colors changes that choice.

Dynamic color-to-outfit resolution remains a separate parity gate. The source
iterated sine hash is numerically sensitive: native Rust `f64::sin` chose outfit 1
where the actual Node/V8 source chose outfit 3 for the white/gray fixture. That
divergent resolver is not exposed. The current API requires a source-qualified,
explicit resolved outfit, suitable for appearance persistence; it does not claim
dynamic source wardrobe selection. Canonical source Math.sin parity requires
separate evidence before production admission. The shader retains the actual
region/key/brightness and color-space inputs; full matched lighting and wardrobe
appearance acceptance remain open.
The separately versioned [math parity audit](rust-avatar-math-parity.md) records
the executed Chrome158/Node boundary; Chrome confirms the selected default
outfit remains 0. The old-Node matching kernel is not admitted as a canonical
current-browser resolver.

First native admission preserves the source view split: simple figures overhead,
Rocketbox at street level. Both paths remain prepared for instant allocation-free
view changes. The old kit/atlas is retained while overhead uses it; the extra
resident CPU/GPU payload must be reported explicitly. TPV/eye placement,
actions, gait, slope/step footing, seating, first-person body behavior and actual
material/skin parity remain broader acceptance work. This does not complete
Stage 5/8 or browser acceptance.

## Native streamed foreground admission

The native CPU loader now prepares the chosen avatar, clip banks, all authored
texture mips and real driver donor bounds before GPU readiness. Prepared pixels
remain resident for device recreation: 21,790,484 CPU bytes, including 19,573,412
texture bytes, plus 24 bytes of seat bounds and the retained controller. The GPU
owns 306,624 buffer bytes and 19,573,416 texture bytes. Existing renderer totals
already include these payloads; detailed line items must not be added again.

Native extraction keeps full map precision until the final upload and copies
the real action clocks, gait, body/flight target, support and camera direction.
The controller samples the source 80-bone rig, gaze and real layer-aware footing;
unknown probe tiles return NaN rather than invented flat support. The detailed
body replaces only foreground slot 0 in street views. Overhead uses the existing
kit, and view changes require no resource allocation. Driving uses actual cabin
fittings, wheel-travel registration and physical car root, holding source getin
at its end with the fitted seat. Normal player exit keeps the authoritative
boarding/rising action; NPC DriverExit clocks are not invented for the player.

Idle RNG is a distinct visual stream, drawing only in the eligible source
successor branch. Asset identity persists through GPU recreation and scene/car
reset releases retained contact state. Character selection, all saved looks,
dynamic wardrobe resolution, full lighting/shadows and crowd batching remain open.

`node scripts/rust-avatar-smoke.mjs` passes 884 ordinary control steps on the
RTX 5060 Ti/Vulkan driver 621.40: walking, jump, timed doors/entry, fitted seated
driver, driving, exit, pause, idle-event RNG and 11 TPV/overhead/eye captures.
The side view shows the player inside the cabin, TPV body reads clearly and the
normal overhead kit remains available. `--lifecycle` passes resize, minimize/
restore, suspend/resume and complete GPU recreation using retained authored mips.
These are correctness runs with other builds permitted, not timing evidence.

The first eye capture exposed a centered-camera defect in the old MVP. The
source first-person producer is now integrated: smoothed 1.75 m height, normal
0.30 m forward offset, 0.16 m wall retraction with three ordered actual cell
probes, gait rise/sway and 0.20/0.055 m near plane. The native profile selects
source gentle motion; system reduced-motion and settings integration remain open.
The 512-frame actual-main.ts oracle checks every position/target, probe and lens
state. Missing camera coverage holds the previous prepared view with an explicit
diagnostic. First-person driving uses the source chase camera. The corrected eye
capture is clear without an invented head mask. The 572-step source FPV gait
regression also passes with this camera/body path.
