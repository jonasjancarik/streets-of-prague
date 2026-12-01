# Render-only ground provenance

This prerequisite marks the actual final level-zero render producers as
GroundBase, GroundOverlay, GroundKerb or GroundTread. Untagged legacy geometry
remains Opaque and is never inferred to be ground from colour or normals. The
roles are independent of material, visibility, collision, support and R1 IR.
They do not change positions, normals, paint, UVs, winding or triangle order.

`Mesh.render_roles` stores sorted, nonoverlapping vertex ranges. Producers mark
completed meshes after their stair cuts and before append. Source tunnel cuts
propagate the role of each actual input face. Role ranges' heap capacity enters
World and stair-preparation accounting. They are validated before partitioning;
invalid or overlapping ranges are refused. Stair replacement accepts only its
existing untagged inputs; producers mark its completed output afterward, so no
role silently disappears through that transformation.

Spatial partitioning keeps its original visibility/material/cell key and source
face order. It splits a batch only at a role boundary, preserving the original
unrolled vertex bytes and order. The existing per-face reference storage becomes
an equally sized source-index word; no per-triangle role array or copied ground
geometry is added. Each immutable Chunk carries its actual uniform role. Its
inline size remains covered by the existing chunk-capacity accounting. Old
constructors and renderer paths use the Opaque default for unqualified geometry.

These markers are not a collision or support receipt. They do not lower or
classify collider geometry, change collector calls or relax physical caps.
They are a prerequisite for the separately admitted cold conforming FootShade
decal, which must additionally prove whole-footprint coverage, actual level,
highest visible surface, source/map ownership, limits and ambiguity handling.
No FootShade draw, changed ground depth pass, game/GPU or performance claim is
made by this role-only checkpoint.
