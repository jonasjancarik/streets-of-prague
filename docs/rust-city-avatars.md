# Retained civilian avatar bank

This additive renderer path draws actual prepared Rocketbox civilians without
replacing the foreground player. The first host candidate is catalogue choice 9,
`male-adult-07` (M013); gameplay owns its real CityActorId lease, appearance,
controller, skeletal actions, support height and visible cohort. The renderer
does not choose people, simulate walking or manufacture a different model.

Prepare after installing the SourceScene, so its actual profile and 1x/4x sample
count are fixed before any resources are admitted:

```rust,ignore
let ready = renderer.prepare_city_avatars(&prepared, 1).await?;
renderer.install_city_avatars(ready, &prepared.source)?;
// Each frame: controller and packet are independently retained from the player.
let packet = prepared.pose(&civilian_controller)?;
renderer.update_city_avatars(&prepared.source, &[
    sop_render::city_avatars::Instance { id: civilian_id, packet: &packet },
])?;
```

There is no renderer file IO. The host retains the immutable PreparedAvatar Arc
and its CPU controller for device recreation. With no SourceScene, preparation
produces the existing legacy lighting path at 1x. A source bank also retains that
legacy pipeline; its source pipeline uses the same camera, light, cloud and fog
bindings as the foreground. Source resource/profile replacement needs a newly
prepared bank. Resize/capture targets alone preserve the scene identity and bank.

`clear_city_avatars()` hides all current instances without a GPU allocation or
write. `city_avatars_ready()`, `city_avatar_status()` and
`retained_city_avatar_{buffer,texture,}bytes()` expose readiness, packed live IDs,
counts and resident payload; `retained_city_avatar_cpu_bytes()` reports the
bank's CPU handles/staging capacity. These GPU line items are already included
once in Renderer totals. CityIds remain gameplay leases: the host must retire
removed actors and provide generation-qualified IDs, rather than draw-slot IDs.

One model's geometry, UV/alpha stream, authored texture chains, material/dye
regions and phone are prepared once and shared across capacity 1..8. Each person
has one 5,392-byte storage record: existing complete 5,376-byte body/phone pose
plus 16 bytes of phone control. The same instanced material draws use one shared
pose binding; no person creates a bind group. Fragment dye selection uses a flat
instance index. Hidden phone instances clip before rasterization. A nonempty
update validates every model owner, identity duplicate and capacity before
changing the previous frame or issuing one contiguous pose-buffer write.
Empty updates issue no write. Stable retained staging handles reordering without
allocation. Visibility comes from actual host packets; no fabricated pose bounds
or independent crowd culling policy is added.

For M013, capacity 1 retains 263,840 GPU buffer bytes and 38,098,248 texture bytes
(38,362,088 total). Capacity 8 uses 301,584 buffer bytes and exactly the same
texture bytes; pose staging capacity is 43,136 bytes. Static resources are moved
from the existing qualified cold avatar preparation, not duplicated. Its
temporary 5,376-byte singleton pose buffer/binding and two legacy pipelines are
dropped before bank readiness. All new GPU payload is preflighted inside the
64 MiB actor limit. Error scopes are popped in LIFO order before awaits, and a
30-second bounded submission wait completes authored texture uploads; actual
device loss and renderer/model/scene token, generation, profile and sample
mismatches reject readiness or updates.

Focused CPU checks cover the actual M013 assets, full 80-joint/phone storage
layout, all three shader variants, source identity/profile invalidation, atomic
bad-frame rejection, stable real IDs and 64 full-capacity reorderings with zero
allocations. These checks request no adapter. Root integration must still check
the simultaneous player and civilian in TPV/eye/overhead, authored normal/color
upload, movement, phone visibility when applicable, and real device recreation.
No frame-time or GPU-cost claim follows from the CPU results.

For the first civilian, the host may draw the same retained detailed model at
tiny overhead zoom. This is a temporary presentation gap, not source far/simple
figure LOD parity. Other catalogue models, source far LOD, shadows/local lamps,
the full crowd population and performance remain separate work.
