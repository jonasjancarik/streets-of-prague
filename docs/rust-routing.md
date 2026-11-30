# Source route cursors and directions

This Stage 6 preparation slice ports source `network.ts` Route, `satnav.ts`
findWay/turnAt and `walkingDirections.ts` walkingSearch/follow. It uses the owned
[street graphs](rust-network-queries.md). It creates no traffic, pedestrians,
responders, actor identifiers, steering, route-following movement or new handling
mode. Native route UI and host scheduling remain integration gates.

## Inputs and ownership

`routing::Route::new(graph, edge, station, choice, options, limits)` constructs the
source four-edge lookahead. `RouteChoice` borrows an explicit `[0,1)` RNG callback
and optional source pick callback; the latter receives non-twin outgoing choices
in graph order and may return None to fall back to randomness. Main/lean options
are the source road-selection policies, not alternate driving physics. No hidden
RNG seed or actor policy exists. Callbacks are supplied again when extending,
advancing or changing the plan.

Route exposes sealed legs, station/dead/ended/head/plan, `follow`, `advance`, `to`,
`lookahead` and `ahead`. Plans own Arc edge handles; random construction occurs
before a later explicit follow, as in source. An empty plan stops extension
without marking dead. Following does not reset source ended. Following while on
a junction retains that curve and the next lane. Negative finite advancement
keeps the source behavior: station can fall behind the current leg, but removed
legs are not restored. `to` returns Infinity for absent edges; its .5 m behind
tolerance is unchanged. `ahead` writes only its returned piece count × 5 prefix
into the caller's reusable buffer and preserves any stale tail. Caller buffers
and callback-owned copies are outside the graph allocation meter.

`find_way(graph, near, Driver{x,y,h}, goal, limits)` returns
`Result<Option<DriveWay>, NetworkError>`. Its near callback supplies owned edge
handles for the source 30 m start and 200 m destination queries, in source host
order. Returned ways expose owned source edges, line, levels, turns and reached.
There is deliberately no invented driving level filter: actual source startOn
uses position and heading only. The host must supply the correct tile receipts
and candidate order, rather than scan the entire graph every frame.

`WalkingSearch::new(from, goal, limits)` accepts `WalkSpot{x,y,level:Option<i32>}`.
`resume(graph, near, access, clock_ms)` returns Yield or Complete(optional owned
WalkingWay). Near receives source 30 m start / 20 m destination queries; access is
`(from:Point,to:Point,level:i32)->bool`; clock returns actual finite milliseconds.
The host provides its real walkAccess query and monotonic clock. Source first
yields if start lookup exceeded 1.5 ms, then checks the same threshold before
pop indices 31,63,..., resetting began only after each yield. A search can span
frames, be cancelled by Drop, or finish once; resuming a finished/error search is
rejected. The same graph owner must be passed after a yield, although its current
streamed membership may change.

## Preserved source choices

Driving A* is keyed by node, with source QUICK=17, CRUISE=4.5, 30 s twin/U-turn and
3 s ordinary turn penalties. It keeps the source 40,000-pop cap and chain guard
(`out.length > 5000`). Goal projections admit the nearest distance + 12 m only
when the nearest is under 200 m. Cost-only Heap comparisons and array swaps keep
source equal-cost order; there is no FIFO, lexical tie-break or generic substitute
heuristic. Lane trims, junction curves, turn suppression/merging, named streets,
point deduplication and levelOnLane fallback to zero match source.

Walking retains the source 7,000-pop cap. The first partial edge is unweighted;
later roadside edges cost length × 1.08, while mapped pavements cost length.
Destination nearest deliberately omits access testing. Nearest uses level spans,
but the final pin-access check uses raw explicit level or bridge/tunnel sign,
matching the source asymmetry. Final links over .25 m use access; blocked pins
produce nearest_path, including the source duplicate point when already standing
at the nearest path. Partial paths must improve distance by more than 2 m.
Stairs, left/right/back thresholds, zero-length leg suppression and street counts
remain source values.

These consumers need only twin identity, not twin geometry. Retained edges keep
their own immutable path, and retired twin serials never alias a reloaded raw id.
A search paused after start lookup can resume against a new incarnation of the
same destination id; source then treats them as different edges and may backtrack
via the old endpoint. Fixtures preserve that behavior. Dereferencing a forgotten
twin's path for future actor code remains an explicit unqualified contract.

## Bounded preparation and lifetime

SearchLimits default to 65,536 nodes, 131,072 simultaneous heap entries, 32 MiB
scratch accounting, 65,536 output points, 7,003 plan/chain handles and 4,096 route
transitions per advance. The plan cap admits walking's source 7,000-pop path;
driving retains its smaller source chain guard. Queries validate finite inputs,
same-owner handles and the graph's candidate cap. These resource/format failures
return errors; they never manufacture a partial result or silently choose a
different path. Source partial results from unloaded/unreachable targets remain
ordinary successful output.

The shared GraphBudget conservatively reserves scratch plus simultaneously
prepared output and source slicePath temporary before invoking callbacks:
`2*bytes + 96*line_points + 256*(route_plan+2) + 64*edge_points + 4096` bytes and
`line_points` points. Node/string, candidate and heap high-water counters are
checked before their processing allocations. Returned candidates themselves
come from the host callback; its producer must enforce its own preparation cap.
The reservation shrinks to retained output geometry, turns/text and edge handles
on completion; yielded searches retain the whole reservation. Completed drive
ways and routes also retain graph geometry through Arc handles. Releasing a tile
receipt does not release that geometry's budget until the last consumer drops it.
Walking outputs contain only owned line/turn data, so no edge retention is needed.
Cancellation/error returns reservations. This is a conservative logical charge,
not an allocator/RSS measurement.

Route curves reserve 36 points/8 KiB, plans their owned handle capacity and pick
callbacks a temporary bounded option vector. Plan-admission failures preserve the
existing route. An advance error may leave a partially advanced cursor: callers
must stop/cancel it. The transition cap handles zero-length cycles where actual
source advance would loop forever; no replacement lane is synthesized.

## Evidence and remaining integration

`node scripts/rust-reference-routing.mjs` executes actual TypeScript helpers,
retains source/map hashes and exports 15 driving ways, 26 walking searches and
8 route traces. It extracts actual TileWorld.around through the TypeScript AST
for candidate order on shipped centrum tiles 8_4/8_5/8_6. Synthetic callbacks are
explicit fixture inputs, not claims about an implemented world-access producer.
Tests compare all line stations/headings, levels, selected edges, turns, cursor
legs, RNG/pick calls, ahead buffers, near/access calls and clock/yield sequences.
They cover one-way direction, same-edge forward/backward walks, level spans,
stairs, equal-cost branches, roadside weighting, unreachable/partial goals,
blocked pins, planned/random routes, follow in a junction, end/restart and
unload/re-add while a cursor/search retains older edges. A 7,105-edge chain tests
source yield checkpoints and the 7,000-pop boundary. Numerical tolerance is
1e-8; discrete choices and callback counts remain exact. Separate tests cover
heap ties, shared budgets, retained output, cancellation, foreign graphs, invalid
clocks, overflow/resource failures and zero-length cycle termination.

Remaining gates are host streamed graph lifetime/candidate callbacks and access
queries, source Satnav HUD/replanning host behavior, actor movement and population
contracts, spatial indexes/names and native scenario/performance qualification.
The synchronous driving search retains source behavior; its native cost must be
measured before deciding whether a separate scheduling change is justified.
CPU fixtures do not complete Stage 6. Device measurements remain serialized by
the integration owner.
