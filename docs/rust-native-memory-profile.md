# Native full-content streaming profile

Native Source streaming now uses a1GiB GPU envelope before the existing fixed
pool deductions. Browser memory, CPU, actor, triangle, worker and job limits are
unchanged. This remains a hard accounting guard for current, candidate and
unacknowledged Queue allocations; it is not a claim about total driver memory.
Native profiles may use their own bounded residency budget, as described in the
[architecture](rust-engine-architecture.md#native-profiles-and-secondary-browser-capabilities).

The512MiB MVP envelope cannot admit the measured full-content startup in
`docs/evidence/rust-rapier-r2-smoke/1796583383637-26268`. The source e82b24c2
advances the first1/60s and has all required ground and six physics tiles ready.
The next mandatory selected-sign art allocation needs68,506,864B including its
upload overlap. Its protected render union is109,232,612B and current external
Cache owners275,525,536B: the453,265,012B lower bound exceeds the412,531,132B
remaining Cache envelope by40,733,880B, even after optional page retirement.
The unused byte allowance is not a content or performance measurement.

The larger native profile permits this workload without reducing visible
geometry, signs, Source images or gameplay. Actual device allocation and the
same permit/rollback rules still govern admission. Existing explicit low-budget
unit cases retain their exact refusal/refund checks. Mandatory actor and sign
requests also share the existing R1 priority gate: a private completed optional
replacement can yield its loan; another visual replacement cannot reacquire it
before the mandatory request is serviced. Accepted Worlds, bodies and tickets
stay owned through their existing retirement/Queue protocol.

The original512MiB failed receipt remains failed. Earlier Stage1–3 evidence is
historical, not relabeled under the new profile. Moving-route, recovery, actual
memory and clean performance qualification must use the new source/binary and
record this profile; no frame-rate gain or full-target release is inferred.
