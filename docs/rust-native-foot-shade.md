# Native conforming facade contact shade

The Source authored FootShade is black vertex-alpha geometry with the original
XY footprint. At the real 2_1 wall, Source runtime refoot is unchanged and Source
support agrees with native support. The difference is the depth/pass contract:
Source displays its visual ground without writing depth, over a depth mesh lowered
0.3 m. Native forward rendering writes the actual visible ground depth. The
unchanged authored shade can therefore be below the visible native paving.
The earlier probe and refined Source audit remain separate records; neither
justifies lifting a cache, changing support, or claiming the Source exporter was
the target's cause. See rust-native-foot-shade-preflight.md.

This explicit native render adaptation clips each original shade XY/alpha plane
onto the same actual final level-zero visible-ground triangles. The selected
plane determines Y. It adds no guessed height, fill, support, collider or render
lift. The original source cache and ground geometry stay unchanged. GroundBase,
GroundOverlay, GroundKerb and GroundTread roles are real producer provenance;
opaque meshes are never guessed to be ground from colour or normals. Structural
levels remain separate. Highest-plane selection must hold over every cell vertex;
unsupported crossings and actual missing surface coverage refuse the whole
optional tile.

A sealed Source input copies only the original auxiliary triangles, with actual
TileJob digest, ticket and weak World/facade/map identities. It does not retain the
large primary facade bank. Positive-area footprint/tile intersection chooses at
most the actual needed neighboring 3x3 subset. The input Ground owners pin the
original immutable World and Chunk Arc allocations. Publication must additionally
check the same cache ticket, digest and actual World, facade and Chunk Arc owners;
a same-ticket fine replacement invalidates the old geometry proof. Published
proofs are weak. This CPU leaf does not install a worker or bypass that host gate.

The cold AABB tree references the actual chunk triangles without copying their
positions. Its in-place selection, queries, cell clipping and sorting are charged
and cancellable. Original owner/chunk/face order resolves coplanar ties. A local
query returns all intersecting ground triangles, never a nearest/truncated set.
A long authored face may be divided along its longest XY edge, using dyadic f64
midpoints of its unchanged XY/alpha plane. This changes only the clipping work
unit: at most 32 candidates per native subface, depth 8, 32,768 subfaces and 65,536
query attempts. The authored cap stays 8,192 faces. Output remains a 16-byte
position/alpha stream and u32 indices, at most 131,072 vertices. Output, source
copy, AABB/cell scratch and a conservative 64 KiB algorithm-stack allowance share
8 MiB; the global preparation-work cap is 10 million. Actual retained World/chunk
pins are additional, reserved under the existing host cache budget before dispatch.
OS/runtime/pool overhead is not claimed to be this application-payload allowance.

Coverage is evaluated in the real final f32 representation. An uncovered convex
cell whose every encoded XY fan triangle has exactly zero area emits no geometry;
its full f64 count/area is reported separately. Other uncovered cells qualify only
as bounded coordinate quantization: width 2*area/longest-edge must be finite and
no larger than min(2*maximum actual local source-input X/Z f32 ULP, 0.0001 m).
The source inputs are the original authored face and actual candidate ground
vertices, not newly computed intersections. Total such quantization area is at
most 1e-5 of the actual authored tile shade area. Count, area, maximum width and
input ULP are reported. This is the agreed optional cosmetic-clipping policy,
not a relaxation of ground/support/collider integrity. No uncovered cell gets
an invented Y or nearest-surface fallback. Larger represented holes still refuse
the whole optional tile. Full original area equals covered plus the separately
reported collapsed and quantized areas.

The original strict f64-coverage and authored-face 32-candidate refusals remain
local evidence. They are not relabeled successful. The eventual visual gate is
ordinary TPV and pedestrian eye contact shade with no visible seam, plus normal
overhead policy and GPU recovery. No game/GPU, performance, complete Source
render-pass parity or full-world shade claim is made by this CPU checkpoint.

## Checked actual target

The existing genuine 2_1 route cache needs only the actual home ground owner.
The R1 probe finds 67,447 nonvertical eligible ground triangles. Its bounded
index occupies 3,237,624 bytes and charges 4,190,592 work units. The whole
166 authored faces become 226 native subfaces and 45,087 output vertices,
using 5,289,558 total work units. The retained output is 2,621,632 bytes;
combined output/source/index/scratch/64 KiB stack allowance is 6,354,840 bytes,
within 8 MiB. Weak-target inline allocations have a conservative allowance,
including the retirement case; shared live owner accounting remains separate.
World/chunk worker pins are 8,828,598 additional bytes. No unconditional nine
World pin occurs, and the actual resident plus these allowances fits the
unchanged native cache cap. The host must still reserve against all other
current residents/jobs, so this is not unconditional admission.

