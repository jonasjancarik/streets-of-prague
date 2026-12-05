# Streets of Prague local patch

Base: naga30.0.2, dual MIT/Apache-2.0; original archive/file authentication is in UPSTREAM_SOURCE.json.

Only src/back/glsl/writer.rs differs: patched SHA256 1d3d332cf7761ae84bfb0a0e9d77f202ed0cdf8e6df1e5f5279997a83e809986. The direct-global/unpaired/D2/1x depth-load declaration/fetch uses exact GLSL sampler2D + texelFetch red scalar. Comparison/shadow paths remain unchanged; unsupported mixed/argument uses fail closed. No version/features/dependency changes. See docs/rust-browser-gl2-depth.md in the application repository for the actual consumer/gates.
