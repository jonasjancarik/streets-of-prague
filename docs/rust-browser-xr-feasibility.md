# Browser/XR API feasibility, 2 December

This is a secondary-track API assessment, not an installed browser renderer or
device qualification. Claude CLI Opus high returned an official-public-docs
assessment; Root checked the relevant pinned wgpu/wgpu-types/wgpu-hal30.0.2
source. No application source was sent to that public-only worker. Native
integration continues independently.

Normal Wasm canvas presentation has public `SurfaceTarget::Canvas` and
`OffscreenCanvas` entry points and asynchronous adapter/device acquisition.
That surface does not itself present to an XR compositor. The WebGL backend
requires a compatible surface when requesting an adapter.
See the [pinned SurfaceTarget API](https://docs.rs/wgpu/30.0.2/wasm32-unknown-unknown/wgpu/enum.SurfaceTarget.html)
and [adapter options](https://docs.rs/wgpu-types/30.0.2/wgpu_types/struct.RequestAdapterOptions.html).

For WebGPU XR, the current [WebXR WebGPU binding draft](https://immersive-web.github.io/webxr-webgpu-binding/)
describes `XRGPUBinding`, projection layers and per-view subimages. It requires
an XR-compatible adapter and the `webgpu` session feature. This is an editor's
draft, dated12August2026 when checked; runtime/device availability is unverified.

The pinned [Device API](https://docs.rs/wgpu/30.0.2/wasm32-unknown-unknown/wgpu/struct.Device.html)
can wrap an external same-device `GPUTexture` without copying, using
`create_texture_from_webgpu_handle`; it exposes its `GPUDevice` with `as_webgpu`.
The caller must supply a matching descriptor and retain the handle correctly;
wgpu does not destroy that imported texture. This is a plausible subimage path,
subject to actual session/array-layer/viewport/lifetime checks.

The concrete gap is adapter creation. Public `RequestAdapterOptions` has no
`xrCompatible` field. The pinned WebGPU backend creates fresh mapped options
and sets the power preference, without setting XR compatibility. Its generated
bindings already contain `set_xr_compatible`, so absence from the public options
does not mean the underlying browser binding is absent. A narrow maintained
adapter-creation change or a properly implemented backend bridge needs an
actual probe; `from_custom` is a backend implementation interface, not a ready
raw `GPUDevice` import constructor.

The WebGL route has more primitives than the public-docs assessment established:
the pinned HAL exposes `Device::context().webgl2_context`, an unsafe
`Adapter::new_external` for a caller-owned context and
`TextureInner::ExternalFramebuffer`. Its `texture_from_raw` helper is
native/Emscripten-only. These pieces suggest a same-context framebuffer bridge,
but no browser compilation or XR frame validates their combination. An unsafe
HAL bridge needs explicit ownership, framebuffer format/depth/MSAA and per-eye
viewport handling; it is not an accepted renderer merely because the types exist.
See [pinned HAL GLES APIs](https://docs.rs/wgpu-hal/30.0.2/wasm32-unknown-unknown/wgpu_hal/gles/index.html).

The next useful XR checkpoint is one small real browser/headset experiment:
request an XR-compatible WebGPU adapter/session; establish whether that device
can be used through wgpu; wrap one real projection-layer subimage and draw a
distinct clear in each eye. Record actual browser/device versions, enabled
features, exceptions and texture lifetime behavior. If WebGPU is unavailable,
probe a direct same-context WebGL framebuffer bridge. A desktop emulator can
help development but cannot establish headset acceptance. Per-frame bitmap
readback/copies are not selected as a VR baseline without measured feasibility.

No browser MVP, WebGL compatibility, headset support or StageB1 release gate is
closed by this assessment. Browser gameplay/data/save compatibility and the
native completion milestones remain unchanged.
