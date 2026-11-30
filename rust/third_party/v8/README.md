# V8 finite Math.hypot arithmetic

`sop-world/src/source_math.rs` shares the finite two- and three-argument
`FastMathHypot` arithmetic from Node v24.22.3's bundled V8:

- [Pinned source](https://github.com/nodejs/node/blob/v24.22.3/deps/v8/src/builtins/math.tq#L367)
- [Pinned license](https://github.com/nodejs/node/blob/v24.22.3/deps/v8/LICENSE)

Copyright 2019 the V8 project authors. The upstream BSD license is retained in
`LICENSE`. These helpers preserve the source worker's rounding/order at trunk
radius, snap and raster boundary decisions; validation excludes non-finite values
and JavaScript coercion. Tree placement and trunk stamping use these same helpers.
No V8 runtime, native library or new dependency ships.
