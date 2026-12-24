# 047 · What should be able to stop Prague?

**Design review, 22 December 2026. No implementation in this review.** This is
the proposed next step for [046](046-windows-native.md). The [dependency
inventory](047-windows-wait-inventory.md) gives the checks, exceptions, source
locations and failure cases. The [local handover](../.codex-attachments/r2-check/HANDOVER-WINDOWS-ARCHITECTURE.md)
identifies the preserved builds, patches, recordings and commands.

## Recommendation

Keep Rust, Rapier, wgpu, DX12 and the 60 Hz simulation. Keep a single thread
in charge of changing the game world. **Give one place authority to postpone
a live simulation step, before anything about that step has changed.** It
must be able to name the actor, action or contact at risk and the exact
missing data. Rendering and background work have their own deadlines.

A player driving onto a bridge needs its deck, the correct height, its
barriers and any vehicle they could hit. A refuse truck that has yet to
appear needs a safe place to start. Today either can delay the player's
next movement. The truck should wait for a valid place, then check it again
before entering traffic. Once on the road it gets the same protection as
every other live body, including off camera.

## What we measured

The R127 walk crossed Charles Bridge twice at 1080p High, with steady running
input and FIFO presentation. It covered 2,367 m in 324.84 s at **59.94 FPS**.
There were **30 gaps ≥50 ms between physics advances** and **22 between
completed world steps**. The longest world gap was 116.63 ms. Only one
render interval reached 50 ms. Counting frames alone misses the complaint.

| R127 frame | Physics step | Completed world | What happened |
| --- | ---: | ---: | --- |
| 863 | 847 | 847 | Completed normally |
| 864 | 848 | 847 | Physics moved the player. Refuse collection held the tail of the step |
| 865 | 848 | 848 | The previous step finished with the same position |
| 866 | 848 | 848 | The clock discarded the first elapsed interval after the hold |
| 867 | 848 | 848 | 16.37 ms accumulated, just short of one step |
| 868 | 849 | 849 | The player moved again, 66.29 ms after frame 864 |

This sequence is visible in `bridgeB51/trace.json`. The timer behavior
follows `native_physics_host.rs:174–179` and `native_physics_main/clock.rs:46–79`.
A faster collision cache alone cannot remove that amplification.

Of 59 frames with a recorded simulation wait, only 44 set `fixed_step_held`
and six also reported missing required tiles. The 59 frames form 31 runs,
eight at least 50 ms long, totaling 984 ms across **all** runs. Refuse
collection accounted for 449 ms, collision cooking for 250 ms and medical
work for 201 ms. These are top-level attributions. A service can be
waiting on collision preparation, so adding its nested timings double
counts the delay. The walkthrough below explains that overlap.

The final experiment isolated a different source of choppiness. Loss of
spare room destroyed prepared startup streets on the event thread. R129
sent them through the existing retirement worker. In two short diagnostic
runs the maximum handoff fell from 62.0 to 0.049 ms. Releasing 21 entries
(586 MiB) took 82.5 ms on the worker with their memory still charged.
That is one pair of traces, with extra timing enabled. It says nothing
about sustained performance of the design below.

## Proposed design

### 1. Ask for the data a consumer uses

Retain the existing map index, coverage queries, cache tickets and workers.
Use one entry for a street generation. It can own CPU ground and logic
data, a reusable collision description, a live Rapier shape set and a
render page. Each can become available independently. A height query
doesn't need an uploaded mesh. An unchanged collision source can survive
an image-only replacement after verifying its identity. Keep generation
checks for every result and a separate device generation for GPU objects.

Pass the data needed by a consumer and its urgency separately. There are
only three scheduling priorities.

| Priority | Examples | When something is missing |
| --- | --- | --- |
| Needed for this step | Current and swept ground, a live contact, an occupied vehicle, an authoritative effect due now | Pin the exact inputs. If no valid version can cover the step, hold before solving and report the dependency |
| Likely to be needed soon | Stopping distance and turns, a service route, an approaching tram, visible street and approaching camera | Prepare by estimated time of use. Keep the valid current version in the meantime |
| Optional | Unpublished ambient births, warm streets, additional detail outside the current view | Retry locally or evict unpinned data under pressure |

