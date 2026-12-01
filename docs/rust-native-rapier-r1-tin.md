# R1 genuine Praha TIN source preparation

This CPU-only slice completes the existing captured TileJob for actual Praha
tile `52_61`. It does not activate a full-map native R1 profile. Native admission
still has the accepted Újezd Home/catalogue restrictions; the ordinary/default
World path, current movement authorities and all logical Source saves stay intact.

The observable next integration is the same genuine Praha starting street near
`[-4191.7087,2248.0277]`, with genuine surveyed terrain, road/kerb support and the
declared bridge level +1 available to the existing Rapier cooker. This preparation
does not qualify an ordinary drive, a contact, a rendered view or performance.

## Source and shared kernels

`TileBytes::build_r1` now requires the actual TIN file exactly when the selected
MapIndex declares it. Positive absence, missing file, decode failure and bounded
refusal remain distinct. The requested tile bounds and TIN header must agree.
The existing `File::build` algorithm still owns constrained triangulation and
Source side-label propagation; captured preparation adds limits/cancellation to
that same algorithm. Its genuine failed-constraint semantics are retained:
actual `52_61` has 2,879 kept and 28 lost constraints in both paths. Exhausting the
capture work allowance aborts preparation and cannot be counted as a Source loss.

The new f64 face visitors run before the established Float32 projection. Ordinary
TIN rendering wraps the same terrain and road-plane intersection kernels. Capture
feeds both sealed IR and retained render components from those f64 faces, with
the existing actual terrace/stair/kerb priority cuts and bridge visitors. No mesh
readback supplies collision data. `Tin::sample` and its actual lattice fallback
remain the native support producer; a missing declared TIN never selects fallback.
Only genuine bridges are admitted; actual west-neighbour `51_61` has a tunnel and
continues to refuse. There is no tunnel or full Source ground-wrapper claim.

The existing authenticated facade seam also checks the exact encoded TIN key
`tiles/52_61.tin.bin.gz` before any optional whole-parent display replacement.
No cache schema, Source assets, render roles, ChunkArc ownership or shader changed.

Inputs are the public `praha_now` build of 29 November 2026:

| Input | Bytes | SHA-256 |
| --- | ---: | --- |
| index.json | 1,549,354 | `72930072310bf5abf64e0d103c6220e07510b0f34168966f73287c5b1153a1be` |
| 52_61.tin.bin.gz | 32,523 | `52ec65308a2b9a917533e7dce19822bf4b51413e5d7403d8fe9a82a1c3bc0511` |
| 52_61.json | 177,907 | `f47b65ca189fa4f0d1ce97d0162f0c021401686e9c8be2bd898f8854353a3ea4` |
| 52_61.height.bin.gz | 2,070 | `aaf2e0fc69c57c9ab787449da4b432eb116ab9e45a6291b4ee9a96d3a73d55e4` |
| 52_61.levels.bin.gz | 220 | `e0b5d1e20bd43968483c521240450c9bc51a8ad89dbc34f5e6ef9a1d769c7659` |
| 52_61.ipr.bin.gz | 39,224 | `79d5907656717e2ea2ef02d09f5ab04a3e7a10d5db8789d8dd27c2bfc5d1d203` |

## Cold bounds and phase ownership

The capture-only TIN boundary is 1 MiB decoded, 8,192 points, 8,192 input
segments, 32,768 split segments/line indices, 65,536 side-height entries including
growth, 262,144 aggregate lookup references, an 8 MiB final TIN owner and 100M
logical preparation work. Count checks precede nested decode allocation; split,
height and lookup checks precede their growth. Cancellation is checked between
bounded source operations. Initial Delaunay work is conservatively charged n²;
its bounded library call itself is not asynchronously interrupted. Empty bin
visits, constraint rings/scans and subsequent labels/lookups also consume work.

TIN decode/triangulation finishes BEFORE IPR decode, World surface generation,
stair masks and render partitioning. Its conservative 32 MiB logical working
reservation covers these simultaneous categories under the closed input caps:

