# Surveyed utility covers and drains

Source `src/map/utility.ts::coverGeometry` now has a Native World consumer.
The actual tile `utility` tuples are retained. The producer emits every manhole
(frame plus separate octagonal lid), five-bar drain and small oval hydrant cover,
with the Source nearest-clipped-street25m orientation and strict tie order.
Standing hydrants and phone boxes remain Source-ignored ground offers.

The existing funded TileBytes worker prepares one mesh, using the same actual
Source `capture_height` (terrain/TIN/profile minus kerb `drop_at`, Source ON_STREET).
The ordinary non-Source fallback follows its existing ground baseline. Direct
historical `World::load` wrappers without a worker loan remain their explicitly
limited baseline; normal funded tile jobs require the family. No arbitrary lift,
new actor, clock, mover, collision obstacle, cell override or footstep surface is
introduced. A production invariant checks the physical collector receipt is
unchanged across utility preparation.

Source's flat, double-sided cast-iron material uses the existing AreaFlatLit
source-ground overlay/depth policy. Append-only GroundUtility preserves old role
discriminants0..6 and the one-byte enum layout; it uses existing spatial batching,
not per-cover draws. Ground-level consumers recognize it; sun casters exclude it.
Actual submitted utility draws/triangles have dedicated counters. Authentic
utility draws are not misreported as missing-setts fallbacks.

Input/output/work and complete worker-phase checks precede clipping/output
allocation. The bounded single-mark template is under2KiB on the stack. The
worker funds source DTO/clip scratch and all current owners, with4MiB output and
20M work guards; unknown height/cancellation refuses the candidate. Noncaptured
append also prepays the old+new Vec-allocation overlap before growing any target.
Captured jobs use the existing typed RenderParts stage. The usual PreparedTile
CPU, actual chunk GPU/upload and Cache replacement checks carry the data through
publication/recovery/stale retirement; no family/global budget is raised.

Actual Home tile2_1 contains79 rows (33 manholes,40 drains,6 hydrant covers).
Source and the actual Native pure template produced1,667 ordered height queries,
1,228 triangles and zero Float32 coordinate differences. This comparison used a
flat geometry callback and does not qualify runtime terrain. The existing actual
World filter below separately checks real Source ground, normals, roles, complete
counts, no raised street obstacle and emits actual producer/partition/current+
candidate+upload invoices. Producer vertices are162,096B; Source's single-mesh
indexed geometry is88,084B. Native spatial partition bytes are measured by the
actual World filter, rather than assuming equal cross-cell deduplication.

Focused evidence: local `.codex-attachments/utility-source-comparison.json`,
`utility-observer-preflight.json`, coherent production/test declarations and
actual-module carrier. No game/GPU, Cargo or full Main/World/Core link was run.
The [negative-country kerb proof](rust-country-junction.md) is preserved; those
Source-authored outlines were not changed.

Root warm filters:

- `complete_templates_refund_failure_and_ignore_unrendered_source_kinds`
- `actual_2_1_surveyed_utility_covers_use_same_ground_and_render_only_role` (ignored actual-data case)

The existing Home runner adds `--utility-covers-check --seed-profile=<genuine-noon-Foot-profile>`
(and optional `--device-loss`). It enables the established R1/R2 source consumer,
walks existing genuine footways to three actual marks, captures eye/third/overhead,
checks real issued utility draws, returns to its original geography/heading, and
retains the ordinary route's recovery/save lifecycle. Dataset/observer SHA and
bounded route bytes/SHA are recorded. Device appearance, full-city breadth and
working-set/performance qualification remain Root's combined gates.

## R309 native review, 12 December 2026

The full Prague map supplied with this checkout lacks the optional survey.
The local test used the current offline producer with the same map grid.
See `.codex-attachments/r309-survey/comparison.json`, `map-proof.json`
and `pinned/proof.json`. All 54,645 original files were represented.
The Charles lamp and passage dependencies kept seven original tiles intact.
Only the isolated map includes the added rows. The [ledger](rust-port-status.md)
records failed attempts and remaining release work.

- [Drain at eye level](evidence/rust-rapier-r2-smoke/1797064329758-8552/drain-eye.png)
- [Hydrant cover](evidence/rust-rapier-r2-smoke/1797065009981-10132/pair-eye.png)
  and [the recovered view](evidence/rust-rapier-r2-smoke/1797065009981-10132/pair-eye-restored.png)
  shared SHA-256 `c7eab23ba7da9a2c5fe3e96b915a07ea5b23dfb14fe9060476311fa583ce3d1d`.
- [Third person](evidence/rust-rapier-r2-smoke/1797065009981-10132/cover-third.png)
  shows the cover on the left and a grate on the right. Small white paving seams
  remain visible. At [normal overhead zoom](evidence/rust-rapier-r2-smoke/1797065009981-10132/cover-overhead.png)
  the individual castings are tiny. Five utility draws submitted 676 triangles.
- [Device and lifecycle receipt](evidence/rust-rapier-r2-smoke/1797065009981-10132/result.json)
  includes the original support height, tile counts, rendered triangles and both exits.

## R310 local delivery

The launcher uses all 313,483 survey records on 5,828 tiles. The source is
IPR Praha DTMP_CUR_TMISZNAK_B (CC BY). The comparison with the cached input
is in `.codex-attachments/r309-survey/comparison.json`. To stage another copy,
use a new destination under an existing directory and keep the original public
assets and cached survey unchanged.

```powershell
node scripts/rust-prepare-survey.mjs .codex-attachments/r309-survey/praha/utility.json .codex-attachments/new-survey
```

The script verifies the producer and source pins, compares the survey-only
changes, regenerates the four existing passage banks and checks the Charles
rails. An optional third argument supplies an already prepared bank directory
such as `.codex-attachments/r310-map/praha_now`. Each decoded bank must retain
its original geometry and match the new input hashes. The original and surveyed
editions passed the same collision comparison on all seven affected tiles.
The [R310 device check](evidence/rust-rapier-r2-smoke/1797065733935-21496/result.json)
reproduced the R309 eye capture byte for byte with the previously excluded tiles
present. Other authored passages still need preparation and qualification.

R310 was withdrawn after the wider neighborhood check exposed a Jan Hus tile mismatch. The R323 local preview uses the R312 surveyed map. See [the square check](evidence/rust-rapier-r2-smoke/1797074773490-31896/result.json) and [launcher requirements](rust-native-playable.md).
