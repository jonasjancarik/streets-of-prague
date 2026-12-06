# Native Tram shift

This adds the missing ninth `src/jobs.ts` family to the existing shared mission
scheduler. In an ordinary manually taken tram, J asks for/accepts the shift;
the conductor briefing, J/K job controls, existing HUD and automatic repeat
follow the same job engine as Taxi/Patient/Fire. No tram or passenger mover is
added. Native F takeover, W/S driving and X doors remain their existing owners.

`missions.ts::serve` rules remain: five differently named stop closures,
60 Kč per stop plus 6 Kč for each actual boarding/alighting passenger, 240 seconds
for each distinct stop, deadline reset after that closure, and the normal
20-second outside-vehicle grace. Reopening the same stop pays nothing and does
not reset its timer. The wallet receives the accumulated award only on completion;
failure/cancellation does not pay partial work. Repeating work is offered after
the existing four-second delay. No faction reputation changes.

The host borrows the current manual TramId, epoch, service scope, actual Ride
seat and passenger door/at/next/on/off values. Same-name stops share a key prepared
in the existing paid Stop records; original stop insertion and RNG order remain.
The existing constructor quote uses the actual enlarged record size before
allocation. Core keeps one prepaid 4096-byte next-label capacity (the existing
tram text bound) in the plan's retained-byte invoice; it allocates no per-tick
vectors. The old Plan from/to accessors retain the real initial player point as
an internal anchor only. It never becomes a fabricated pickup or map target;
the actual next stop supplies the goal/marker/demand. Scope mismatch refuses.

Only the owned `jobs.done.tram` and existing earnings fields are patched into
Source saves after a genuine award. Opaque sibling fields survive; malformed
Tram counters disable that job without rewriting the imported save. No active
job, service association, TramId or transient scope is persisted.

The existing ordinary runner accepts `--shift --rapier-r2` (which includes its
manual T15 driver route). It uses the real J briefing and actual X waves, follows
the current track with W/S, checks five awards against observed passenger counts,
then keeps its existing save/menu/fresh/rolling-E lifecycle. Captures include the
ordinary cab-eye and overhead HUD. It cannot reuse an old no-job receipt as a
completed shift. Device execution is pending Root's serialized candidate.

Focused checks declared in this slice cover door edges/repeated names/foreign
scope, the complete scheduler award and deadlines/away/repeat rules, exactly-once
progress projection, and Source opaque-save preservation. Coherent strict
production and Core/Native test declarations pass; no Cargo, link, Native/GPU
execution or performance claim is made by this lane. Browser Source already has
this job; shared family matches are exhaustive, without a second browser job.

Related shared-HUD repair: its single-step and marked-target guards now recognize
the already connected Fire family alongside Wreck and this new Tram step.
