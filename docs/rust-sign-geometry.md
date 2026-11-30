# Source sign CPU geometry packets

`sign_placement::geometry::prepare_packet` borrows an actual `parking::Committed`.
The committed catalogue, input snapshot and delivered point/direction arrays are
private with read-only getters. They cannot be swapped independently. Preparation
retains both snapshots; `Packet::belongs_to` compares their exact private versions
against a committed receipt. The caller retains its original receipt on failure.
Packets also retain the actual graph batch until their input snapshot is dropped.
The existing explicit input retirement/graph release protocol still applies.

`RecordedPacket` is a separate manual/reference type. Its factory accepts existing
`WorkerInput`, and its explicit absent-ground factory models the source branch.
Neither creates `Packet` or an authoritative origin. No manual packet becomes a
native receipt. CPU data validation does not establish native rendering readiness.

Both paths call the existing placement/worker implementation once. The internal
`worker::prepare_in` shares the same cumulative budget with geometry. Traffic
standing/grouping, direction/gantry placement and the final Float32 post-height
requery keep their source order. Geometry reads that owned metadata and performs
no additional world query. The complete direction layout, including faces of
rejected signs, remains in `PacketData::worker().directions.layout`.

Each optional mesh publishes immutable source nonindexed Float32 positions,
normals, UVs, linear vertex colours, posts, post parts, ranges and wall-mount rows.
Its bounding sphere follows the actual `signMesh` CPU prefix. Range starts/counts
are derived from emitted accepted parts. Board legs share one range. Gantry
geometry has an actual range while its fixed post parts remain -1. Wall-mounted
parts have geometry/ranges/mounts but do not become knockable worker posts. Every
nonfixed worker group must resolve to a real packet range. No actor IDs, virtual
vertex spans, population registration or loose-body movement are introduced.

The builder preserves every source back, folded rim, clamp, wall arm, eight-sided
capped post, six-sided open tube, footing, truss chord and alternating brace. Lit
crossing boxes retain their thick, two-sided faces and mirrored back UVs. Left
arrow polygons retain the source starting vertex and fan order. Count and emit
passes use the actual gantry `x += 1.4` loop, not a rounded brace-count surrogate.
They stream into exactly reserved final arrays, avoiding separate full local and
merged attribute copies. Source finite and nonfinite values remain CPU data;
`validate_native_data` refuses unsupported numeric results without dropping parts.

Three.js **0.187.0** Float32 checkpoints are explicit. Boxes first become Float32,
then translate. Tubes become Float32, apply a quaternion/normal matrix, then
translate and normalize normals again. The source `SignParts.tri` repeats the
first primitive vertex normal for its triangle. Custom post/plate values first
round at the source attribute boundary. Final placement applies source rotationY,
position `(x, z - .02, -y)` and inverse-transpose normalized normals, then rounds
again. UVs and colours follow their own source attribute conversion. The source
linear palette uses f64 Three colour arithmetic, rather than the generic world's
f32 conversion. Matrix/vector arithmetic, signed zero and source operation order
are retained; no fitted tolerance is used.

Traffic atlas requirements retain the actual immutable catalogue snapshot.
`compatible_prefix` means the same private catalogue/asset owner, fixed columns
and a sufficient appended-name prefix. An unchanged name length may reuse its
recipe despite a new metadata revision. A newly extended prefix can serve an
older packet, and a foreign owner cannot. Direction atlas keys are private Arc
identities tied to the exact packet/layout; equal-looking labels from another
packet do not authorize a texture. Compatibility establishes only CPU recipe
ownership, not pixels, fonts, material, upload or GPU readiness.

The shared budget remains 128 MiB, 100 million charged work units and four million
actual placement-provider calls. The geometry caps are one million total vertices,
65,536 parts, 65,536 mounts and four million primitives. All range integers remain
exact in source Float32 metadata. Visible committed/manual inputs, worker/layout,
catalogue/recipes, exact counting, final 11-float vertex attributes, metadata and
primitive scratch share one budget. Counting and emission must agree. The budget
checks cancellation before work, layout preprocessing and allocation/growth;
provider order is unchanged when not cancelled. Cancellation returns its own
error, while unavailable provider data remains a provider error. Every failure
discards fresh buffers and preserves the committed receipt and authoritative owners.

`scripts/rust-reference-sign-geometry.mjs` executes actual game and Three geometry,
the actual `signMesh` CPU prefix, and actual `SignFalls.addTile`/`knocked`/`start`.
A read-only observer records the original launch boundary; registration/release
and launch sinks do not pretend to implement actors. The 129 cases include all
prior direction/traffic cases, all traffic shapes, wall arms, lit boxes, fractional
and arm/full gantries, source height guards and zero/negative panel spans. Every
attribute bit, post/part/range/mount row and bounding sphere matches across 172,320
vertices and 563 real parts. The 499 actual SignFalls groups select the exact
source position/normal slices, including paired board legs. The decoded fixture
is 28,832,112 bytes with a 64 MiB inflation bound. Scoped allocation tests peak at
894,558 new bytes versus a maximum charged 903,456 bytes. The representative bound
job emits 888 vertices with 4,033 charged work and a 52,488-byte admission frontier.
These are CPU correctness/resource checks, not device performance measurements.

Three-derived source paths/hashes are recorded in
[sign-geometry-sources.json](../rust/third_party/three/sign-geometry-sources.json).
The existing complete [MIT notice](../rust/third_party/three/LICENSE) applies.
No JavaScript/Three shipping runtime or new dependency is added.

Native activation still requires actual effective placement providers, traffic
base/emissive canvas pixels and fonts, complete direction atlas pixels, source
material/cutaway/lighting behavior, GPU pipelines/uploads/device limits and live
post ownership. No atlas is downscaled or replaced by a placeholder. Recorded
`mountOnWalls`/`wallAlong` math is source-qualified; native mounting still
requires the source's effective rendered `[iprArrays, roofArrays]`. Landmarks are
not that input.
No native/main/lib wiring or device/GPU run is included here.

Recorded-only exact source wall redraws and triangle queries are documented in
[rust-sign-mount.md](rust-sign-mount.md). They retain immutable packet/wall revisions
and do not add a native wall-mount entry point or certify effective wall arrays.

Source-only complete RGBA/font/layout/lifecycle reference work is documented in
[rust-sign-atlas.md](rust-sign-atlas.md). It introduces no native atlas reader or
texture/material readiness receipt.
