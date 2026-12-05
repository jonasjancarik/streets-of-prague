# Negative-country junction provenance

The accepted ordinary route `1796445137954-25440` (Native binary `1a5149dc`,
Source `776d1b0f`) reaches the real junction near `[-790.84,51.55]` in tile
`-1_2`. Its eye, third-person and overhead views show angular pale kerb ends.
The real authenticated tile has no mapped stairs or surveyed flights there.

One bounded CPU observation executed the actual `ground.ts::kerbs` Canvas code
in Chrome with GPU disabled, using the existing immutable final -1_2 JSON
(SHA256 `08f1121d58208336451170cd33e38411115cfed8ff30d36480e5a94fe7134e93`). The paired tiny Rust
carrier included the actual current Canvas, kerb raster/height and kerb producer
modules, plus the actual shared offset-line function. It did not build/link Main,
World or Core or run a game/device/performance session.

Both produced **122 kerb lines**, with identical order, pavement-side flags and
all points. All **346 top-ribbon triangles** matched exactly (maximum XY error
**0**). There are **51 Source lines within35m** of the junction. The outlines and
endcaps are Source-authored geometry, so Native does not smooth, remove, widen or
replace them. This is a geometry/raster observation; it is not a new whole-render
or material/performance qualification.

The local working records in `rust-country-kerbs/.codex-attachments` contain
`kerb-comparison.json`, `native-kerb-observation.json`, original source hashes,
the one-case Canvas observer and the actual-module carrier/arguments/build log.
These are evidence, not a new committed reference corpus. The country producer,
raw map, existing14-output checks and accepted walking/save/recovery behavior
remain unchanged.
