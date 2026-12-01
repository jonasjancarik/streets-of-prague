# Native Rapier R1

This is the bounded CPU foundation for the R1/R2 decision in plan042. It is not
installed by a Main declaration and has no live Prague or performance receipt.
The necessary producer, streaming, renderer and Main consumers are being connected
in the same feature lane. Physical remains the only handling mode; driving's
existing custom solver is the interim authority until R2 migrates it.

## Retained bin pose consumer

`native_bins::RigidSource::from_receipt(&Receipt, row)` is a cold proof of an
eligible mapped bin. It retains catalogue identity, home tile and source digest,
but no old home World/IR. `pose(f64_matrix)` accepts only a finite proper unscaled
rigid transform. Scene props keep this proof and expose `with_render_poses` as a
bounded stack packet (32 slots), without frame allocation or Arc cloning.

`Renderer::update_furniture_bins_with_rigid(camera, aspect, street, wear, tiles,
&poses)` replaces each matching standing row once. A detached row can remain
visible after its home render page retires. Foreign catalogue, changed home
digest, duplicate override or capacity failure rejects before GPU writes and
leaves the previous published frame unchanged. The old update uses an empty
override. The existing 1024-instance buffer, shader, source LOD, lighting and draw
are reused; the bank adds only rigid candidate/visible diagnostics. Native Scene
epoch/ticket checks remain required before passing this borrowed packet.

NativeBinAssets cold-wraps its one actual model in Arc; renderer and physics share
that ModelIdentity and payload. The owning assets count the Arc allocation once,
while physics reports shared source bytes separately. This child consumer does
not itself install the Native Main/streaming owner or qualify live contacts.

## Dependency and space

