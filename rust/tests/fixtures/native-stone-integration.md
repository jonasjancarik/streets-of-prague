# Representative native source stone integration

This module integrates the existing source Lambert stone2–4 shader with actual
offline source facade packets. It preserves the frozen precision receipts; neither
those tolerances nor a backend selection gate the playable representative profile.
Vulkan remains the native default. Depth32Float and current native camera/sun are
honest native-profile inputs. Other primary facade kinds remain FlatLit; detailed
geometry is admitted only as an atomic complete-parent page alongside all buffers.

Root-owned minimal exports in sop-render/lib.rs:

```rust
mod building_stone_frame;
mod building_stone_material;
pub mod native_stone;
```

The existing public canonical plaster/mip and once-created DeviceLossState modules
remain unchanged. Root retains `Option<ReadyNativeStone>` on Renderer. Cold prepare:

```text
ReadyNativeStone::prepare(adapter, device, queue, lighting_owner, device_loss,
    camera_layout, installed_atmosphere.layout, installed_atmosphere.token,
    ready_plaster, initial_native_frame).await
```

Preparation reuses the exact installed group3 layout/token and actual canonical
NOISE/cloud resources. It owns only canonical plaster10mips,352B buffers, two binds,
two samplers and one source HDR/Depth32Float pipeline. Logical retained GPU bytes:
2,184,872, including the plaster2,184,520B already owned by the kit. Do not add that
texture twice to renderer totals. Canonical base decode1,638,424B is transient if
the host drops it; mip preparation reports its own temporary4B uniform. Preparation
has LIFO scope pop futures, bounded30s submission wait, actual-loss observation and
owner/token checks. No pipeline, texture, bind or static geometry work occurs in
frame construction/view changes. Shared atmospheric textures remain charged once.

Root adds `SourceFramePacket::with_native_stone(camera,extent,wet,dirt)` using
`NativeStoneFrame::new(camera,aspect,&packet.lighting,wet,dirt)` and stores an
optional packet. Actual native P/V come from CoreCamera::matrices; the same
Lighting128 direction becomes position with target zero (directional light only,
not a fictitious TS camera-position anchor). Static model/normals identity, cut
disabled, actual native weather wet and explicit native dirt=true. Window/capture
must construct their own aspect packet. Before writes/query acquisition:

```text
native_frame.check(actual_camera80, packet.lighting)
kit.check(renderer_owner, installed_atmosphere.token)
```

Upload is `kit.upload(queue,owner,token,&native_frame)` (160+32B, two writes).
Within existing HDR opaque pass, camera0 and installed atmosphere3 stay bound;
`kit.bind(pass)` changes pipeline and groups1+2. Draw each visible street-level
GpuStoneChunk with `.draw(pass,true)`. Restore the existing source empty groups1+2
before returning to ordinary world/actor families. Existing grade/HUD ordering is
unchanged; output remains linear HDR until the existing single output conversion.

Root pages own GpuStoneChunk in the SAME ticket/readiness/cancellation transaction
as regular chunks. `upload(device,vertices,attributes,indices,bounds,visibility)`
creates three static buffers; `.bytes()` counts all. Index identity already
includes both44+36-byte streams. `visible` is the conservative actual-camera bounds
test. The existing normal draw-stats accounting should count stone indices too.
For any legacy/no-kit/no-native-frame path, use the existing FlatLit pipeline with
`.draw(pass,false)` (44B+index only); keep the sidecar retained for later use. This
is mandatory fallback, so parent replacement never produces holes. Overhead draws
the retained original coarse parents; fine primary geometry stays street_only.

No whole-façade closure, auxiliary fixture draws, source cutaway producer, lamps,
geometric shadows, AO/openness, reflections, weather surface detail or performance
qualification is implied. Root verifies actual ordinary route TPV/eye/overhead,
tile crossing/return, resize/capture and loss recreation, without parallel device
runs or benchmark claims during builds.