The camera still has mandatory **presentation** requirements. The renderer
must produce the requested High image at the right level of detail. Give
the upcoming camera a deadline and use a compatible current page until
its replacement is complete. If an exact picture is impossible, retain
the last complete image and report lost visible progress. A frozen display
fails the acceptance test even if physics keeps advancing. Keep the first
picture and deliberate scene transitions gated until complete.

### 2. Make a tick finish once it starts

1. **Collect.** At the boundary, accept finished work with matching map,
   epoch, revision and ticket. Keep any older version still in use.
   Sample the next input once. Build a read-only list of required support
   from the actual bodies, swept motion, active actions and queued effects.
2. **Admit.** Resolve one union of CPU data, collision shapes and previously
   reserved capacity. Include moving and sleeping bodies that can be woken,
   riders, prop chains, exits, all relevant levels, and the maximum contact
   and damage queries the solve can generate. Expand to a safe bound before
   admitting. A point or distance test alone is insufficient. Every real
   wait names its owner, source generation and the work that can release it.
3. **Advance once.** Apply inputs, solve once, process contacts in the
   existing deterministic order and commit gameplay, timers, random draws,
   mission changes and audio events exactly once. Publish the completed
   step and its immutable presentation data together. The world counter
   advances here. Saves observe this boundary.
4. **Schedule future work.** Resolve births, choices of route or departure,
   population refill and visual upgrades for later boundaries. A pending
   action holds a stable identity, its one choice and its deadline.
   Validate location, occupancy, ownership and current revision again at
   publication. Cancel stale work and release its reservation once. Never
   repeat a side effect while retrying.

The hard part is what can only be discovered **after** the solve. For
example, ejecting a rider may require a landing point. Bound and reserve
the required query area and actor slots before solving. If a placement can
legitimately take time, preserve the actor and action locally until the
placement is valid. Keep the existing ordered contact continuation for any
case whose safe bound or local behavior has yet to be demonstrated. A
failed invariant must stop with a diagnostic. Replaying a solved step,
losing a passenger or ignoring an impact are all unacceptable.

One clock owns fixed time. Pauses, scene swaps and lost devices rebase it
explicitly. A live data wait retains the unconsumed input and fractional
remainder once. Retry at the first ready opportunity, without an extra
blank resume frame. Bound catch-up, account for dropped time and never
turn a wait into a large `dt` or burst of movement. Interpolate only
between consecutive complete states. Keep accelerated transit as a
sequence of ordinary fixed steps with its existing fare and time rules.

### 3. Use one budget policy and charge ownership once

Keep the hardware and user ceilings, CPU and GPU ledgers, graph limits,
collision capacities and actual GPU completion fences. A process working
set, city ledger and GPU allocation measure different things. Do not
substitute one for another or use spare RAM to pay for scarce GPU space.

- A request describes its peak temporary bytes, retained result and any
  overlap with the version already being used. The scheduler makes **one**
  admission decision for each affected pool. Use the existing leases.
  Count memory already reserved by that job once. A reservation changes
  owner or shrinks at publication. It never silently disappears.
- Reserve a bounded amount for the next mandatory job and its publication
  once per pool. Only optional work must leave that space free. Account
  for an already charged share when a required job uses it. Keep separate
  slot and byte limits. Establish the bound from measured worst cases.
- Use the soft target to stop speculative work and trim unpinned resident
  data in one ordered pass. A temporary peak stays charged under the hard
  ceiling. It does not by itself imply an excess of retained data. Avoid
  evicting support just to recreate it on the next tick.
- Charge fixed-capacity arrays, handles and request records in their owner
  at construction. Keep separate reservations for large variable payloads
  and escaping allocations. Transfer or release credit after the last CPU
  reference, job completion and GPU fence as appropriate. Bound the
  retirement queue and apply backpressure to its producers.
- On a shrinking limit stop new optional work, drain and reclaim. Keep
  previous commitments visible until they fit. If one mandatory item can
  never fit, expose an explicit unsupported budget or loading error.
  Retrying forever, overcommitting and taking away a live collider are
  all failures.

## What goes away

Names below refer to the live Windows worktree. These are removal targets.
Keep the checks that protect a real state change until the replacement
has passed its tests. Avoid running two complete schedulers in parallel.