Original area is 340.31738464335103 square metres: covered area
340.3173816065426, exact collapsed area 6.758155313637039e-7 across 60 cells,
and quantization area 2.3609915837097945e-6 across 13 cells. The maximum width
is 4.126056546545199e-6 m; maximum actual local input ULP is
1.52587890625e-5 m. No uncovered area was filled. The actual probe retains
source/ground owners, validates resource/lifetime accounting and reports the
whole receipt. These CPU results do not replace the required ordinary Eye/TPV
visual and device-recovery checks.

## Retained renderer and worker boundary

The optional renderer bank uses the existing coherent Window cut frame, Stone
transforms and shared atmosphere. It adds no texture or frame uniform upload.
The black vertex-alpha Basic pass has DoubleSide, depth writes disabled,
Depth32Float LessEqual and the Source -2/-2 polygon bias into the same HDR/MSAA
scene. It is encoded after scene actors and before display grading/HUD, with
separate CPU encode timing. Ordinary overhead and underground views do not draw
it. Each of at most 49 sorted tile entries retains immutable GPU buffers and a
weak CPU receipt; visibility uses the actual camera and requires the actual
ready ground page. Existing constructors without the optional kit are unchanged.

Each non-Clone GPU Upload receipt binds its exact byte amount to the actual bank
owner. A surviving tile ticket does not authorize an old receipt after device
reset. The host charges shared fine GPU bytes before creation, releases only a
same-owner exact amount, and clears old receipts together with cache render reset.
CPU outputs survive that reset. The CPU owner-identity test is not a GPU run.

The native coordinator admits one optional cold job only while primary/other
fine jobs are idle; the integration contributes its pending count to the existing
shared worker admission. It finds real required owners and reserves their full
pin allowance plus the bounded preparation allowance before copying input or
allocating worker metadata. Worker inputs drop before output publication, and
its permit releases before the output's actual retained allocation/Arc header
is charged to the same cache. Cancellation, stale completion and shutdown retain
that permit until the actual work/event owner is dropped. A foreign/old key
cannot clear a newer pending job. Runtime and filesystem IO are host-owned.

For source replacement, capture OwnerStamp from the actual old PreparedTile.
Call State.before_replace(old,cache,renderer) BEFORE taking that payload or
replacing the base CPU/GPU totals. It invalidates affected shade rows using the
actual old World/Chunk Arc, releases old optional charges and cancels dependent
work. If a replacement already removed an old base, later reconciliation must
not subtract an old amount from a new base merely because its ticket matches.
The R1 upgrade owner must wire this pre-publication seam. No generic ownership
ledger or physics source change is introduced.

Focused checks pass for actual worker publication, CPU retention over reset,
pre-replacement release and final World reclamation, plus WGSL validation and
old-GPU-owner receipt rejection. Application hooks and ordinary visual/device
qualification remain the next integration gate.

## Application admission and qualification

The host uses the real Streaming cache and source-geometry revision. Its pending
job is included in existing primary/physics/fine worker admission; it allocates
no actor, clock or map demand. CPU completions and uploads are optional and do
not gate gameplay. GPU reset clears old upload receipts with Cache.reset_render,
while current CPU outputs remain retained for the new renderer. Actual ground
retirement/source replacement invalidates dependent output by World and Chunk Arc.

The optional shade output has a SEPARATE hard 3 MiB CPU allowance per tile,
including its Arc header. It is not part of, and is not certified by, the existing
96 MiB base PreparedTile/source-capture retained proof. The actual extra bytes
are charged inclusively under the unchanged 768 MiB global cache budget. Thus
Root's 24-group base of 99,325,422 bytes can have a shade aggregate above 96 MiB;
that base proof must never be reported as a whole-resident/auxiliary proof.
The smaller 15-group base remains a different qualified input. Status separates
base bytes, inclusive cache bytes and actual auxiliary bytes/cap. Pin+preparation
reservations share that same global budget; failure leaves the optional tile
unavailable. The 512 MiB shared GPU budget is unchanged and charged before buffers.

