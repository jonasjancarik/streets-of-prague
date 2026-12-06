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