Root owns Cargo/lock admission: `rapier3d-f64 = =0.36.1`, defaults disabled,
features `dim3,f64,std`, behind native `rapier-physics`. No parallel/FEM/block
solver/serialization feature is selected. See the [tagged manifest](https://raw.githubusercontent.com/dimforge/rapier/v0.36.1/crates/rapier3d-f64/Cargo.toml)
and [physics-world API](https://github.com/dimforge/rapier/blob/v0.36.1/src/pipeline/physics_world.rs).

Physics uses f64 `(east,height-relative-to-map-reference,-north)`. The sealed
World IR supplies local `(east,north,height-relative)` and a separate origin.
The cooker applies this proper rotation once, preserving winding and degenerates;
it never subtracts the height reference a second time. No moving origin or f32
global-coordinate conversion is involved.

## Cold source ownership

`Cooked::prepare(&physics_source::Prepared, CookLimits, cancelled)` accepts only
the sealed receipt. All12 coverage states must be completed or positively
source-absent. It cooks actual solid layers and skips only the explicitly proven
`RoadOverlayTerrain` duplicate. It never reads `World.mesh`, facade LOD or a
collision raster to invent floor/wall geometry. Cancellation is checked around
each bounded shape build; an in-progress upstream shape build is not advertised
as interruptible.

Defaults cap64 solid layers,262,144 vertices/triangles,32MiB source-owned IR and
64MiB converted-input plus topology reservation. Shape failure/limit/cancellation
refuses the whole unpublished candidate. The reservation is a logical input/
topology allowance, **not an enforced arbitrary-input allocator-scratch/RSS cap**.
Opaque Rapier solver/BVH heap use remains an explicit allocator-audit item;
`Status.backend_heap_bytes` is null, never a fabricated zero.

`Scene::new(epoch,index,Arc<bins::Assets>,Limits)` bounds9 installed tiles,
32 props,64 static colliders and64MiB shape reservation by default. Root's actual
job calls `expect(epoch,ticket)` before work. `install` checks epoch, expected
generation, actual map owner, source digest continuity and old/new overlap before
inserting/replacing a complete candidate. The cooker retains the exact World Arc.

`bins::Assets::prepare(Arc<PreparedBins>)` derives the cuboid half-extents and
centre from the actual street model, as Source `boxOf` does. Overview bounds are
not a collision substitute. `Seed::from_receipt` accepts an eligible mapped row
from its real receipt and validates its standing T*Ry. `add_bin` checks World,
catalogue and source-digest ownership before admission. Once admitted, the prop
keeps its row/home/digest, not an uncharged permanent Arc to its old home World.
The shared catalogue and model remain owned once.

## One authority and one step

`prepare_hatch(epoch,&actual_car)` registers the one temporary Physical-Hatch
kinematic envelope cold. `HatchProxy::from_car` uses actual dimensions and the
actual before/after common-car rigid transforms. It rejects nonphysical or
non-Hatch inputs. There is no second movement controller or wheel clock.

The additive `prepare_legacy_hatch`/`from_legacy_car` path also accepts an explicit
`LegacyHatchRole::NullControl` from the actual original-Hatch owner. Source clears
Physical when a parked car is planted; recreating it every frame would change
that lifecycle. This path validates the same actual class, dimensions, body and
proper rigid pose. The driven role still requires Physical. The host must obtain
the null-control pose from the real support/common-car producer, never cold z0 or
an invented ground plane. The original strict `from_car` contract is unchanged.

`prepare_step(epoch,Option<HatchProxy>)` preflights support and returns an exclusive
`Step` borrow. Installation/retirement cannot occur between this admission and
`Step::run`; dropping the borrow does not advance physics. Each run advances
exactly1/60s. The host supplies actual admitted fixed steps, including accelerated
correctness runs, and does not call it during pause. It does not read a wall clock.

Standing props are **fixed**, not sleeping dynamic bodies. Explicit kinematic/
fixed contact detection precedes the game-owned strict Source rule
`closing_speed > 2.5m/s`. Closing velocity includes actual proxy translation and
rotation at the contact point. Accepted detachment changes the existing body to
dynamic at the physics boundary; Rapier then exclusively integrates its motion.
The actual source mass25kg and friction/bounce inputs are not claims of old
trajectory equality. The temporary car proxy receives no independent Rapier
movement. Reciprocal legacy-car effects are host-owned.

There is at most one accepted `Knock` per admitted prop per step. The32-prop
preflight and preallocated32-slot receipt vector prove its capacity before stepping.
No generic landing/contact/damage notification system is implemented or claimed.
Game damage/audio/spill consumers must not be inferred from Rapier motion alone.

## Residency, drawing and lifecycle

`support_demands()` emits required cache demand for all current/swept prop bounds,
including sleeping props, and the admitted proxy. The host must union this before
`Cache::reconcile`. Missing tiles/limits produce typed refusal; retaining an Arc
after cache retirement would not by itself keep that memory charged. `retire`
refuses required support. Physics readiness is distinct from GPU/render detail.

`poses()` returns model-from-COM rigid matrices keyed by the same mapped row.
The renderer consumer must replace the standing row, never draw a duplicate.
Both source LODs can use the same pose. Renderer/device loss must retain this CPU
Scene and gameplay owner; a new logical Scene/load reconstructs admitted owners
instead of serializing Rapier internals into Source saves.

The first intended ordinary-control review is the existing Újezd route beside
real eligible bins905/906 in tile2_1: contact, tumble/rest, pause, streamed support
retention and GPU recovery in TPV/pedestrian Eye/normal overhead. The opt-in real
2_1 capture now includes kerbs and source clipping (see
`rust-native-rapier-capture.md`); native admission and a live review remain pending.
No primitive floor qualifies a Prague surface.

## Focused CPU checks

```powershell
cargo test -p sop-native --test native_physics --features rapier-physics --offline
cargo clippy -p sop-native --test native_physics --features rapier-physics --offline -- -D warnings
```

Nine checks cover actual authored bin bounds/COM, f64 source conversion and explicit
overlap, cancellation/caps/map ownership, epoch/ticket and single-step ownership,
nonrigid/nonphysical proxy refusal, angular contact speed, fixed sub-threshold
contact, Rapier fall/sleep and kinematic authority, plus sleeping support pins.
The floor/map fixtures are explicitly primitive tests, not Prague/live receipts.

## Native host checkpoint (not yet installed)

`native_physics_main::State` owns one CPU scene outside GPU lifetime. `configure`
reserves **64MiB total inside the existing cache CPU budget**, including1MiB for
bounded owner records and at most63MiB for shapes/converted cooking. It accepts
only the first genuine Ujezd2_1 qualification profile. The actual asset Arc is
shared with the bin renderer; no second model decode is performed.

`plan` admits at most one cook and respects the existing two-job shared limit.
Its work/completion carries a separate charge for the actual PreparedTile source
bytes, including after retirement. Completion checks epoch, ticket and exact IR
Arc identity before install. Stale work releases its charge without publication.
Standing/sleeping prop support and the current original-Hatch footprint are
required demands, which the host must union before cache reconciliation.

`begin_fixed` preflights actual source support before Game/clock/RNG changes;
`finish_fixed` consumes that boundary exactly once after actual legacy contacts.
The R1 wall-time scheduler emits1/60s steps and discards paused/hidden/unready debt.
Scripted steps require1/60s explicitly. `frame_alpha` is scheduler remainder,
**not a claim that render interpolation is already implemented**.

The actual source CPU carrier cooks the real2_1 IR, registers905/906, advances the
real Game boundary through Source's planted→null-control transition, and checks
single-step, support retention and GPU-cache reset independence. A second check
proves stale completion/charge release. These checks do not install the module
into Main or qualify live prop contact. The follow-on host patch still needs
captured-worker reservation/cancellation, Streaming demand union, actual pose
publication and ordinary-control acceptance.

```powershell
cargo test -p sop-native --test native_physics_main --features rapier-physics --offline
cargo clippy -p sop-native --test native_physics_main --features rapier-physics --offline -- -D warnings
```
