# R1 source collision capture

This opt-in CPU checkpoint connects the actual Ujezd lattice producers to the
sealed `physics_source::Prepared` IR. It does not activate Rapier in the game.
Native scene/stream residency, knock consumers and bin pose publication follow
this checkpoint; the private native foundation remains separately checked.

`TileBytes::build_with_sources_and_coverage_and_bins_and_physics(index, sources,
coverage, catalogue, capture_physics, cancelled)` preserves the existing entry
points, which delegate with `false`. `PreparedTile.physics` is `Ok(None)` when
unrequested, `Ok(Some(Arc<Prepared>))` only after all kinds finish, or an explicit
error for missing/unsupported source preparation. The IR retains the same World,
index and digest identities beside World; it is not embedded inside World.

The initial implemented producer scope is at most 250m lattice tiles without
bridges/tunnels. TIN and structures remain explicitly unsupported. Actual
`roads` and `areas` objects are mandatory; serde defaults cannot certify missing
kerb inputs. Those preflight errors retain the ordinary World/chunks and a
physics error. An error after capture starts aborts the unpublished tile job.

IPR is captured from the pristine cm payload before facade replacement. Terrain
and roads use the existing terrace arrangement/edge-height producers with direct
f64 triangle visitors. Stairs share their actual face/winding decision before
Float32 storage. Retaining faces/parapets and garden walls share their existing
producers, including intentional source Float32 boundaries in garden walls.
Overhead door covers are presentation only and are excluded from solid walls.

Kerbs use the existing source-qualified Canvas coverage/chamfer/fade raster.
`ground.ts` edge selection adds its distinct 2px/m, +1-pixel mask; it does not
change the kerbDrop kernel. Real road/sett/parking/trambed surfaces are lowered by
the source street-depth function. The opt-in World retains that raster and uses
the actual bilinear drop for ground support. Kerb tops and two-sided faces keep
source dimensions, order, granite color and front-wall/back-up normal policy.

The source ground-layer priority is applied in f64 with the existing indexed
retained-span arrangement, including holes and the actual tread/nose union.
Terrain is removed under higher-priority roads and kerb tops; each road polygon
is removed under later source layers. The same final triangles produce both IR
and native render surfaces, avoiding an unlowered solid plane above the street.
This does not claim that a triangle surface and the source bilinear support
sampler are identical at every interior point.

Preparation is cold and bounded. R1 capture limits are 262,144 vertices and
triangles, 32MiB IR capacity/overlap, 131,072 temporary f64 triangles per drape
batch, 4,096 coverage triangles, and a shared 100M coverage-work limit. A mask
has an 8MiB limit including its borrowed input; its scratch is reused within a
batch. The three output meshes each cap 16MiB, with explicit capacity checks
before allocation/growth. R1 stairs have a 32MiB combined producer bound; default
stairs retain their existing 128MiB bound. Kernels check the tile cancellation
callback at producer/batch/triangle boundaries; existing bounded triangulation,
chamfer and arrangement calls are not asynchronously interrupted internally.
These are logical buffers/work bounds, not process RSS or allocator metadata.
Existing tile/metadata budgets remain separate and shared owners are not charged
again through the IR. Streaming must reserve cooking/capture preparation before
admitting the R1 worker; final tile bytes include the IR and retained kerb raster.

Actual 2_1 includes four stair flights, eleven terraces and twenty walls. The CPU
check requires all seven present solid families (including pristine buildings)
and positively absent bridge/tunnel kinds. It also checks missing road inputs,
actual clipped edge-tile bounds, f64 holes/interpolation/cancellation, and the
unchanged source raster and stair factory checks. No live visual, collision,
sleeping-support, GPU or performance qualification follows from these CPU tests.
