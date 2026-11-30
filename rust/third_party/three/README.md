# Three.js tree preparation arithmetic

The tree instance port derives the exact source Color HSL/sRGB conversion,
XYZ Euler yaw and Matrix4.compose arithmetic from installed Three.js **0.187.0**,
tag [`r187`](https://github.com/mrdoob/three.js/tree/r187). These operations run
on f64 intermediates and publish the source Float32 arrays, including signed zero.

Copyright 2010–2026 Three.js Authors. [LICENSE](LICENSE) retains the complete MIT
notice; distributions containing the derived code must include it. No Three.js,
JavaScript runtime or renderer is introduced as a Rust runtime dependency.
[sources.json](sources.json) records exact source paths and local package hashes.
The reference exporter executes actual Three.js core code independently.

Source furniture matrices also preserve makeRotationY/setPosition before the
game's ground-plane shear; the same pinned Matrix4 source and MIT notice apply.
