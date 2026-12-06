# Browser Police cold Graph ownership

R130's full DPR2 profile passed the earlier required-page GPU gate, then failed
before its first frame with `Limit("retained graph budget")`. Preserved input:
`rust-browser-smoke/1796558739074-22728/result.json`, frozen Wasm `86d3fec0…`.
Its last Traffic graph held 32,601,437 of 33,554,432 B (952,995 B available), all
25 street receipts ready, with no Police owner published.

The first fallible Graph allocation after the navigation-cohort barrier was
`Police::new -> View::new_source`: 1024 full `AvatarDrawPacket` tuples, plus
1024 wheel-history and car-input rows. The avatar uniforms alone exceed 5 MiB.
Following constructors also eagerly paid 1024 inline `Retired<CityVehicle>`
slots and Search's 2 MiB maximum name allowance. None of those absent payloads
is an existing live actor. The old refusal and GPU-failure receipts are retained.

## Actual retained and replacement owners

* The browser View starts with eight paid car/history and packet rows. Person
  room follows the existing complete pre-prefix `pose_room`; car room covers
  the whole current Traffic/Police/Motion/controlled Police union plus the same
  one patrol, one chaser and four roadblock births. Both remain bounded by the
  original primary 1024. No nearest/visible subset chooses these CPU records.
* The exact View quote is `size_of::<View>() + cars * (size_of::<Wheel>() +
  size_of::<police_cars::Instance>()) + people * size_of::<(usize, CityActorId,
  AvatarDrawPacket)>()`. Target-specific `size_of` includes headers/padding.
  Growth reserves the entire new payload while the old payload is still paid,
  allocates all three buffers, then moves the existing full-ID histories and
  packets. Old buffers drop before their old credit is released. Refusal leaves
  the accepted picture unchanged and exposes `same_graph_police_cpu_picture`.
  No asynchronous Queue operation borrows these CPU Vecs; the separate existing
  GPU pose replacement still retains current/candidate/upload credit through
  real ActorUpload ACK and installation.
* Full Source State starts with zero retired-rental payload rows. Its existing
  Storage prepays the exact replacement `Retired` Vec before the Native
  retirement callback changes contact notices or moves the same lease/body.
  Historical Native defaults retain their original preallocated capacities.
* Source Search prepays `size_of::<Search>() + 3000 * (size_of::<Arc<str>>() +
  size_of::<GraphMemory>())`. Before each unique Arc clone it obtains a real
  Graph loan for the padded string allocation (Arc header plus actual bytes),
  so names remain paid even after their original Network retires. There is no
  per-search-step Vec allocation. Reset drops the retained names before their
  loans; the handle banks stay paid until Search drops. The existing 3000-name
  and cumulative `len + 32 <= 2 MiB` semantic checks, order, ties and RNG remain.
  Historical `Search::new` keeps its previous whole allowance.
* An active `Look` separately owns its actual selected name loan, including for
  historical callers. It can survive the query Scratch, Network, a Search
  generation reset, and Search destruction. Network caches its largest actual
  node-name length while adding the same authenticated endpoints (one paid
  `usize` added to its existing base quote). Before any old-Look mutation or
  route RNG, a possible replacement prepays that measured extent; publication
  shrinks the same loan to the selected padded string bytes using the existing
  Lease retain operation. A no-node result drops the unused loan. No graph
  scan, string clone order, tie, route or random sampling changes occur.
  A refused prepayment preserves the old timer, node, visited state and RNG;
  a refused visited-name loan also preserves the valid old Look timer.

The same scene/issuer/model checks still precede Source policy effects. CPU
room and both actual GPU roles must be ready before the existing Source prefix
can construct officers, change timers or consume RNG. All fallible startup work
still precedes the sole Wanted transfer. No Graph/Cache/GPU cap changes.

## Focused checks

Parser and source/diff checks are lane-local. Compilation and execution belong
to the next coherent Root batch; none is claimed by this return:

* Core `police::routes::search::retained_tests` (five tests: exact visited-name
  lifetime, failed-credit rollback/reset, the unchanged 3000-corner limit, active
  Look ownership through generation/Network/Search drop for both constructors,
  and old-Look/timer/visited/RNG preservation on failed replacement funding).
