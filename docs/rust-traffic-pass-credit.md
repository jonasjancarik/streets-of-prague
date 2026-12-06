# Source Traffic passing-map credit

R151 actual Ujezd reached its sole Scene step1 but failed before the first
accepted Source Traffic tail. All33 initial agents and25 streets were ready;
Graph used33,543,933/33,554,432B, leaving10,499B. NativeTraffic latched the
Core controller's retained-graph refusal (steps0). The failed receipt remains
1796577418124-14364 in the qualification worktree.

The controller previously reserved256*96+256 =24,832B for every agent's first
update, even for an empty passing-side HashMap. All33 implied819,456B before
a real passing key was remembered. The queued Praha Local change cannot
resolve this: Ujezd has no Local metadata owner.

An empty map now needs no dynamic credit. Before an actual new pass key
requires backing growth, the existing non-Clone allocation prepays old+new
HashMap tables through Lease.ensure_owned. Each bound uses the actual typed
(PassKey,bool) slot, control bytes and the existing256B tail/alignment
allowance. Pinned HashMap bucket growth is bounded from actual required
elements plus the previous paid backing, including tombstone rehashes. Only
after try_reserve returns and the actual capacity is checked can the old
backing overlap refund. Failed credit/allocation preserves remembered choices
and refunds its delta. No new table, state field, actor/route/clock/RNG or cap.

The256 distinct-key Source guard, passing choices and iteration/cleanup stay
unchanged. Retained capacity remains paid after removals until real map/agent
drop. The existing controller resource/failure test now covers empty, small,
refused growth, complete256, semantic overflow, rehash and final refund.
Existing Source controller traces cover all observable behavior. Parser/diff
checks only in the lane; Root owns coherent execution and actual first frame.
