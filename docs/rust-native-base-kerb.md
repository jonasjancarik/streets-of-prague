# Native Source base-city granite kerbs

This slice keeps the existing Source physical faces, normals, winding, terrain height and priority order. It adds the missing Source `surfaceRibbon` seeded cumulative line-distance attribute to both tops and down-faces, carries that scalar through the shared cut/refine/conform kernel, and selects the genuine granite-kerb material on normal and primary pages. It adds no collision owner or mover.

The original f64 callback compatibility paths discard only the new attribute. Tops retain right-side then left-side Source ordering. Down-faces retain both authored orientations: the street-facing wall normal and pavement-facing up normal. The Source small-depth face rule remains unchanged. Clipped top attributes refer to the original input triangle; there is no nearest-segment projection or world-axis substitute. Exact indexed render seeds include the scalar bits in the otherwise fixed +0 vertical key word, so different Source UV seams remain distinct.

`KerbStone` is append-only material 29. The existing 44-byte vertex layout carries the along distance in UV.x. Existing opaque/depth-writing asphalt-family pipelines 22/23 use the shared Source Standard lighting, granite joints/arris/lean/grain, independent Look low-detail grime, Close relief, paved wet/snow, mirror, sun and lamps. Tread 28 and paint families 25–27 keep their previous behavior. No frozen private shader file, group layout, texture, uniform, clock or actor count changes. Whole Look and presets remain unqualified/gated.

The actual existing kit prepares, acknowledges and recovers these pipelines with its material resources. Streaming still owns same-Cache admission and atomic publication for each page: a candidate does not become current before all geometry/material resources are ready. Cancellation/epoch loss retain the previous accepted page through the existing publisher. This does not claim global atomic replacement of all pages.

## Resource invoice

- Source attribute table and simultaneous current/growth ordinal tables: at most 884,832 bytes, prepaid before allocation. No retained duplicate deindexed mesh.
- Optional f64 scalar input: at most 1,048,576 bytes at the existing 131,072 seed-vertex limit, included in the existing 128 MiB subdivision child guard. The kernel accounts for its derived attribute allocations; input/table/output overlap and the real worker tail remain checked.
- Exact bounds-cache construction and query work, index initialization/probes, along interpolation, shared refinement/cut/conform and final emission remain charged to the unchanged Source-ground work limit. Explicit quality physical capture uses the same immutable bounds; unrequested physical geometry remains the old single traversal.
- Three shader-source copies total 48,000 bytes for the shared avatar closure, surface sheen and kerb source, plus four actual tread/kerb pipeline handles. Compared with the prior tread slice, shader copies add 7,881 bytes and two pipeline handles. Actual driver allocations remain opaque and are not represented as a measured GPU-memory saving.
- Zero new textures, uniform bytes or bytes per existing GPU vertex. Material range headers/chunk partition and normal old/new/Queue geometry remain charged by the existing page budgets. The World-tile GPU cap stays 512 MiB; this is not an enforced cap on every external renderer bank.

## Focused acceptance

The existing actual 2_1 kerb input test checks Source seeded distance, finite attributes and callback geometry/normal agreement. The existing whole actual 2_2 capture compares default physical f64 receipts against explicit 2/8 and 4/8 requests, and checks material-29 finite/nonconstant UVs. Existing actual Source shader assembly includes `fs_kerb_stone` and `surface_kerb_height`; tunnel fallback/material census covers all 30 material IDs.

The existing ordinary stair scenario extends `node scripts/rust-stairs-smoke.mjs --surface-sheen --noon --binary=PATH` with a pedestrian look at the genuine nearest sett boundary [0.23168243352018453,34.02987282763062] from the unchanged cold foot [-0.5,34]. It requires actual material-29 drawing with zero generic fallback, then reuses normal stair walking, Eye/TPV/top, Close relief pointer/persistence and one paused same-body/clock GPU recovery. It never places a body or injects a camera matrix.

Parser/Node syntax checks are lane evidence only. Coherent declarations, actual whole Source preparation, shader execution and ordinary device appearance remain Root gates. The earlier failed physical/render work-limit receipts stay failed. The bright white edge in the actual litter-footway image is not declared repaired by a new material: the existing actual station test has a separate owner-ray probe, whose result must identify the actual family/normal/overlap before any geometry correction.

## Paused CloseRelief edge follow-up

R83 `1796473008049-30996` passed its ordinary walk, settings and recovery.
The identical paused `granite-relief-on-eye` and `granite-relief-off-eye`
views exposed a thin bright edge only with relief. The Standard surface
closure omitted Three's `getGeometryRoughness`: it now adds derivatives of
exactly the geometric view normal to the material roughness, as the existing
avatar/formed Standard closures do. Rail/deck and actual city kerb/treads use
that same operation, evaluated before material/cutaway branches.

Source's pavement-facing vertical kerb intentionally carries an UP shading
normal. Its unparametrized bump basis can therefore be singular. Only when
its determinant is within eight f32 epsilons of perpendicular to the actual
face, the shader keeps that unchanged authored normal. Defined bases retain
the identical height/gradient operation. This is intentional singularity
handling, not normal smoothing or a geometry/relief reduction. No vertices,
UVs, collision, density, material family, texture or binding changes.

The existing assembled Naga family check covers the changed closures and
checks both hooks. Parser/source checks pass in the lane; authoritative
Naga/compilation and the same paused view comparison remain Root's next
combined candidate gate. No claim that the captured artifact is visually
resolved before that comparison; the accepted R83 lifecycle is reused.