* Native `native_police_view::retained_room_tests::source_cpu_picture_grows_after_funding_and_preserves_full_id_history_on_refusal`.
* Existing Native `native_police::arrival_retirement_tests::actual_full_source_storage_keeps_transient_officers_and_refunds_return_room`
  now checks empty initial retirement room and funded replacement refusal.
* Existing Web `police::pose_room_tests::complete_police_prefix_room_covers_births_without_shrinking_live_policy`
  also checks complete car room and overflow.

The ordinary full-profile browser cold/moving/recovery route remains the actual
acceptance gate. This change does not claim that every possible maximum Police
population or a current-plus-restore-candidate city fits the 32 MiB Graph budget.

## First Scene admission: pending births are not cold initialization

R135b `rust-browser-smoke/1796561737654-27076/result.json` got past the cold
Graph constructor refusal, then failed `Police next actual sole solve:
ForeignSource` before its first frame. City, player-owner and actual Scene epochs
were all1; Scene had0 steps, R2 was null and owner.live was false. Police had no
cars/officers or published births. This was the initial admission phase, not a
foreign map or stale epoch.

`City::prepare` requested `Scene::r2_next_sequence` unconditionally to release a
previous post-solve Police birth, before its later `owner.ready` installed the
first actual R2 bodies. The strict getter correctly refused the absent R2
authority. It is unchanged. Read-only predicates now inspect the existing Traffic
birth record and Police Chase birth markers; the release/getter block runs only
if either has a real pending birth. With none, the original Plan, support checks,
owner.ready/body installation and first actual contact-stamp path run normally.
A genuine pending birth on an uninitialized Scene still fails the getter; wrong
epoch/sequence or missing support still refuse/hold through the original release
methods. There is no provisional sequence, Scene, readback, solve or time/RNG
advance added. Native scheduling and its existing sequence wrapper are unchanged.

