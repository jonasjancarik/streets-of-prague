# Skia line-mask derivation

The pure Rust `sop_world::canvas_lines` implementation derives from Skia revision
[`3279352fdf1fbbd01a6dd024a52d3f178a6d5f07`](https://skia.googlesource.com/skia/+/3279352fdf1fbbd01a6dd024a52d3f178a6d5f07/).
It ports bounded line-only white/even-odd Canvas masks and ordered opaque
black/white/red-channel fills plus normal-width butt/square miter strokes, not general Skia.

[LICENSE](LICENSE) retains the complete upstream BSD terms. Derived Rust modules
retain original copyright notices. Binary distributions must reproduce the
license notice/terms/disclaimer alongside their third-party notices.

[sources.json](sources.json) records original-file SHA-256 hashes and exact pinned
upstream links, including analytic edges, clipping/building, convexity/rectangle
classification, sorting, scan conversion and blitter arithmetic. No C++ code or
shipping Skia/compiler dependency is required. The ignored local C++ investigation
oracle is separate from the actual Chrome fixtures used to qualify this port.

See [the port contract](../../../docs/rust-canvas-lines.md) for API/resource limits,
source arithmetic boundaries, all 598 exact Chrome masks and remaining integration
gates. Public level-mask/native adapters are owned by the integration branch.

[Opaque fill contract](../../../docs/rust-canvas-opaque.md) records the separate
raw-byte API, source primitive compositing, actual ordered Chrome fixture and
stroke gates. The existing level-mask API retains its original semantics.

[Stroke contract](../../../docs/rust-canvas-strokes.md) records the exact source
line builder, nonzero winding, open-contour caps, width/resource domain and
1,117 Chrome raw-byte references. The small Chromium zero-bounds admission rule
has its own retained notice under `../chromium`.

[Red-channel contract](../../../docs/rust-canvas-red.md) records actual source
Color32/Sk4px scaling and Black/Opaque two-pixel dispatch for tree land labels.

[Closed-stroke contract](../../../docs/rust-canvas-closed.md) records source
close/join, separate reversed inner rings and the actual rectangle stroke path.

[Bounded clearing](../../../docs/rust-canvas-dirty-bounds.md) records the measured
work-cap failure and conservative IR-only alpha maintenance, preserving bytes.
