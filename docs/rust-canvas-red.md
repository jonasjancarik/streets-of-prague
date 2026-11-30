# Source opaque red-channel Canvas paint

`Paint::Red(u8)` extends the existing opaque fill/open-stroke API with the actual
`rgb(v,0,0)` paints used by `treeInstances`. The output remains raw red bytes;
antialiased intermediate values are retained. Exact source land-label comparisons
must consume these bytes directly. No color quantization or threshold is applied.
Existing Black, White and binary level-mask behavior is unchanged.

Pinned Skia Color32, AntiH, blitV and Sk4px opaque A8 masks compute the source and
destination terms with separate truncations:
`((red * (coverage + 1)) >> 8) + ((dst * (256 - coverage)) >> 8)`.
`Sk4px::approxMulDiv255` calls `skvx::approx_scale`, whose actual operation is
`(x*y+x)/256`. This is distinct from rounded division by 255 and from one final
interpolation division. The Opaque_Blitter two-pixel shortcut uses
`scale = coverage + (coverage >> 7)` and a single interpolation shift. Source
red zero dispatches to Black_Blitter and keeps its separate shortcut. Horizontal
clip wrappers still bypass the two-pixel shortcut through ordinary AntiH.

The source files, hashes and BSD notice were already retained under
`rust/third_party/skia`; this addition uses those exact pinned operations and
introduces no dependency or new allocation. Existing geometry/work/scratch caps
and fresh-output error behavior apply unchanged.

`scripts/rust-reference-canvas-red.mjs` runs actual unmodified Geo, ringPath,
fillPolys and strokeLines in GPU-disabled Chrome 158.0.8127.89. It reads every raw
red byte and verifies opaque alpha and zero green/blue channels. The corpus has
1,594 images / 2,707,470 bytes (10,315,509 decoded JSON bytes, capped at 64 MiB).
It covers all 256 source red values, all tree land labels, small Mask/large RLE,
fractional edges, clipping, source res 1 and 2 transforms, coverage boundaries,
both open caps, miter joins and every prefix of ordered repaints. Exact source
comparison is independent of any later tree placement implementation.

This checkpoint does not admit closed building strokes, the tree land-paint
recipe, tree placement, native trunks, native camera/motion or device performance.
