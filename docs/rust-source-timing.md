# Optional source pass timings

`Renderer::draw_source_frame_profiled(target, output, camera, packet, frame_id)`
adds optional pass timestamps to the same source rendering operation. Existing
`draw_source_frame` has no query reservation or timer lock. Source owner, token,
profile, target, output and exact atmosphere camera/extent validation all precede
query acquisition and uniform writes. Frame ids belong to the caller; the renderer
does not advance a frame counter on a rejected request.

Use `Profile::NativeTimed` and `set_profiling(true,1)` during preparation. Device
support remains optional: `source_gpu_status().available=false` means no GPU pass
cost is available. This does not prevent ordinary rendering. No inside-pass
timestamp feature, pass split or new per-frame resources are needed.

`source_gpu_samples()` polls without waiting and returns `SourceGpuSample`:

| Field | Meaning |
| --- | --- |
| `frame` | Caller frame identity |
| `profile` | Exact `SourceProfile` used by that submission |
| `hdr_scene_ms` | Whole linear HDR pass, including selected dome, opaque and transparent geometry |
| `output_hud_ms` | Whole grade/output plus display-space HUD pass |
| `readback_latency_ms` | Time from mapping request until the consumer collects the result |

The pre-existing `GpuSample.scene_ms`/`hud_ms` API keeps its legacy semantics.
The same bounded16-slot query ring has private Legacy/Source tags. Each collector
leaves the other kind pending; an application that submits both kinds must drain
both streams. A full ring skips instrumentation rather than waiting or reusing a
mapped slot. `source_gpu_status()` reports source-only pending/sample/skip/error
counts. The pre-existing `gpu_status()` counters describe the shared timer.
Map callback failure and unreadable mapped data clear pending state, increment
`mapping_errors`/`unreadable_errors` respectively plus aggregate `errors`, and
permanently retire that slot until timer/device recreation. `retired_slots` is
lost capacity in the **shared** ring, including failed legacy slots. No `unmap`
is attempted on these failure paths: the buffer may already be destroyed, and
even the API map context can contain an inaccessible range. Acquisition excludes
retired slots and never replaces their resources during a frame. Invalid/nonfinite
timestamps increment errors but a successfully accessible mapped buffer is still
unmapped normally. Availability describes initialized timestamp instrumentation,
not a certificate that a device remains alive or its capacity/error state healthy.
Polling callbacks/readback remains application-owned; no
device wait occurs inside a draw or sample collector. Toggling profiling resets
the timer ring and diagnostics and must be treated as a preparation boundary.

The source path reuses existing diagnostic resources:16 query sets of4 entries,
16x32-byte resolve buffers and16x32-byte readback buffers. There is no additional
source ring. Backend query memory is implementation-specific. Returned sample
vectors are diagnostic consumer allocations; render submissions do not allocate
new query resources, bind groups or buffers.

## Qualification

CPU tests cover units, timestamp ordering/overflow, explicit source/legacy labels,
profile/frame serialization and unavailable defaults. They cannot establish real
device timestamp boundaries or asynchronous mapping behavior. The integration
owner may build the separate atmosphere correctness example and then run:

```powershell
node scripts/rust-atmosphere-gpu.mjs --gpu-authorized --timing
```

This remains a serialized correctness check, not a cost measurement. When
timestamps exist, it checks rejected profiled draws leave timing state untouched,
fills16 slots, skips the17th sample, verifies legacy collection does not consume
source tags, drains exact frame ids with finite separated durations and verifies
the counters and repeated drain behavior. Without timestamps it checks there is
no fabricated sample. Ordinary Native explicitly cannot advertise timestamp
availability.

The further guarded option `--timing --mapping-failure` adds two fresh, terminal
device-destruction probes after ordinary correctness work. No frame or measurement
is submitted on a destroyed device afterward:

1. The public real `GpuTimer` encodes/resolves two tiny timestamped clear passes,
   submits them, destroys that device, and then invokes its real `map_source`.
   In pinned native wgpu30.0.2 a newly requested map checks the invalid device,
   invokes the actual callback with `BufferAsyncError`, and routes device loss
   through its dedicated callback. The test requires exactly one mapping error,
   no returned sample, no unreadable-data error, cleared pending state, one retired
   slot, no reuse of that slot, and the `Destroyed` loss callback.
2. A different fresh device prepares the complete actual source profile, submits
   an actual profiled SourceScene frame and pending map, then destroys/polls it.
   Native wgpu can finish queued mappings before destroying their resources.
   Therefore its outcome is reported separately: actual mapped-range failure,
   actual callback error, completion before destruction, or unresolved loss.
   Only the first outcome proves the unreadable-range collector branch. No broad
   assertion turns any device loss into that proof.

Source provenance is pinned in
`rust/tests/fixtures/wgpu-timer-failure-source.json`. The audit follows native
`device_destroy`, `Device::maintain`, `Buffer::map_async`/`map`, buffer destruction,
API map contexts, and backend DeviceLost error routing. In particular, the old
cleanup call to `unmap` after a destroyed/inaccessible mapped range could itself
panic or raise a validation error; failure retirement avoids that extra API call.
The probes are authored and CPU-checked here, with actual execution reserved for
the integration owner. No fabricated callback is counted as hardware proof.

Both the wrapper and report keep `gpu_timing_qualified=false`; benchmark admission
and default High/Ultra performance qualification are unchanged. Only after actual
device correctness, error handling and host frame association are qualified may
the integration owner run the matched moving-TPV and dome-on/off measurements
described in `rust-atmosphere-gpu-check.md`, with builds and other scenes stopped.