| Early TIN category | Reservation |
| --- | ---: |
| Decoded TIN Vec | separately measured, at most 1 MiB plus bounded sentinel |
| Decoded File/height growth and decoder arrays | 3 MiB |
| Delaunay/constraints, triangle/label/queue arrays | 4 MiB |
| Point bins, split chains, directed side/edge lookup records | 17 MiB |
| Final cell/step maps and vector growth for aggregate references | 6 MiB |
| Working records/headroom | 2 MiB |

The working subtotal is 32 MiB, plus the separately measured decoded input Vec.
Map reservations use conservative cold record allowances; they are logical
owned-buffer limits, not allocator or process-RSS guarantees. The encoded facade
Vec, encoded required inputs, decoded metadata allowance, retained survey index,
source input owners and existing collector lookup are counted live beside this
phase before it begins. The post-TIN/level input category is checked against the
EXISTING 48 MiB input/metadata category before World construction. The final TIN
owner sits inside that category; its 32 MiB transient credit does not overlap the
later 336 MiB capture recipe. The optional pavement budget therefore retains its
existing `336 MiB + actual encoded facade capacity` baseline, and its own observed
live-buffer check. No extra simultaneous 32 MiB category is added.

Final publication still subtracts every live owner from the existing 384 MiB
worker permit. Tile96 MiB, Scene64 MiB (records included, shapes at most63 MiB),
cache768 MiB, jobs2 and GPU512 MiB are unchanged. Shared MapIndex/TileSources
lifetimes remain separately host-owned costs; this tile result does not solve
the queued full-map shared-context admission/accounting problem.

## Actual CPU result with the pavement prerequisite

| Measure | Actual 52_61 |
| --- | ---: |
| TIN decoded / retained | 64,723 /1,464,048 B |
| TIN points / triangles / logical work | 6,683 /13,156 /45,048,168 |
| Post-TIN/levels input category | 9,775,666 B of48 MiB |
| Early TIN planned peak, all actual inputs plus32 MiB work | 42,632,875 B of384 MiB |
| Sealed IR layers / indexed vertices / triangles | 9 /100,758 /107,690 |
| Processed source corners / authored degenerates | 323,070 /538 |
| IR retained / peak including lookup | 5,431,504 /9,724,112 B |
| Final CPU tile, no fine cache or catalogue | 21,824,199 B |
| Normal GPU payload (not uploaded) | 5,711,332 B |
| Monolithic reference / staged complete chunks | 121 /121 |
| Cook converted input / shape reservation | 3,710,472 /32,441,888 B |

All twelve kinds are Complete or SourceAbsent. Bridge deck and walls retain
actual level +1; tunnel kinds are SourceAbsent for this tile only. The f64 source
IR expands to every original input face/sequence, and the staged render path
checks all existing attributes, roles and material policy. The ordinary and
captured TIN retain identical triangulation, labels, split segments, height bits,
lookup order and all terrain render vertex words; the existing Source TIN fixture
also exercises road-plane clipping and reversed subject winding. Actual native
support at the starting point is12.446802836470885, versus TIN base12.566802836470885,
including the genuine current kerb drop of0.12m.

Checks pass:90 World unit cases (two existing optional cases ignored), three
existing Source TIN integration cases, the actual native cook/install test,
strict World library/tests, strict native all-target checks with and without
`rapier-physics`, and app/render Wasm. Focused checks cover real
declared/missing/corrupt/oversized TIN, work/cancellation
refusal, actual tunnel refusal, sealed World/index/digest identity, and real
Rapier cook/install of this packet with zero props/steps. Tests do not admit a
fake native Home, create contacts or change the Scene clock.

Reproduce the CPU source checks with `cargo test -p sop-world --lib` and the
existing Source fixture with `cargo test -p sop-world --test tin`. The actual cook
check is `cargo test -p sop-native --test native_physics --features rapier-physics
actual_praha_tin_capture -- --nocapture`. Native generic Home/catalogue admission,
map-wide shared-owner accounting, genuine mapped bin eligibility, neighbouring
tunnels and real streamed movement remain separate required follow-ons.
