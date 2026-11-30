# Landmark roof support preparation

`sop_world::landmark_roofs::LandmarkRoofs` prepares CPU support queries from the
existing static landmark GLBs. It preserves the actual selected scene, node TRS,
indexed/interleaved geometry, normalized I16 positions and Float32 world triangle
expansion. The eight custom overrides use the source geographic origins, axes,
elevations and local map projection. Survey meshes retain their authored placement.
No model, texture, manifest, footprint or pipeline input is rewritten.

Each primitive keeps its own source Double transformed bounding box before
querying its prepared upward triangles. Combining only the rounded Float32
triangles would admit points outside the source box. Authored normalized bounds
are scaled without clamping, while vertex reads clamp SNORM -32768 to -1, as
Three's GLTFLoader and BufferAttribute do. Transform arithmetic follows Three's
compose, matrix multiplication and point application order.

The admitted profile matches the current survey and custom files: embedded GLB,
rigid triangle meshes, explicit TRS nodes, F32 or normalized I16 positions and
ordinary unsigned indices. Matrix nodes, skins, morphs, sparse/compressed/extended
geometry, unknown required extensions, invalid ranges, cycles and multiple parents
are explicit errors. They do not become empty roof coverage. Image and material
decoding is outside this CPU geometry preparer and does not certify visual readiness.

Input bytes and aggregate expanded positions are each capped at 64 MiB; JSON is
capped at 4 MiB, hierarchy depth at 128, nodes/parts at 4,096, views at 4,096 and
accessors at 8,192. The complete retained surface index is capped at 64 MiB and
reports its vector capacities and conservative tree-node allowance. Preparation
also temporarily owns the parsed JSON, node visitation data and one expanded
primitive. A worker admitting it must charge these costs to its own job/cache
budget. The largest retained asset in the current corpus is 1,369,504 bytes.
Prepared queries allocate and free nothing and own no live tile references.

`node scripts/rust-reference-landmark-roofs.mjs` runs the actual installed Three
GLTFLoader and `src/roofSurface.ts` lookup on 14 centrum survey files, eight actual
custom overrides and four synthetic interleaving/hierarchy/reflection/SNORM cases.
It executes the actual custom placement function with texture loading and material
decoration bypassed. These do not affect geometry, bounds or the queried surface.
The fixture records source/asset hashes, all 41 mesh bounds and 41,478 source queries.
The Rust comparison matches every finite height exactly, preserves absent heights
and counts zero query allocations/frees. Malformed profiles and resource limits
are checked separately. World Clippy and Wasm checking pass.

This is a prepared support component, not complete native roof coverage. Worker
selection, custom-load failure fallback, cross-tile landmark ownership/revisions,
generated IPR/OSM roofs, stairwell glass, facade steps, render admission and the
complete movement probe lease still need integration. The existing native
`rooftop_at` cannot use this module's presence to claim those inputs are ready.
