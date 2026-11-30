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

## Implemented host API

Shared renderer wiring now provides:

```rust
renderer.prepare_native_stone(&canonical_base, initial_packet.native_stone_frame().unwrap()).await?;
let packet = packet.with_native_stone(camera, extent, wet, true)?;
renderer.upload_stone_chunk(ticket, &stone_chunk)?;
renderer.commit_tile_with_stone(ticket, normal_chunk_count, stone_chunk_count)?;
```

Prepare the optional kit after lighting+atmosphere installation and before
`prepare_source_scene`. Ordinary `commit_tile` remains normal-only; fine facade
pages require the count-checked method. Missing/mismatched uploads stay invisible.
`begin_streaming` and page arrivals retain material readiness/generation; retiring
a ticket drops both streams. Successful lighting/atmosphere replacement drops the
dependent kit, permitting FlatLit fallback and explicit cold preparation again.
New Renderer/device construction recreates all material and page resources from
retained host CPU data. Native backend selection is unchanged.

Status: `native_stone_ready`, `world_stone_chunks`,
`retained_native_stone_bytes`, `retained_native_stone_buffer_bytes`,
`retained_native_stone_texture_bytes`. Named bytes are ALREADY included once in
existing renderer totals. Page geometry counts all three buffers, including the
retained36B stream when rendering falls back. DrawStats world counts include stone;
`world_stone_draws`/`world_stone_fallback_draws` distinguish the actual path. Source
frame upload counters add192B/two calls only when the prepared kit is consumed.

The CPU checks cover real packet camera/light/extent coherence, allocation-free
frame construction, missing-stream commit rejection, shader/layout validation and
unchanged source-base/atmosphere contracts. Actual device drawing and ordinary
route views/lifecycle remain integration-owner verification.

## Coherent source HDR MSAA

Additive public preparation calls select the SAME explicit count for material and
scene, preserving existing1x calls/probes unchanged:

```rust
renderer.prepare_native_stone_with_samples(&base, &native_frame, 4).await?;
let ready = renderer.prepare_source_scene_with_samples(profile, &packet, 4).await?;
let target = renderer.prepare_source_target(&ready, extent).await?;
```

An unavailable optional stone kit still uses the scene's4x FlatLit fallback.
A prepared kit with a different count is an explicit readiness/draw error. Every
HDR family (world, tunnel, simple/detailed avatar+phone, hatch opaque/glazing,
canopy wing/LineList cords and dome) uses the scene count. Output grade and HUD
remain1x. The4x RGBA16Float color resolves into a1x RGBA16Float texture at the END
of the opaque+transparent HDR pass; the existing grade reads that resolved linear
image and applies its one output encoding. No geometry or shader color math changes.

ReadySourceScene/ReadySourceTarget expose `sample_count()`; Renderer exposes
`native_stone_samples()`. Target preparation inherits count from its checked scene,
including window resize and independent capture. Native default backend stays
unchanged. No per-frame attachments/pipelines/bindings are created.

Before GPU allocation, counts other than1/4 reject, actual color/depth formats must
support render attachments and4x sampling, and RGBA16Float must support resolve.
The existing HDR blend/output format checks still apply. There is no silent lower
quality fallback. The128MiB per-target cap now counts ALL live attachments:
1x=8B color+4B depth=12B/pixel;4x=8B resolved+32B MSAA color+16B depth=56B/pixel.
At1920x1080 this is116,121,600B;2560x1440 at4x explicitly exceeds the cap.
Transactional resize/capture can temporarily overlap independently owned targets;
their individual `texture_bytes()` values must both be charged, as before.

This addresses real subpixel opening recess/trim aliasing seen on the integrated
Prague route: the source `streetFacade.ts` emits3.8cm pane sidewalls and source
High/Ultra graphics uses4samples. Those authored triangles remain intact. It does
not complete missing kind5/9 glazing/materials, whole High/Ultra scene parity or
performance qualification. Actual device/visual checks remain root-serialized.
