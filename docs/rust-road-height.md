# Source longitudinal road height

`sop_world::road_height` ports the complete `roadProfiles.ts` metadata reader,
cubic longitudinal/cross-slope sampler and derived bounds. The reader compares
source area/build/version, shape, tile-name syntax and numeric safety checks.
It preserves source-accepted tile strings, including leading zeros. Native
preparation applies explicit scalar/metadata resource bounds separately from
source reader acceptance; large source-accepted coordinates are not silently
reclassified as absent.

Prepared queries preserve source truthiness and base-call short circuits. Water
or terrace requests return the original base. Outside/feathered queries call it
exactly as the source does; fully fitted queries do not require it. A fallible
base provider stays fallible, and certified source nonfinite numeric results are
preserved rather than replaced with zero. `Option<Side>` distinguishes an omitted
argument (`None`, source `undefined`), boolean false, and numeric label 0. This
wrapper has no default side: omitted arguments reach the base unchanged.

The actual unmodified TypeScript reader, sampler and bounds provide the oracle.
All 23,256 queries across 17 profiles match exact f64 output bits and ordered base
calls, including fallible/NaN/infinite bases. Nineteen metadata cases match source
acceptance. The installed Praha fit is dated 2026-11-06, while the current Praha
map is 2026-11-29; source acceptance correctly returns none for that mismatched
build. A separate matching-build reference checks the actual fitted coefficients.

Prepared first/repeated queries perform no allocation or deallocation in 20,000
checks. Invalid native query coordinates fail before touching the base provider.
Strict all-target Clippy and shared Wasm checks pass. These are scalar/resource
checks, not road rendering or measured native frame times.

This helper does not by itself complete `tileWorker::groundAt`. The effective
ground data/revision, source ramp and road-surface wrappers, bridge-walk and kerb
data, and their exact composition order remain required before native provider
admission. Network/missing-file failures must not become a guessed absent fit.
