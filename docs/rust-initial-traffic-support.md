# Initial Traffic support lifetime

The saved-Foot retry `1796439530748-21612` failed with `resume publication: Invalid("unready traffic support")`. The last captured status predates the candidate, so it does not identify a missing point. Source inspection identifies a missing owner transition: initial Traffic retains admitted cars across later spawn-cursor holds, but only Crowd scatter previously captured accepted regions in the bootstrap `SupportPins`. The live Streaming interest list covers published actors; those candidate cars are still unpublished. Core correctly refuses to replace their support from a missing World.

`InitialReadiness` now lends the existing bootstrap support callback to initial Traffic. Once the same chosen candidate passes actual Ground/base/8 m footprint checks, that callback captures its full accepted tickets **before** `admit_vehicle` consumes constructor RNG or allocates its lease. It uses the same prepaid 49-ticket/map/epoch/cache owner, checked replacements and existing publication/handoff lifetime as Crowd scatter. It does not preload alternatives or weaken Ground. A refusal retains the original candidate; repeated refusals do not draw, spawn or retire anything. Source/live population APIs retain their existing resource owners and use no initial-support callback.

No retained NativeTraffic, actor, Scene, namespace or cache layout grows. The extra callback is a temporary borrow on the already bounded synchronous call stack. The candidate's support owner must stay alive through publication until the existing live actor-support interests take over. Reset/cancellation drops the unpublished owner normally; GPU-only recovery preserves it.

Focused checks:

- `native_traffic::initial_support_credit_precedes_constructor_and_keeps_the_same_candidate`: support precedes a vehicle lease; three refusals retain the same point and draw count; admission then matches the original Source constructor's exact rows/RNG and happens once.
- Existing `native_crowd_support::accepted_constructor_support_survives_candidate_until_fixed_handoff`: same cache tickets, replacement, cancellation and publication handoff ownership.
- Existing missing → known-solid → clear cursor regression remains unchanged.

Both affected external declarations passed strict metadata against the unchanged coherent e4/Source libraries. Runtime/device execution belongs to the integration owner; this lane did not link or launch a game.
