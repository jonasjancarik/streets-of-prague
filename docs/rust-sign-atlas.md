# Source sign atlas pixel reference

This is a **source-only reference checkpoint**, not a native atlas implementation,
artifact reader, material, font rasterizer or rendering-readiness receipt. No Rust
library API, main application wiring, Cargo dependency or shared map format changes.

Run from the repository root:

```
node scripts/rust-reference-sign-atlas.mjs
node scripts/check-rust-sign-atlas.mjs
node scripts/rust-reference-sign-atlas.mjs --verify
```

The exporter requires the three installed read-only map data sets, existing Node
packages, Windows fonts and installed Chrome. It starts only its own Chrome with
`windowsHide: true`, a fresh lane cache profile, `--headless=new`, `--disable-gpu`
and `--disable-software-rasterizer`. Chrome's normal sandbox is retained. The page
is blank, all page requests are aborted and no game/device/performance scene runs.
The actual `index.html` document language is retained; source `FONT` is unchanged.
No font is loaded, replaced, downloaded or redistributed. Source normal completion
and failure close the owned browser/process; user browser profiles are not used.

The exported functions come from the actual TypeScript AST: `signMaterial`,
`drawAtlas`, `lightSigns`, every Canvas drawing helper, `signStyle`, `cellRect`,
`signIndex`, `directionLayout`, `faceOutline` and the `directionMesh` Canvas prefix.
The texture/material/cutaway adapters observe identity, calls and disposal; they do
not qualify shader/GPU behavior. Actual Three texture-default statements and
material-constructor expressions are separately evaluated with installed Three.
No drawing formula, font metric, label, layout or source pixel is mirrored in Rust.

Traffic references preserve the source names-array identity and length cache,
fixed columns, full base and emissive redraws after append, two old-map disposals,
same-material updates and new-owner material replacement. Source material defaults
and `lightSigns` are observed. The same-length mutation diagnostic deliberately
shows the source cache keeping old pixels; this is a recorded pathology outside
the immutable append-only native catalogue contract. It never authorizes a packet.

The complete direction layout is drawn, including faces whose world placement
might be rejected. Alpha remains transparent outside drawn faces except the 8 px
white corner. Every source board, arrow plate, gantry panel, badge, turn arrow,
colour, airport symbol, explicit empty label and source truncation is retained.
Source traffic backgrounds and emissive-only lit-name selection stay unchanged.

The corpus includes all three current traffic catalogues, every accepted raw
source direction row, actual source tile selection against recorded declared
boxes, every prior parking-caller prefix/saturation/flag step and every prior
complete direction-layout input. Nominal tile projection only selects candidate
metadata; the actual source caller predicate decides ownership in each recorded
box. Final map-edge tiles can be shorter than 250 m. Empty candidates and raw rows
outside declared ownership remain explicit; those rows are rendered separately
as recorded source references. They are not moved into a guessed native tile.

Czech accents, supplementary characters, lone UTF16 surrogates, NUL, whitespace,
empty strings and non-Latin labels are preserved. `fillText` and `measureText`
observations record original UTF16 code units, source CSS font, alignment,
baseline, direction, kerning, fill style, full transform and actual text metrics.
The manifest uses JavaScript JSON semantics and can contain escaped lone surrogate
strings: treating it as an ordinary Rust UTF8-string manifest would lose the
source receipt or fail. Native text admission remains separate and must refuse
unsupported whole inputs rather than normalize or silently drop them.

`sign-atlas-pixels.bin` contains consecutive independent gzip RGBA members.
`sign-atlas.json.gz` indexes exact offsets, sizes, SHA256, dimensions and alpha/
colour summaries. RGBA is complete top-left-origin, straight-alpha, default-sRGB
`getImageData` output. This does not prove equivalence to browser external-image
GPU upload or a future native texture upload. No image is resized or downscaled.
Repeated identical images and Canvas-call records are losslessly interned. Each
job retains ordered call indices. Layout faces point to exact retained source
sign/branch/panel indices, with presence bits; labels, dimensions and rectangles
remain complete. No rejected face, source request or repeated draw is omitted.

