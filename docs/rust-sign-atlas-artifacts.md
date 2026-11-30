# Local whole-atlas CPU requests and binding

`sign_placement::geometry::atlas` is a bounded CPU **local source-reference** path.
It adds no native game/font/GPU readiness, runtime JavaScript bridge, main wiring,
font redistribution or new dependency. Unknown whole runtime recipes return
`MissingArtifact`; this two-artifact version does not establish runtime coverage.

The profile is sealed in `atlas/local-profile.json.gz` with a fixed SHA256 and no
public constructor, caller-defined profile or readiness flag. It derives from the
qualified source atlas reference: actual factory/HTML/Three hashes, Chrome binary
and version, 532 font-file hashes, OS/Canvas environment and material defaults.
It contains metadata only, no font binary. The scope remains local source reference
and explicitly does not authorize font distribution or game/GPU readiness.

`AtlasRequest::prepare` borrows an `Arc<geometry::Packet>` produced from actual
`parking::Committed` data. Failure preserves the caller's packet. Certified absent
traffic/direction mesh roles return `None`; unavailable artifacts are a distinct
error. Requests retain the actual packet/catalogue/input/graph snapshots. They
have a private Arc identity; serialized numeric tokens cannot replace it.

The binary request uses `SOPATRQ1`, version 1, the sealed profile fingerprint,
required-role bits, exact traffic names/fixed columns and the complete ordered
source direction inputs, full face metadata and rectangles. Text is length-prefixed
UTF16LE; f64 stores preserve their IEEE bit patterns. JSON surrogate conversion,
normalization and guessed default labels are avoided. Count/write passes reserve
exact descriptor space before publishing. Faces rejected by placement remain in
the layout; the fixture includes an explicit NaN-height region rejecting a blank
second face while its badge/layout still reaches the genuine source factory.

Build-time reproduction from the worktree root (explicit absolute output paths
are recommended):

```
./scripts/rust.ps1 run -p sop-world --example sign_atlas_requests --locked --offline -- <request-directory>
node scripts/rust-build-sign-atlas.mjs <artifact-directory> <request-directory>/base.req <request-directory>/grown.req
```

The example constructs real graph batches, source-reader assets, catalogue/input
owners, committed parking results and geometry packets. Its empty road/building
scene and explicit height field are complete synthetic test inputs, never native
missing-data fallbacks. All graph receipts are retired/released after requests
are dropped. The producer version requires exactly two complete requests; larger
jobs are refused whole rather than truncated.

The offline writer verifies the sealed source/font/browser/Three/environment
profile, then executes original TypeScript `signMaterial`, `signIndex`, Canvas
helpers and the direction factory Canvas prefix. It recomputes and checks the full
source layout against the request before drawing. Two fresh owned Windows-hidden,
sandboxed, GPU-disabled Chrome processes must agree on complete RGBA and source
append/lifecycle observations. No source font is overridden and no game is run.
Only after that qualification does the writer generate artifacts and the private
`local_index.rs` request/artifact fingerprints. No public/runtime registry mutation
API exists. `scripts/.gitattributes` keeps the fingerprinted writer byte-stable.

The two actual packets grow the source catalogue from one name to three. The
original source keeps the same material, disposes both old maps, redraws both
complete atlases and retains ten columns / 1280×1280 traffic dimensions. Tests
compare the old stop cell at the same position byte-for-byte, prove the grown
atlas serves the older private-owner prefix, and refuse using old pixels for new
names. This is complete whole-atlas reuse, not cell stitching. The independent
source reference already proves integer translation can change pixels.

Artifacts use `SOPATLF1`, version 1, profile/writer fingerprints, the exact echoed
binary request and fixed ordered image roles. Each image has checked dimensions,
RGBA/gzip lengths, pixel SHA256 and a closed independent gzip member. Output is
straight-alpha, top-left, sRGB RGBA8. Before inflate, decode requires a private
catalogue entry and its **whole encoded artifact SHA256**; a self-authored payload
cannot authorize itself with matching-looking dimensions or self-declared hashes.
It then validates full descriptor/profile/roles/dimensions, gzip CRC/length/EOF and
actual decoded pixel fingerprints. SHA is the existing shared canonical asset
helper, with unchanged NIST/Node vectors; it is not a general cryptographic API.

`AtlasCandidate` retains its exact request identity. Binding to another request
returns the intact candidate with `ForeignRequest`. `BoundLocalAtlasPixels` retains
actual packet ownership and exposes only local CPU data. Traffic access requires
the real private catalogue/asset owner, fixed columns and sufficient actual
append-only prefix. Insufficient prefixes return `InsufficientPrefix`; foreign
owners return `ForeignPacket`. Direction access requires the actual private
`DirectionAtlasKey`, even for value-identical layouts from another packet.

Limits remain shared 128 MiB / 100M work, with descriptor 32 MiB, artifact 64 MiB,
4096 dimensions, 8,388,608 pixels/image, 16,777,216 pixels/bundle and 8M UTF16 units.
The retained packet/profile/descriptor, borrowed encoded bytes, output buffers,
metadata, fingerprint passes and conservative 128 KiB inflater scratch share the
budget. Input dimensions/counters are checked before image allocation. Atomic
pool reservations include in-flight output/input/scratch, so concurrent decodes
on one request cannot hide allocations. Temporary reservations shrink only after
inflaters are dropped; retained image data stays charged until actual final drop.
The request's creation limit also bounds its lifetime pool. Borrowed encoded input
remains caller-owned; the preparation peak includes it, retained-data reporting
excludes it after the call.

Cancellation is checked per descriptor field/unit, budget growth and 16 KiB
inflate chunk, and before/after each bounded allocation-free SHA pass. One hash
pass is the maximum uninterruptible segment (encoded cap 64 MiB / image cap
32 MiB). Failed/cancelled work drops fresh buffers without changing request or
packet state. No world-provider callback, GPU install or partial publication is
introduced. The separate source writer documents its bounded owned-data model;
browser/Skia/font/protocol/parser/GC internals are excluded reference scratch,
not a whole-process or native runtime memory/performance claim.

Integration checks cover genuine artifact/request bytes, Czech UTF16, complete
rejected-face layout, source prefix growth, mismatched bytes, absent/missing roles,
foreign requests/packets, actual private direction identities, lower device limits,
exact byte/work frontiers, cancellation, concurrent reservation, allocation
cleanup and deferred graph retirement. Current local decode charges 13,668,448
peak bytes / 40,377,951 work; measured fresh allocation peak is 13,494,560 bytes.
These are CPU correctness/resource checks, not frame-time measurements.

The artifacts are 23,760 and 29,726 bytes. The source request descriptors are 391
and 461 bytes; the sealed compressed metadata profile is 27,129 bytes. Production
font/artifact release policy, all other runtime/permutation recipes, actual native
world providers, texture upload semantics, material/cutaway/lighting/pipeline
preparation and native rendering remain separate explicit gates. A caller cannot
upgrade this type to game/GPU/font readiness by passing a boolean or numeric ID.
