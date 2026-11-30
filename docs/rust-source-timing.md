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
Map failure, unreadable data and invalid/nonfinite durations clear the failed slot
and increment errors. Polling callbacks/readback remains application-owned; no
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
availability. Deterministic actual mapping-failure/device-loss qualification is
still unresolved; no synthetic CPU result is counted as hardware failure proof.

Both the wrapper and report keep `gpu_timing_qualified=false`; benchmark admission
and default High/Ultra performance qualification are unchanged. Only after actual
device correctness, error handling and host frame association are qualified may
the integration owner run the matched moving-TPV and dome-on/off measurements
described in `rust-atmosphere-gpu-check.md`, with builds and other scenes stopped.
