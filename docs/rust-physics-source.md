# R1 authoritative world geometry receipt

This leaf prepares **source inputs**, not Rapier colliders. It adds no Main,
streaming, tile-builder or renderer consumer. Native driving remains the current
interim implementation; neither a loose-body contact nor a performance gain is
qualified here. The plan's R1/R2 decision supersedes permanent legacy physics.

`physics_source::Collector::new(index, tile, source_digest, bounds, Limits)` is
worker-local. Root supplies the actual `TileBytes::source_digest()` receipt from
the encoded metadata/height/IPR/TIN/levels payload, never a hash inferred from
mixed render geometry. `with_cancellation(&cancelled)` borrows the existing
worker callback and polls it on capture/closure/finish; it cannot escape into the
owned Prepared. Any capture/resource/cancellation error poisons the collector,
so retry cannot publish a successful partial geometry set.

`triangle(Kind, Provenance, level, Role, [[f64;3];3])` receives authoritative
**unlifted f64 [east, north, height-relative-to-map-reference]**. All geometry is
retained at that precision, original winding and source level; no render mesh,
raster boxes, flat-floor fallback or LOD geometry constructor exists. Known
degenerate faces remain recorded/countable rather than being silently dropped;
terrain requires at least one nondegenerate support face. The backend must make
its own explicit degenerate-face admission/cooking decision.

Kinds are Terrain, Road, Kerb, StepWall, SurveyedStair, Building, Barrier,
BridgeDeck/BridgeWall and TunnelFloor/TunnelWall/TunnelRoof. Closed provenance
distinguishes actual TIN from lattice and rejects wrong-kind assignments. A
declared TIN tile cannot be relabeled lattice. Parts group only by the actual
kind/provenance/level/role tuple. `Role::Solid` includes structural road/support
faces. `RoadOverlayTerrain` is explicitly **non-solid**, only permitted for level
zero Road, and requires authoritative completed terrain coverage: the producer
must actually prove that its road geometry duplicates represented support. It
must never be used to hide a missing physical road/kerb/bridge surface.

Every kind begins Missing. Producers call `complete(kind)` only after the actual
whole producer succeeded, including genuine zero geometry. `absent(kind)` means
positively absent source input, never unprepared data. `finish(actual_world_arc)`
refuses any Missing kind and also refuses SourceAbsent where bound World metadata
contains roads/kerbs, flights, terraces/water steps, barriers or bridge/tunnel
structures. Structures must have actual prepared declared-level inputs. These
checks do not replace the real producer's completeness/readiness responsibilities.

`pristine_ipr(uncompressed_bytes, &IprCounts)` is the only Building input. It
validates the original header/counts/length and reads original centimetre words
directly into f64 before any façade replacement or render float packing. Its
counts must match the bound actual World metadata. IPR height already uses the
map reference; it is **not subtracted again**.

Prepared retains the actual `Arc<MapIndex>` and single-tile `Arc<World>`, tile,
source digest, map coverage bounds, immutable layers and diagnostics.
`check_world(index,world,tile,digest)` checks Arc identity and matching provenance;
the native owner separately verifies its current generation Ticket at install.
Store `Arc<Prepared>` **beside** World in PreparedTile/streaming payload, never
inside World (which would form a cycle). A native sleeping/parked body retaining
the Prepared pins both original owners. GPU recovery has no path to modify it.

Layer `origin()` is `[tile_min_east,tile_min_north,0]`. Positions and `bounds()` are
**local [east,north,height-relative]**, indices are u32 triangle triplets.
Prepared `bounds()` is map `[min_east,min_north,max_east,max_north]`; individual
authored faces may extend outside it and are not clipped/replaced by that box.
Native converts local and origin to `[east,height-relative,-north]`, without a
second height-reference subtraction. The receipt contains no backend pointers,
body IDs, gameplay clock or save schema.

## Root integration hooks

- `tile_job.rs`: create the collector after actual digest/metadata decode. Capture
  pristine bytes at `Mesh::ipr`, **before** `facade.apply_families`, retain render
  preparation independently, then bind the finished actual World Arc.
- `bounded.rs` terrain/TIN/lattice and drape: capture authoritative zero-lift
  positions. Apply the actual terrace, surveyed-stair and tunnel-earth cuts to
  physical geometry before completing it. Capturing pre-cut earth as completed
  support would incorrectly fill a bore or overlap a stair. Current .045/.065
  surface lifts are presentation offsets and must not enter this receipt.
- Step/barrier/stair builders: capture actual wall/tread/nose faces before f32
  packing or mixed append; retain original level/producer provenance. Complete
  only after the actual whole source producer, not an outline/raster surrogate.