| Replace or delete | Single responsibility to retain | Evidence required before deletion |
| --- | --- | --- |
| The view and actor image clauses in `Streaming::tick_wait`, repeated renderer checks in `tick_tram_frame`, service prechecks and `prepare_r2_candidate` | Check model data used by physics on the CPU. Admit the renderer once on startup or device changes. Check page and asset readiness at presentation | Delay *only* uploads. The player and city keep advancing. Check actual delivered frames, no holes, visible pop-in, stale actors or lost lights |
| Calls to `step_ready_with_options` at transit, world and R2 boundaries for the same unchanged input | One verified footprint and input per step. Invalidate the proof on a real position, ownership or revision change | Boundary, bridge, reversing, mount, takeover and platform regressions. Retain the final authoritative check through migration |
| Service-specific page ownership for fire, medicine and refuse, dispatch-only `service_scope` image requests, and separate retry rules | One CPU ground and landmark query, one route query and an explicit placement query. Reuse `ServicePages::ground_scope` and existing coverage checks | Remote treatment, fire dispatch on hills, live crew movement, road clearance and contacts still succeed |
| `prepare_refuse_birth_source`, the unpublished truck's `WaitingScene` / `WaitingGround` global retry and the extra demand from `main.rs` | A pending spawn choice, with full checks at commit. Use the existing two-second attempt schedule, validate the traffic slot, route, ground, clearance, crew and identity. Reissue time-sensitive placement checks on the current step | Force a late page and a newly occupied space. No duplicate crew, loss of scheduled service, invalid first physical step or RNG replay |
| The 12-way global `CityContinuation` dispatch, per-service retained world prefixes and string allowlist in `finish_source_tail_wait` | One step boundary and local pending actions. Keep the ordered receipt for an already solved step until the last unsafe split is removed | Exactly one solver step, physical acknowledgement, world commit and effect per accepted tick. Cancel, save, restore and replace the scene mid-request |
| `Governor::checking_cpu`, `transient_load`, `covered_worker_limit`, `return_paid_hit`, duplicated companion / parking credit calculations and the separate lookahead retention budget | One scheduler decides whether work fits. Keep the useful difference between a hard ceiling and a soft working target. The cache owns the bytes and job slots | A paid hit survives temporary work. Simulate a rejected job, cap reduction and concurrent GPU retirement. No ownership gaps, double charge or starvation |
| Separate startup, returned-donor and ordinary warm lists, plus feature-specific eviction exceptions | One bounded evictable list of verified immutable results. Use the same removal path and bounded background retirement. Never reuse changed occupancy or damage | Cold start, return after edits, moved cars, knocked posts, queue completion and pressure tests. Audit experimental flags before deleting their code |
| Rebuilding an entire street or matching a new render ticket purely to get collision inputs | Keep the reusable CPU source or derive the shape once per **physical** revision. Reuse current replacement and fence machinery for real topology changes | Replace only the image, then change real geometry under load. Preserve the active physical version until contact-safe publication |
| Per-subsystem ownership of wall-time discard and many independent strings for one wait | One clock, one structured cause at admission and separate presentation and lifecycle reasons. Keep metrics derived from the decision | A one-frame artificial delay must not manufacture multiple empty frames on resume |

### Complexity is a release criterion

The baseline has **57** `hold!` call sites in `prepare_r2_candidate`,
**19** literal `return Ok(false)` exits in `tick_tram_frame` and **22** in
`tick_world_step`. Ten of the 57 forward another subsystem's answer. These
are source counts, neither a sum of independent blockers nor observed events.
The existing world tail has **12** distinct resumable phases. The five
files for the worker pool, governor, recipes, startup and returned donors
contain **124 function declarations** and **1,796 nonblank, non-comment
lines** before their test sections on R129. Formatting can change either count.

Judge each replacement by what a future developer must understand or edit.

- **One** live admission decision, **zero** renderer predicates in that
  decision and **zero** post-solve waits for drawing or optional births.
  A new service declares inputs and publishes its own results. It must not
  add a global phase, clock rule or budget exception.
- **One** allocation policy per resource pool and **one** eviction order.
  Keep separate capabilities and limits for CPU, GPU and bounded solver
  storage. No independent refund arithmetic in feature modules.
- Count production branches, state types, flags, callbacks and source size
  before and after **including replacement files**. Report actual removals
  and remaining exceptions. Aim for at least a third less policy code in
  the five-file area. A rename, hiding branches in macros, deleting tests
  or moving code to a new directory earns no credit.
- Record an owner, deadline and diagnostic for every remaining stall.
  A wait with no producer, a circular wait or an impossible capacity is a
  correctness defect even if a normal drive never triggers it.

