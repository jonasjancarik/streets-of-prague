# Source ramp and road-grade wrapper contracts

`levels::SourceRamps` and `levels::SourceGrades` pair immutable source inputs with
their preparation indices. Their fallible callbacks preserve readiness errors
instead of converting missing data to NaN. They reuse the existing level sampler
implementation and keep its existing native API available.

An empty ramp list preserves the original base callback, including its side
argument. An installed ramp callback takes only x and y: its base call receives
an omitted side, even when its own caller requested water or a terrace. Fallback
ramps run only after a certified nonfinite measured result; base errors propagate
immediately. Prepared distance checks use the same finite V8 hypot arithmetic as
the other source world helpers.

Road grades preserve the original side on base calls and bypass fitting only for
boolean true or numeric label 1. Their index now uses the source numeric cell key
`i * 65536 + j` per level, including aliases between distinct cell coordinates.
Source order, nearest-score ties, camber, shoulder blending and no-base full fits
remain intact. Degenerate source segments preserve NaN comparison/truthiness
behavior; they are not silently discarded. Index query arithmetic is checked so
out-of-domain legacy inputs cannot overflow integer keys.

The actual unmodified TypeScript ramp and magistrala wrappers provide 68,364
reference queries across 16 cases, including previously recorded map structures,
fallbacks, overlapping grades, empty/degenerate ramps, numeric-key aliases and
the complete grade-over-ramp composition. Every f64 output bit and ordered
side-bearing base call matches, with NaNs compared as NaN. The existing level
lattice, road-selection and Canvas-mask checks also pass. Fifteen thousand
prepared composed queries allocate and deallocate nothing.

Preparation explicitly bounds ramp count to 65,536, vertices to 131,072 and
borrowed/owned preparation bytes to 64 MiB. Road-grade preparation bounds parts
to 65,536, bin insertions to one million and conservative map/vector storage to
64 MiB. Resource refusal does not publish a partial index. Native query positions
and reference heights are finite and within ±1,000,000; source metadata bounds
and invalid-input errors remain separate from certified absence.

This closes wrapper arithmetic and call semantics. Effective ground selection,
the complete terrain/road/bridge/kerb stack, source grade refinement boxes and
native provider admission remain separate gates. These checks establish no
performance gain.

```text
node scripts/rust-reference-height-wrappers.mjs
scripts/rust.ps1 test -p sop-world --test height_wrappers --test levels --test level_roads --locked --offline
```
