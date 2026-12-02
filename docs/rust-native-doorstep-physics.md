# Source doorway flights in the native Scene

This is the physics partner for the close-facade slice. The observable scenario
is the genuine OBUV doorway (Home1_1 parents2188/2189): its raised Source flight
draw, level0 cell footprint and static collider share one admitted descriptor.
The close-facade owner supplies the draw/Ground bank and narrow Main wiring.
This patch adds the bounded Scene/State hook, with no second movement solver.

`building_close::Flight` is produced from actual Source stair faces in f64 before
render downcast. Physics accepts only the private-producer descriptor, correct
map/World/source digest and actual installed tile ticket. It never cooks a display
Mesh. Stable identity is tile/wall/ordinal/digest; visual job generation does not
recook an unchanged flight. An unchanged-source tile handoff can retarget the
installed ticket while preserving the admitted geometry and weak descriptor proof.
The close/shell context digest and physics tile digest are separate identities;
State authenticates the former against the cache's actual shell context, while
Scene retains its independently authenticated world digest.

The bank holds at most16 weak descriptor proofs and one static trimesh collider
per complete flight. The cache-charged admitted draw/Ground owner retains the
strong descriptor Arcs, independently of facade fine LOD. All new shapes cook and
validate before any prior installed shape changes. Invalid identity, duplicate
flight, shape/collider capacity or unsupported withdrawal refuses the whole
cluster. Old/candidate shape overlap is charged during cold preparation.

Retirement checks every enabled real Scene body AABB, including parked/sleeping
actors, and its actual next fixed-step velocity/rotation sweep. A real on-foot
level0 Walker can supply a horizontal support footprint; inactive, seated or
upper-level logical Walker storage must not be passed. Source flight tickets
contribute required tile demands and block static source retirement. This keeps
the existing103 body-footprint inputs, configured nine chunks and hard maximum64
tile pins unchanged. Static flight colliders do not pin themselves.

Steps participate in the same solved-world scan used for existing wall/landing
damage and audio notifications. No second impulse, fabricated terrain or new
gameplay clock is introduced. GPU recovery retains the same CPU Scene and strong
admitted draw/Ground descriptors, then reuploads their graphics.

The host interface is:

```rust
prepare_steps(epoch, flights, &cache, actual_foot_walker) -> Result<bool>
can_retire_step(epoch, flight, actual_foot_walker) -> Result<bool>
step_keys() -> impl Iterator<Item = (Ticket, u32, u32, [u8; 32])>
```

False preparation means genuine Scene/source/cooked-tile readiness or a protected
old flight; the old admitted bank remains intact. Pending source demands survive
ordinary support refreshes. Prepare GPU buffers and validate current source/coarse
publication before calling physics admission, then synchronously publish the
already-prepared draw/Ground bank without another fallible or asynchronous phase.
Preserve strong candidate ownership through commit/error handling. State owns no
descriptor Arc; its status exposes admitted keys, shape bytes and preparation hold.
No-feature/unrequested physics leaves the ordinary Source draw/Ground owner active.

Production layout measured against the actual close-facade interface: bank plus
all16 candidate collider records and bounded scratch is8,976 bytes; Scene inline
is10,064 bytes. The local R2 records remain1,856,553 bytes. With Praha's existing
211,203-byte conservative Home/host reservation, aggregate reservation is2,076,732
bytes, leaving20,420 bytes inside2MiB. Exact production sizes feed admission and
status, with an additional compile-time12KiB ceiling on the new bank records.
Shapes remain inside94MiB, Scene96MiB and shared cache768MiB.

The actual OBUV flight has219 expanded vertices/73 triangles and reserves33,296
shape bytes. The shared Source hard bounds are1,536 vertices/512 triangles per
flight. The existing conservative cook formula reserves at most208,896 bytes per
flight, or3,342,336 bytes for16; prior/new overlap is checked before cooking.
Descriptor/draw memory stays charged by the close-facade cache owner.

Focused metadata/Clippy checks with warnings denied passed for the real physics
carrier and for both enabled and no-feature production State modules, reusing the
close-facade worker's existing real World/Core artifacts. No fake Source stub,
Cargo/dependency build, game, GPU or release was launched. Formatting/whitespace
checks passed. The one actual Home1_1 CPU case checks installation, visual-generation
reuse, duplicate refusal, source pinning, parked/sleeping and Walker retention,
then complete primitive/static cleanup. Its execution and coherent Main integration
remain for Root's shared batch with the close-facade source and renderer changes.