- Bridge/tunnel builders: capture real slab/deck/side/floor/soffit/shell geometry
  from genuine prepared levels and physical height inputs. No missing-level
  `World::level_height` fallback or zero height qualifies a producer. Source's
  explicit H→T geometry rule for NaN samples of a genuine loaded level is retained
  (actual53_59 correction,3 December); it does not waive missing/corrupt inputs or
  raw level/support readiness. Keep
  structural faces Solid and preserve bore cuts and open mouths.
- Publish collider readiness/errors separately from render/coarse readiness.
  Missing authoritative road/kerb inputs stay Missing; the existence of
  `World.mesh` or its raster is not proof those inputs are ready.

Under the approved end-to-end workflow, the R1 feature owner now delivers these
hook changes, native install/retirement and a concrete proposed Main patch.
Root reviews/merges and performs serialized device acceptance. This leaf is not
evidence that those hooks or all map-wide collision inputs are installed.

## Bounds and focused evidence

Defaults cap 128 layer tuples, two million vertices, one million triangles,
128 MiB owned output/growth-overlap bytes and 32 million work units. Limits may
only decrease. Points are finite within ±10 million map metres and ±one million
relative-height metres. Capacity is reserved/checked before growth, counting old
plus new buffer overlap; zero unused geometry is not silently synthesized.
`stats()` reports real capacities, peak, work, degenerates and non-solid overlaps.
Shared World/index/input-payload bytes are separate existing-owner costs; the
owning tile job must account for their simultaneous preparation with this IR.
An eventual Arc allocation header and backend cooking/collider storage are
separate native-owner costs; the collector returns a plain owned Prepared.

Three focused CPU cases check exact f64/winding/layer/level retention and Arc/
digest identity; missing/poisoned/cancelled/invalid/capacity refusals; and the
actual Újezd 2_1 payload. That tile has pristine 5,196 IPR triangles, four stair
flights, eleven terraces and twenty walls (not a plain floor). Its raw IPR capture
matches the existing pristine decoder at the final f32 boundary, and real World
support at bins 905/906 is finite. **IPR-only capture correctly refuses missing
terrain**, so this test does not claim complete Rapier readiness or a real prop
contact. Root owns the eventual mapped-bin/device scenario. No GPU/game or
performance run was performed by this leaf.

## R181 height-specific bridge openings

The real Legii westbound stop at [87.03463066166921,-23.400541488613666] was a level0 quay parapet: Source stepEdges and the Rust f64 producer both put its top at14.69–14.9m, through the real level1 deck near14m. Source tiles.cellAt explicitly opens a nearby positive bridge for a tracked actor at its height. An unconditional Rapier parapet had blocked that accepted Source route. The R181 failed receipt stays failed.

All original render and physical triangles remain. The cold producer marks only ground-parapet triangles whose entire projected box lies in real bridge-mask cells; retaining faces, partial/unknown coverage and BridgeWall boundaries keep their existing provenance. Cold cell checks consume the existing32M Collector work budget and existing charged layer/growth storage. Cooking retains every Solid face, shape and Source World/ticket identity. The tag and source-origin proof use existing Collider.user_data; no extra retained table, heap owner, GPU resource or Queue payload is created.

The sole shared Scene hooks and vehicle wheel queries use that tag plus the actual current Source model/foot origin height. Only the exact Source bridge-height opening suppresses a tagged contact/ray. Missing current World, unknown origin, under-deck height and real boundary colliders remain solid. Actor tags are confined to authenticated Car/Person/ExternalPerson/Walker model/foot origins; generic props and unproved aircraft/rail origins retain ordinary collision behavior. Exact generational ColliderHandle membership in the owning Chunk prevents old or foreign same-tile shapes borrowing replacement World proofs. Hatch queries restore the existing source_reference offset through the real body rotation; unknown/nonfinite offsets stay solid. Wheel exclusion additionally proves the complete actual ray envelope against finite bridge-mask/lattice bounds, rather than only the chassis centre. Immutable Scene World owners supply the bounded allocation-free lookup, independently of render-page readiness or GPU recovery. Native and browser R2 call the same path.

The focused public2_2 CPU case keeps all93,428 Source physical triangles,223 tagged parapet faces and5,399 ordinary lower/unqualified StepWall faces. From the exact captured Hatch profile/model/velocity, ordinary throttle crosses9.54888m in139 sole R2 ticks with zero wall impulses/damage. It checks f64/index cooking identity, Source under-deck cell255, strict-height/boundary/missing-owner refusal, candidate cancellation and final same-Cache refund. This is a bounded static-source/ordinary-controller regression, not a traffic-cohort replay or a full route/device/performance pass; the unchanged ordinary browser route remains the integrated gate.