The runnable hooks prepare the kit cold with existing facade resources, run
owned cancellable jobs, expose status/capture diagnostics and use the same actual
SourceScene/camera/ground pages. Source f32 vertex data, support and R1 IR are
unchanged. No new asset/CLI flag or texture is needed. Ordinary visual and actual
device qualification remains Root-owned; CPU checks do not claim a submitted
pixel, GPU recovery, Source pass parity, FPS or release qualification.

## Ordinary route observer

The normal owned route accepts --foot-shade-check with a genuine on-foot noon
hand:1 seed and an actual facade cache. It audits the cache's original auxiliary
stream/hash and chooses its real nearby shade, then waits boundedly for that
whole 2_1 tile and its actual GPU bank. It captures TPV, ordinary pedestrian eye
and normal 100 m overhead views, restores the actual walker heading through the
same Eye controls, and continues the established Physical route. The existing
--device-loss and fresh-process path additionally check recreated submissions.
Other optional tiles' explicit errors remain in the receipt; submitted geometry
counts do not claim a particular pixel or close visual acceptance.

Example (Root supplies the frozen qualified candidate and genuine seed/cache):

```powershell
node scripts/rust-route-smoke.mjs --binary=ABS_FROZEN_EXE --seed-profile=ABS_NOON_PROFILE --facade-cache=ABS_CACHE --fast --fast-control-batch=6 --foot-shade-check --device-loss
```

The helper has CPU-only syntax/source-audit checks. Root owns game/device runs
and reviews contact alignment, readable shadow at Eye/TPV, overview policy and
recovery. Result/failure records retain source audit, observer SHA and receipt.
This adds no actor warp, geometry injection, HUD hiding, performance or audible
claim.

The same actual 2_1 ordinary non-R1 ground profile also passes whole-tile CPU
preparation: 166 authored faces, 253 native subfaces, 40,065 output vertices,
3,789,397 work units, 5,493,496-byte preparation allowance, 6,309,738-byte genuine
World/chunk pins, no collapsed or quantized skipped cells. That is a separate
profile from the R1 figures above, not a basis to claim device equivalence.

## Connected native qualification, 1 December

Receipt `rust-playable-route/1796157298658-24068` passes on immutable
`f2bfed07` (source `08e5195d`). Five selected actual shade Eye/TPV/normal
overhead, GPU-recreated TPV and fresh-resumed TPV images were reviewed. The
authored wall-foot band follows the visible paving; no missing ground or visible
shade seam appears in these views. Normal overhead excludes the shade. This
does not qualify the still-plain ground materials or local lighting/shadows.

Actual ordinary Home2_1 publishes 253 subfaces/40,065 vertices, 2,621,648B CPU
and 801,300B GPU. Its base126,437,762B plus shade is129,059,410B; that is
inclusive cache accounting, not a96MiB whole-resident claim. The actual global
CPU charge428,927,561B stays inside the unchanged768MiB budget. No authored
source data, ground geometry or collision IR was changed.

The neighboring2_2 optional shade explicitly refuses `preparation: Limit`.
That tile remains unready and submits no shade. The observer targets the whole
genuine Home tile; its success is not whole-route/full-city shade coverage.
The refusal and source/observer hashes remain in the receipt for diagnosis.

Ordinary walking, timed entry/exit, streamed Physical2_1→2_2 return,
pause/settings, GPU recovery and save/fresh resume pass. Every physics step
remains1/60s: the receipt records12,990 completed steps and216
simulated seconds in9.658 command seconds, about22.4×. Capture/setup time is
excluded; this muted correctness run qualifies neither audio nor frame times.

### Neighbor preparation refusal (ordinary profile)

The actual Home `2_1` route was visually qualified separately. Neighbor `2_2`
remains explicitly unavailable: it needs the actual `2_1` + `2_2` ground owners,
115,297 indexed triangles and a 5,534,456-byte index (7,228,658 work units).
With the actual source/output reservations, only 5,264,000 bytes remain for the
index; reserving another 1,844,832 bytes over 3,689,624 bytes refuses before
clipping. The whole-job 8 MiB cap is unchanged. This is a whole optional-tile
refusal, not proof of missing ground, a partial decal or a GPU failure.

The existing ignored probe accepts `SOP_FOOT_SHADE_TILE=2_2` and
`SOP_FOOT_SHADE_PROFILE=ordinary` to reproduce that refusal. Local evidence is
`.codex-attachments/asphalt/shade-2_2-refusal.json`; the temporary diagnostic
print was removed. No geometry, support, physics or resource limit changed.
