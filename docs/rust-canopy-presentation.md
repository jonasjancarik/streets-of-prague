# Source canopy presentation

`sop_world::models::Parachute::new()` reproduces `src/parachute.ts`: seven inflated
cells, 28 nonindexed triangles/84 wing vertices, flat normals, alternating orange
cells and a pale center, plus four line segments/eight cord vertices. Colors use
the source sRGB-to-linear conversion. The wing is double sided and lit with the
renderer’s current ambient/sun approximation; cords are unlit. Full source lights
and the source wing's cast-shadow flag still need their renderer passes.

The native host awaits `Renderer::prepare_canopy()` before readiness in both
bounded and streamed entry points. It prepares both vertex buffers, the pose
uniform, one binding and two pipelines while the canopy is hidden. No asset read,
geometry construction or explicit GPU resource creation occurs on deployment or
subsequent pose/visibility updates. Internal queue staging behavior is not a
zero-allocation claim.

Root extraction owns a separate fixed optional canopy packet; this adds no dynamic
city actor identity. `Renderer::canopy_pose(Some(model))` accepts its final affine
render matrix and uploads one 112-byte model/inverse-transpose-normal uniform.
`None` hides the prepared canopy and sends no pose write. Invalid/nonfinite/
singular transforms fail. The normal transform preserves the nonuniform inflation
scale. Source hierarchy is heading * body translation * Euler XYZ body rotation *
canopy scale. The canopy is a body child and does **not** inherit the figure's base
scale; root applies body pose to the figure separately. Visibility/flight state
transitions remain owned by gameplay/extraction.

The three retained GPU buffers total **4,160 payload bytes**, including the uniform.
`retained_canopy_buffer_bytes()` reports them separately, and total retained buffer
accounting includes them. Pose upload diagnostics record 112 bytes/one write for a
visible update. The same resources remain while hidden, opened, inflated and
landed; the integration owner must confirm resource stability on the actual device.

`node scripts/rust-reference-canopy.mjs` calls the actual source procedural function
and Three hierarchy/normal-matrix code on CPU. Its fixture records all positions,
normals, linear colors, material/topology flags and twelve heading/body/harness/
inflation transforms. Rust matches geometry and transformed wing/cord positions
and normals within 2e-5, including reordered/repeated transforms. Naga validates
both shader entry points and the 112-byte uniform layout. The first and 2,048
reordered inflation transform constructions allocate zero CPU heap objects.

CPU/component checks do not validate an actual graphics pipeline, line rasterization,
render lighting, body attachment readability or release/stage acceptance. Root
keeps deployment gated until native checks show the actual wing and cords in TPV,
overhead and eye-height views, then enables the already-ported flight behavior.
No GPU or performance run was made in this worktree.