Two fresh Chrome processes repeat the complete job sequence. Every returned RGBA
byte, Canvas text/metric record, layout field, source append result and material/
disposal trace must agree. Font inventory paths are relative and contain sizes
and hashes only. The full inventory must be unchanged after both captures.
DOM/CDP platform-font samples are **auxiliary evidence**: they do not prove Canvas
used identical glyphs, fallback or shaping. Actual Canvas pixels and metrics are
the reference. Font provenance/release policy remains a separate gate; no font
binary is included in these fixtures.

The source-only resource model keeps the hard 128 MiB/100M envelope. It reserves
32 MiB for serialized manifest data, counts complete input recipe text, old/new
traffic Canvas backings, fresh and comparison RGBA buffers, worst compressed-member
overlap, stripe/base64 UTF16 copies and gzip workspace. Dimensions cap at 4096,
8,388,608 pixels per image and 16,777,216 pixels per job; the pack cap is 64 MiB.
Canvas commands, cumulative text units and read/hash/copy/comparison pixel passes
have explicit work subcaps. Oversized whole jobs are refused, never thinned or
resized. Exact and one-below byte/work frontiers, raised caps and oversized
canvases are checked. Fresh candidates stay in the ignored lane cache until all
captures and checks succeed.

This model explicitly excludes browser/Skia/font caches and internal temporary
storage, JS object/parser/GC overhead and protocol-engine scratch. It is not a
whole-process memory guarantee or a native/runtime memory/performance result.
The initial expanded candidate exceeded the manifest cap and was refused;
lossless source-object indexing and Canvas-call interning resolved that without
raising limits, dropping inputs or changing source pixels.

The independent checker validates all image hashes/gzip members and recipe/call
indices, source coverage, UTF16 retention, defaults and lifecycle. It exercises
truncated/corrupted/over-budget members and valid-gzip changed-pixel rejection in
memory without altering the fixture. The lightweight `--verify` path checks the
stored corpus without Chrome or installed map/font dependencies.

Cell-boundary diagnostics render full original factories at several integer cell
positions and compare complete 128 px cell crops. Their results are observations,
not permission to stitch per-cell artifacts, cover unseen catalogue permutations
or declare runtime coverage. Direction alpha summaries likewise do not qualify a
replacement compositing algorithm.

A later reviewed checkpoint may define typed artifact admission tied to actual
private catalogue owner/prefix and packet direction-layout identities. It must
cover unknown parking arrival orders and cache misses explicitly, retain source/
font/material/data versions, validate resource ownership, and prepare real uploads
and pipelines before installation. No native Ready constructor, placeholder font,
manual readiness flag, runtime JavaScript bridge or rendering activation is added
here. System-font reference pixels do not settle a distributable font/artifact
policy.

The qualified corpus contains 807 jobs, 604 unique complete RGBA images and
324,964,352 unique-image pixels. Every job was repeated in a fresh Chrome process.
The 66,585 ordered Canvas calls retain 7,365 distinct call records, including 12
records containing surrogate code units. There are 322 images with partial alpha.
The binary pack is 12,390,205 bytes; the final manifest is reported by the checker.
The largest declared job uses 129,263,600 bytes and 50,926,202 work units under the
explicit source-reference accounting model above.

The integer-cell diagnostics are **not byte invariant**. Against cell 1, cell 14
matched in these recordings, while cell 195 changed these complete crop bytes:

| Face | Base differing bytes | Emissive differing bytes |
| --- | ---: | ---: |
| crossing lit | 3 | 3 |
| give way | 10 | 0 |
| parking plate RES 11 | 318 | 0 |

No tolerance or normalization was applied. These observed differences independently
block assuming exact per-cell stitching for dynamic traffic prefixes. They do not
identify a generally safe patch rule. All original whole-atlas pixels remain in
the reference pack.

The exact exporter is pinned to LF by `scripts/.gitattributes`, so Windows
`core.autocrlf` cannot invalidate its recorded byte provenance on checkout.

A bounded local-only whole-request/source-writer/CPU binding slice is documented
in [rust-sign-atlas-artifacts.md](rust-sign-atlas-artifacts.md). Its sealed scope
and two-artifact catalogue establish no native rendering or runtime coverage.