Affected existing cases (declarations/execution remain Root's combined gates):

* `real_home_two_chassis_share_one_step_keys_support_and_wheels` now asserts the
  real cold query bootstrap cannot mint a sequence, while actual body/R2
  installation can. Its existing cold no-Original path checks the same ordering.
* `source_car_seal_bank_is_heap_paid_and_transactional_on_one_mib_stack` checks
  cold Traffic owns no sealed birth record.
* `actual_full_source_storage_keeps_transient_officers_and_refunds_return_room`
  checks the empty owner's predicate and the existing actual leased car's release
  consumer: wrong epoch/sequence refuse, missing ground retains its birth/held
  state, and ready release preserves its full ID/pose/damage. This private CPU
  consumer case does not certify a physical birth's producer or Scene receipt.

## Mandatory Network preparation after cold admission

The R135b capture had33,028,929/33,554,432 Graph bytes retained, leaving525,503.
Wanted's ordinary in-car speed-limit check prepares the same emergency Network.
Its old wasm formula quoted3,504,100 base bytes plus901,892 for the actual381
emergency edges:4,405,992 total. Source limits and routes were not the problem;
the empty250,000-entry candidate Vec and a historical maximum allowance were
reserved before an actual walk query.

Network now prepays typed actual Edge storage, both hash tables (including load,
control/group/alignment bytes), bounded geometric link-Vec capacities, padded
owned Arc names and the drive midline point/cumulative/angle capacities, including the old Vec capacity during
construction reallocation. Actual
post-construction capacities are checked before escape. Previously retained graph
edge payloads keep their existing edge-owned leases. Snapshot replacement retains
both complete loans; refusal drops the candidate without replacing the accepted
Network. Sorting unique learning orders now uses in-place unstable sort, removing
the second Edge Vec and sort buffer; original links, endpoint state and Source
learning order are rebuilt in precisely the same order.

The existing u16 scratch grows before each actual ordered callback append, funded
by the same GraphBudget. Old allocation and loan survive through reserve; failure
clears only the unpublished query prefix. The semantic250,000 callbacks, duplicate
receipts, strict full graph/Arc identity validation, tie behavior and65,536 edge
union remain unchanged. Actual retained scratch credit is included in
Network::retained_bytes; candidate_storage_bytes remains the unchanged500,000B
maximum, rather than a claim that every cold Network owns that allocation.

Current actual Ujezd index SHA256 is
`d908d74d9ab9bdc0ca6be5816a6d41bd8235d0b3992f0fb0087ff4ce7edf7052`.
Its25 files reproduce352 unique drive and1873 walk edges (the captured2225),
including29 admissible emergency walk edges and1475 raw emergency points.
The captured Graph's15562 points also include derived graph storage; it is not
relabeled as this raw count. All25 input hashes are retained privately. Wasm
compile-time upper-layout assertions bound the production typed quote to231,528B,
including headers/padding; two snapshots are at most463,056B, leaving62,447B of
the captured room before actual query scratch. This is a conservative source
formula proof, not another executed Wasm diagnostic or runtime fit claim.

Focused existing carrier: compact_ordered_police_candidates_preserve_duplicate_ties_and_replacement_owners
now checks unfunded first scratch growth preserves credit/cohort and unchanged
duplicate/tie callbacks after recovery. The same police_routes carrier includes
ignored actual_ujezd_network_two_snapshots_fit_captured_browser_headroom;
set SOP_POLICE_ROUTE_DATA to the actual Ujezd map and run it explicitly. It prints
actual native or Wasm quote/overlap, checks source counts, first speed-limit query,
old/new paid ownership and full final refund. The captured525,503 room assertion
is Wasm-only; a64-bit test is not a Wasm layout measurement.

Lane checks: Rust parser and diff/source checks only. The one earlier frozen-e9d
Wasm size diagnostic used127 unchanged exact artifact hashes and evaluated typed
bank constants, but also reported two absent sparse include_bytes fixtures; it
was not a clean declaration pass. No SOP dependency rebuild or second diagnostic
was performed. Coherent declarations/execution and ordinary browser first-frame,
in-car and recovery acceptance remain Root's combined gates.

The separate pursuit route/lookout Scratch maximum reservations still require
actual-obligation funding as the immediate follow-on. This Network change does
not claim that those later route/search paths or maximum Police activity fit.

## Pursuit/search follow-on: actual obligations, same semantic limits

Network preparation alone did not fund a pursuit route: Police's old
Scratch::new reserved12MiB twice plus maximum path, backtrace and slice banks,
exceeding30MiB. Lost-sight lookout also reserved the default maximum path output
although it returns only the independently prepaid Look name. Those paths now use
two narrow additions to the existing Scratch owner; other walking/driving callers
keep the historical constructor and quote unchanged.

Police route Scratch retains the existing4KiB header/small-allocation margin and
atomically grows the SAME Lease before actual allocation. Node/hash and heap work
retain their original semantic byte meter and twice-live peak allowance. Traced
links/pieces and owner/span Vecs pay four slots per append (geometric capacity
plus old/new realloc); the largest actual slice temporary is paid separately.
The output pays its exact point count before growth, with the existing96B/point
construction/retained allowance. Counting a slice uses the identical strict
Source inequalities and is charged to the existing query-work meter. Backtrace
node text now borrows the same immutable raw node name instead of repeatedly
allocating a temporary Arc. All source endpoints, midlines, reverse/twin rules,
path/foot costs, tie/iteration order and semantic search/output limits remain.

The existing Lease acquires the checked point/byte delta as one ordinary atomic
budget transaction, transfers those counters once and drops the zeroed delta.
Failure rolls back partial acquisition and leaves the original lease unchanged.
New actual staging/output counters publish only after that admission. Final Way
payload/header/vector capacities and its prepaid point/byte escrow are validated
while all buffers and scratch still live; only then does the original finish
retain the escaping output credit. Refusal drops real payloads with their
still-owned scratch; it cannot replace an earlier accepted Way.

Lost-sight strict Dijkstra pays the whole actual immutable Network cohort before
any old-Look mutation or RNG. Each successful relaxation comes from one directed
link; two initial entries also cover a coincident start node. The same244 real
Ujezd nodes,762 directed links, two starts and maximum11B node name quote233,252B
(including the twice-live search allowance and4KiB margin), with no nonexistent
path output. The original6002-node/12004-heap/3MiB semantic limits still guard
operations. The selected Look name keeps its separate exact retained credit.
This bound is a source/data proof, not an executed browser fit claim.

Affected existing checks: emergency_routes_keep_source_raw_mid_reverse_and_path_cost_with_real_leases
now uses a512KiB graph to exercise genuine reverse/mixed routes and simultaneous
Ways, plus failed funding without changing/refunding an accepted Way. The existing
active_look_credit_refusal_precedes_timer_visited_and_rng_mutation exercises both
name-prepay and complete-search-prepay failure. New unit coverage in the existing
routing module is actual_police_scratch_grows_before_allocation_and_refunds_failed_delta
(including point-counter rollback on byte refusal, unchanged historical maximum
constructor, actual heap/output and final refund). The existing ignored actual
Ujezd case now also routes between real connected source endpoints and checks
scratch/Way refund. Lane checks remain five Rust parser passes and diff review;
coherent compilation, CPU execution and ordinary browser in-car/pursuit/recovery
acceptance belong to Root. No Cargo, link, GPU or second private metadata pass.


## R140 first patrol: quote the actual guaranteed uniform controllers

The preserved R140 browser receipt1796567463286-24776 reaches Scene1 with
Graph33,317,125/33,554,432B (237,307B free). Police's route Network is already
prepared (236,352B routing owner including its8,192B wrapper), stamp1 is accepted,
and there are no Police cars/officers yet. The next ordinary patrol calls
capacity before its constructor/RNG. SourceStorage previously reserved the
historical256KiB controller maximum for EACH of the two guaranteed uniform
roles. That first-role allocation cannot fit the remaining Graph room. This is
a later constructor obligation, not evidence that an old Network leaked.

PreparedAvatar now exposes a typed preconstruction quote from its actual rig.
The eleven evaluator Vecs pay n times2*AvatarLocal + DMat4 +2*[f64;3] +
2*[f64;4] +2*bool +2*f64. The same constructor uses exact-sized collect/clone/vec
allocations; actual retained capacities are checked against that quote before
publishing a controller. Both actual uniform GLBs have82nodes:

- male-adult-10.glb:1,045,884B,
  SHA256ff416bd1bdb35058b07d0a5e60803acd85cb42a4c5fb632143cb87eb47ee8f4a.
- female-adult-05.glb:1,122,744B,
  SHA2561389b65afc5c0f2e734e673a66fea878725d2dc1f37552e6505cfcce5afa569f.

Their evaluator heaps are82*418=34,276B each. The construction quote additionally
pays the existing3GazeJoint/2Leg temporary Vec payloads and four bounded64B bone
name/error-format slots; corrections then retain inline arrays. The existing
256KiB controller validation ceiling and64MiB prepared-avatar ceiling remain.
Historical callers still use their original reservations. This source/type
calculation is not an executed Wasm sizing or full-profile fit claim.

SourceStorage first pays a temporary GraphMemory staging Vec/header, then ALL
missing controller heap/construction loans for BOTH roles before either actual
constructor. Existing role slots/controller-credit slots were separately paid
by reserve. Failure before or during construction drops any new controllers
before their still-owned loans, restores both role lengths and retains existing
controllers; it consumes no actor lease, ordinal or RNG. Success moves the loans
into the existing lifetime owner. The small construction allowance stays paid
until controller retirement, rather than borrowing future destruction credit.
State's field order drops cars/officers/controller pools before SourceStorage.
The same existing status reports both typed controller quotes.

The existing Native filter
native_police::arrival_retirement_tests::actual_full_source_storage_keeps_transient_officers_and_refunds_return_room
now first permits exactly one role but refuses the two-role transaction, checks
both pools/credits/ordinal/leases unchanged, then admits both within the captured
237,307B envelope before running its original17-car/officer/arrival/refund path.
World test target avatar_prepared, filter
complete_cpu_bundle_bounds_and_separates_uploaded_pixels_from_retained_actor_resources
checks the quote against the actual constructed controller before/after pixel
release. Lane validation is Rust parser-only and diff/source review. Coherent
compilation, both CPU filters and actual full browser first-frame/pursuit/recovery
remain Root's combined acceptance gates; no Cargo/link/GPU ran in this lane.
