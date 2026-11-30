# Sign geometry arithmetic

The sign CPU packet port derives the fixed BoxGeometry/CylinderGeometry stages,
Float32 BufferAttribute transforms, matrix/normal/quaternion/vector arithmetic,
linear palette and bounding sphere operations from installed Three.js **0.187.0**
([r187](https://github.com/mrdoob/three.js/tree/r187)). It preserves the source's
intermediate Float32 stores and nonindexed triangle order.

[sign-geometry-sources.json](sign-geometry-sources.json) records the exact source
paths, package/license hashes and primary links. The actual Three implementation
runs independently in the CPU reference exporter. No Three/JavaScript runtime is
introduced as a Rust shipping dependency.

Copyright 2010–2026 Three.js Authors. [LICENSE](LICENSE) retains the complete MIT
notice and must accompany distributions containing the derived code.
