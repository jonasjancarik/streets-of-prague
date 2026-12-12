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

## Immutable chunk owner prerequisite

PreparedTile now retains its final chunks in one Arc<Vec<Chunk>>. Cloning the
owner pins the original arrays; no vertex/index data is cloned. This is separate
from the World Arc, and a replacement chunk Arc is a different identity even if
its tile ticket and World are unchanged. Optional workers must validate both.
The residency cost includes the actual Arc header and Vec header, in addition
to the existing Vec capacity and every chunk's vertex/index capacities. Allocator
bookkeeping is not claimed as application payload.

The cold world pin allowance includes the retained World, its inline size,
World Arc header and the existing conservative 16x decoded-metadata allowance.
The chunk pin allowance includes the exact immutable chunk allocation. Shared
MapIndex is excluded; its host ownership remains unchanged. A worker reservation
must charge these retained owners plus its scratch before dispatch, so tile
retirement cannot make worker-held data uncharged. This API does not itself
dispatch a worker or certify a shade cohort.

The actual existing 2_1 route probe passes for ordinary and opt-in R1 builds.
Ordinary World/chunk pin allowances are 2,257,750 / 4,051,988 bytes; R1 allowances
are 3,257,862 / 5,570,736 bytes. Original geometry, support and source digest are
unchanged. The focused lifetime check verifies original vertex pointer identity,
independent World retirement and final chunk reclamation after the last worker
pin drops. Whole-footprint neighbor selection and shared-budget admission remain
required for the subsequent decal job; these one-tile figures do not assert that
all nine neighboring residents are affordable.

Existing direct navigation fixtures retain their actual decoded metadata bytes
and construct WorldPin::prepare from the real produced World. Its private byte
value cannot be supplied as an arbitrary ready receipt. The two empty fixture
chunk vectors use their genuine empty Arc owners. This fixes all-target callers,
not only the production native binary.

## Tile borders

R324 4e751c6b0 and R325 936a96287 close small vertical gaps at road and terrain tile edges after bore cuts. The original ground, collision and support faces stay unchanged. R324 strict failed on constant-size slice iteration. R325 uses typed triangle groups. See .codex-attachments/r324a.log, r324b.log, r325a.log and r325b.log. Both original TINs disagree by 7.529 mm at x -4056 on the 53_57 and 53_58 boundary. All eight inspected refined edges remain at the same coordinates. The new faces descend 20 mm and retain material, UVs and visibility. At the identical estate camera, 115 of 600 pixels exceeded blue 75 in R323 and zero in R325 (r325-estate-border.json). The line was also absent on fresh reload. Paving specks within the square and along the starter curb remain open.

[Estate captures and receipt](evidence/rust-rapier-r2-smoke/1797076148908-3856/result.json). For rows 520 through 639, sample the five columns centred on round(503 + 0.47 × (row − 520)) in r1-cold-third.png. Compare R323 1797074908957-9756 and R325 with the same camera. Peak blue fell from 193 to 54. This local comparison does not bound other tile height differences.
