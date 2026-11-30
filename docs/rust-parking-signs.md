# Source effective parking-sign inputs

`sign_placement::parking` prepares the actual tile worker's traffic and direction
inputs, including paid-parking `kerbRows`/`parkingSigns`. It requires an admitted
complete asset, the actual ordered `DriveBatch`, complete parking sections and
crossings, and the caller's actual tile box/search flags. It does not create
traffic actors, placement colliders, height/ground owners, atlases or meshes.

`CatalogueOwner` owns a private identity and current immutable catalogue version.
It starts from an `Arc<raw::Asset>` and preserves the source's fixed atlas columns.
`TileInputs` independently owns private identity/current input-version metadata.
Its constructors borrow the registry's `&Arc<DriveBatch>`, validate the actual
graph owner (including empty batches), and retain that exact batch. Failed
admission never consumes the registry's only receipt. Batch order, duplicate
references and first-known source edge fields are used directly; no replacement
raw edges or clipped worker geometry are manufactured. Relevant edge fields are
immutable; mutable twins are not consumed by this algorithm.

Owners are not Clone. Cloneable snapshots only expose immutable data. A candidate
retains the exact catalogue owner/version, asset identity and input owner/version.
Serial `commit` compares private Arc identities and current version pointers,
returns the intact candidate on foreign/stale refusal, and advances a checked
revision on success, including when names are unchanged. Caller-provided numeric
tokens cannot authorize a commit. Retained old versions prevent pointer-reuse
ambiguity. Stale preparation must run again in full; indices are not remapped.
Commit performs no new allocation. Hosts must bound their in-flight jobs and
retired snapshots as part of the application scheduler's ownership policy.

Input replacement returns the old `Arc<DriveBatch>`. Consuming `retire` returns
the current one. The registry cancels jobs/drops snapshots and candidates, then
uses `Arc::try_unwrap` and the owning `DriveGraph::release`; outstanding versions
explicitly defer that release. Merely dropping a private batch would leave source
graph references. Graph edge/point leases remain charged until the actual final
edge Arc drops, even after graph removal. The new read-only `owns_batch` and
`retained_bytes_bound` helpers expose ownership and the existing conservative
receipt/edge charge. Repeated references are conservatively counted.

Source geometry order is retained: zones compute outer-ring bounds in section
order; first containing section wins, with holes. `kerbRows` gates on the graph's
offset path length but creates its row line from original raw points. Parking
orientation/kerb/divided-road/lane-offset thresholds are unchanged, including
preparing the unused left row of a one-way street before sign iteration skips it.
The private fallible line preparer uses the same source hypot helper, cumulative
segments, atan2 headings and binary interpolation, without a new movement system.

Sampling keeps source 10m row ends, 2m points, 70m repeats and 12m minimum remaining
length. It looks up the zone before tile/crossing rejection, resets spacing on a
code change, uses the exact half-open ownership and strict 5m crossing distance,
then requests both sign and plate indices before checking whether the sign failed.
A failed sign does not advance spacing, so later eligible samples retry both
requests. Source code-prefix parsing, plate names, reuse of an existing empty name
and the fixed atlas cutoff are retained. `Catalogue::index_in` shares the actual
public index algorithm while keeping all requests under one job budget.

Global signs are already Float32 when selected. Generated rows are tested against
the box as Float64 and only later become the final Float32 array; there is no
second ownership filter. Directions remain Float64 and are selected after parking.
Flags use the source's independent substring checks: `noparkingsigns` disables
generation, while `nosigns` still runs generation and catalogue requests but
suppresses both worker sign and direction delivery. Source-disabled delivery is
represented by None; it is not missing-data fallback.

One preparation budget covers complete visible asset/current catalogue, retained
batch/input capacities, candidate catalogue overlap, zone bounds, both row-line
buffers, selected/generated Float64 rows, final Float32 rows, direction copies and
the ordered index-request trace. Defaults are 128 MiB/100 million work units,
65,536 batch edges, 131,072 combined raw/offset/section/crossing vertices, 16,384
sections/rings, 4,096 polygons, four million samples and 131,072 index requests.
Local output limits remain 65,536 point rows and 16,384 directions, with existing
branch/label limits. Names are capped at 4,096, placement text at 16 MiB and each
string at 4,096 UTF16 units. Source coordinate admission is finite within one
million; array/ring shape admission is explicit. Limits can be lowered, not raised;
lowered input limits are checked even on previously prepared snapshots. All
resource errors discard fresh output and preserve both authoritative owners.

`scripts/rust-reference-parking-signs.mjs` executes actual unmodified graph,
Zones, private kerb-row, parking-sign and sign-index code, plus source-extracted
tile selection/generation/delivery statements. Its 53 cases cover 163 tile jobs
and 468 ordered index requests. Nine dense three-map cases are explicitly labelled
raw-declared inputs, not effective native-world qualification. Constructor cases
cover orientations, divided-road/length/crossing thresholds, repeated points,
holes/section priority, code patterns, graph duplicate/first-known fields, all
flag combinations and Float64-owned points that round outside their tile.
An additional 110-job prefix fills the fixed atlas before failed VIS sign/plate
requests repeat. Every final Float32 bit and selected Float64 direction matches.
The decoded fixture is 3,561,045 bytes with a 64 MiB inflation bound. Scoped
success/refusal allocation tests return to zero; the maximum new-owned peak is
11,094 bytes, within a maximum complete-job charge of 2,461,403 bytes. Identity,
replacement, deferred retirement and exact work-limit tests pass. These are CPU
correctness/allocation checks, not native performance measurements.

Native activation still needs the actual host registry/retirement queue, immutable
effective tile inputs, serial catalogue/atlas ownership, complete ready placement
providers and the separately qualified mesh/atlas/render paths. No native/main/lib
wiring is changed by this checkpoint.