### Why this should be easier to maintain

A service currently needs to know when to request a tile, what counts as
playable, which memory rule applies, which partial step to resume and
when the clock is cleared. Under this design a service answers two
questions. What data must be valid for its **live actors** this tick?
What pending action should it attempt when data arrives? The cache deals
with resource lifetime. The simulation owns time and side effects. Each
decision can be tested with a small set of deliberately delayed inputs.

Avoid a second simulation thread, a custom allocator and a new offline
city format in the first migration. None removes a dependency by itself.
Consider offline collision preparation separately if building genuinely
new geometry still dominates after duplicate work disappears.

## Migration and comparison

1. Reproduce the two baselines with common metrics. Trace one admission
   decision without changing behavior and compare required sets. Include
   waits where the current code produces no label. Check current feature
   flags and the exact binary for each run.
2. First demonstrate the boundary on one end-to-end case, the unpublished
   refuse truck. Move its wait off the global clock and **delete** its old
   resume path together. Verify the number of active and completed rounds,
   crew and bins. Successful driving with no trucks is a failed result.
3. Pull render-only predicates out of live readiness, keeping camera quality
   and CPU physics assets explicit. Separate active service support from
   future dispatch. Migrate one continuation at a time, retaining physical
   and gameplay proofs. Collapse duplicated clock and step checks.
4. Consolidate ownership and budget policy. Remove redundant startup and
   warm caches after testing cold, constrained and repeated travel. Compare
   production complexity at each boundary, accounting for code at all layers.
5. Compare R121, R127 and the candidate on the same machine and assets.
   Run at least three rotations per scenario with each build first once.
   Keep the same seed, input policy, weather, camera, audio, graphics, focus
   and trace mode. Report each attempt including failures and actual paths,
   then medians and ranges. Track CPU contention. Separate vsync from
   uncapped tests and full profiling from ordinary gameplay.

| Scenario | Recorded reference | Required comparison |
| --- | --- | --- |
| Wilsonova drive, ~960 m, Immediate | R121 `liveB42` 188.5 FPS, p95/p99 8.57/11.43 ms, no world gap ≥50 ms | Full graphics and traffic, plus 3 GiB city limit (`liveLow42` 8.42/10.31 ms, no long world gap) |
| Longer drive, 1,324 m, Immediate | R121 `eastB121` 177.2 FPS, p95/p99 9.27/11.32 ms, three world gaps ≥50 ms, max 67.83 ms | Same route, compare actual advancement through newly encountered streets |
| Dense dusk walk, Immediate | R121 `fixed121` 1,200 people, 119.1 FPS, p95/p99 13.08/14.03 ms | Match residents, motion, lights and visible detail |
| Old Town ↔ Mostecká, FIFO | R127 `bridgeB51` 59.94 FPS, p95/p99 17.36/17.70 ms, 22 world gaps ≥50 ms | Identical constant-speed route both ways. Report movement, world timing, camera and worst intervals separately |
| Longer journey, normal and constrained | No matched result yet | 15–30 minutes driving through new districts, then revisit the same streets. Repeat the walk for six legs. Sample memory with and without recording |
| Behavior under delay and recovery | `dualB46` missed response, `dualB51` arrested, `dualB51b` passed a different dispatch | Replay original slow starts and incidents. Force late publication, stale completions, fast travel, device loss, pause, active interactions, saving and reloading |

The reference rows are separate observations on different routes. **No
post-redesign benchmark exists.** The [handover](../.codex-attachments/r2-check/HANDOVER-WINDOWS-ARCHITECTURE.md)
explains how to fill the missing cells, including the older recorder's
limitations. A fair comparison uses the intersection of available metrics.

Keep [046's goals](046-windows-native.md#how-to-judge-the-result). Aim for
zero unintentional ≥50 ms gaps in physics, completed world **and visible
movement**. For uncapped runs require p95 below 16.67 ms and aim for p99
below 20 ms. Judge FIFO against actual refresh intervals. Inspect repeated
and double strides, input response and worst frames. Compare process
working set, private bytes, charged city data, GPU residency, live job
count and retirement backlog on comparable visits. Require bounded growth
after warm-up and a draining backlog. Reject missing collision, altered
service outcomes, reduced population, shortened view, visible regressions,
dropped contacts or lost save state regardless of FPS.
