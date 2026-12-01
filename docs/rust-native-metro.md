# Native paid Metro: arrival foundation

This work is a prerequisite for the paid Metro trip. It does not yet enable rides,
create a virtual train, relocate actors, or claim complete Source transit support.
Physical remains the sole selectable handling mode.

## Real Footfall and people weights

`footfall.ts:38–47` decodes the red channel without colour conversion and stores
`(red/255)^2` in Float32Array. The Core `footfall` module keeps that precision,
source bilinear operation order, midpoint pull `(0.02 + busy)^1.5`, and
`spawn.ts:3–22` ordered cumulative selection. A selection consumes two shared RNG
draws per attempt, up to eight attempts, with no constructor/identity adoption.
The current native profile covers the real raster and Source's clamped edge
samples; the separate countryside `Footfall.beyond` callback is not installed.
Metro arrivals must stay in the actual map coverage.

`native_footfall::Work::reserve(index, graph, epoch)` owns the real MapIndex Arc,
opaque actual WalkGraph owner, and a 32 MiB reservation on the existing shared
GraphBudget before any asset read. `fetch(&Assets)` reads only footfall.json
(64 KiB) and footfall.png (1 MiB) through the existing bounded asset loader.
`run(meta,png)` belongs on a bounded cold worker. `Finished::publish` refuses
cancelled work, stale epochs, or foreign index/graph owners. A failed result keeps
its staging reservation until completion is acknowledged/dropped.

The 32 MiB allowance covers bounded encoded capacities, the PNG decoder's 8 MiB
allocation cap, at most 16 MiB expanded pixels, the bounded 4 MiB index pin, and
job metadata. Real retained float samples and owner/header pins are additionally
reserved before allocation. No graph/global budget is raised. Input dimensions
and centimetre-rounded map box must match the actual MapIndex; equal dimensions,
area strings, or bounding boxes cannot substitute a foreign owner.

`Prepared::sampler(index, &graph, actual_edges)` borrows the actual graph and edge
list while weights can be used, preventing graph mutation from making a sampler
stale. It checks every edge's graph owner and live references. The raster receipt
retains no World/chunk or actor and cannot authorize placement by itself. Arrival
still needs actual NativeKnown collision/Support and kept-person policy.

## Focused CPU check

From the dedicated worktree, using its separate Cargo target:

```powershell
./scripts/rust.ps1 @('test','--locked','--offline','-p','sop-core','--lib','footfall::tests')
./scripts/rust.ps1 @('test','--locked','--offline','-p','sop-native','--test','native_footfall','--','--include-ignored','--skip','assets::tests','--nocapture')
```

The native actual-data check requires the unchanged local public/data/praha_now
index and raster. It checks real decoding, owner/epoch refusal, cancellation,
shared-budget exhaustion and retirement. It is not a GPU/game or transit proof.
The two owned native checks and two Core checks pass. The actual Praha receipt
retains 6,998,301 budget bytes (raster plus map/owner pins), and the unchanged foot
seed samples 0.01422682499456707. The carrier also imports the existing Assets
loopback HTTP test; its socket was refused by the sandbox (10013), so that
unrelated existing test is excluded from this focused command.

## Subsequent paid trip integration

The trip must hold ordinary street simulation while preserving sound context;
advance the real Clock only by the Source trip timeline; retain mission dt,
original Hatch, loose bodies, bags and rental owner; use actual train/tunnel
geometry and Source watch camera; and perform Source kept-actor-aware arrival.
R1 wall-time debt must be discarded during the hold, without begin/finish_fixed.
No-ticket/inspector behavior stays explicitly unavailable in the first paid slice.
Command Travel is not an arrival primitive because it replaces unrelated owners.

## Existing-person arrival seam

`Crowd::relocate_at` performs Source main.ts1006–1007's exact edge/station,
Walk/vx/vy writes, then the existing Crowd.place path (people.ts443–477). It
moves the actual Civilian temporarily out of its vector and restores the same
insertion index even on a fault. It does not construct/copy an actor or lease,
reroll Look, reset animation/injury/jump, or own another movement solver.

`NativeCrowd::preflight_arrival` refuses a retained pending constructor before
RNG. `relocate_for_arrival(&PeopleSampler, &Ground, shared_rng)` runs once after
real local preparation and keeps the actual active mission contact fixed. Its
non-Clone receipt authenticates the same Crowd owner and lists only actual moved
IDs. `arrival_support_ready(&receipt, &Ground)` may retry real support/extraction
without rerunning placement/RNG. A genuine empty sampler leaves people in place;
those unpicked people and distant kept contacts do not deadlock arrival.
Unexpected errors after any draw/mutation latch the actual native Crowd fault.

This relocates the already-admitted native bounded cohort. Source's complete
peopleWanted density and add/trim producer are still missing and are not claimed
by this seam. A logical actor test checks same leases/Look/order, the kept mission
person, genuine empty selection and foreign-receipt refusal; it is not a GPU
appearance-readiness claim.
