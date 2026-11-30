# Chromium Canvas stroke admission

The normal-width stroke port retains the exact whole-stroke zero-bounds
admission in Chromium tag
[`158.0.8127.89`](https://chromium.googlesource.com/chromium/src/+/refs/tags/158.0.8127.89/),
`Canvas2DRecorderContext::DrawPathInternal`. It returns before stroking when the
source path bounds have exactly zero width and zero height. Move-only contour
handling follows the pinned Skia builder/TrimmedBounds used by Blink PathBuilder.
It does not apply an epsilon or prune every individual zero segment.

[LICENSE](LICENSE) retains complete upstream BSD terms; the derived Rust stroke
module retains the 2025 Chromium Authors copyright. Binary distributions must
include the notice/terms/disclaimer with other third-party notices.
[sources.json](sources.json) records exact tagged source URLs and original hashes.
No Chromium source, browser or C++ library is shipped as a dependency.

See [the stroke contract](../../../docs/rust-canvas-strokes.md) and the actual
GPU-disabled Chrome fixtures. The scan conversion and source stroker derivation
remain separately documented/licensed under `../skia`.
