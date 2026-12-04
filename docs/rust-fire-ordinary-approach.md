# Fire setup: ordinary car-pair obstruction

R36 Fire receipt `rust-rapier-r2-smoke/1796349445244-15800` fails during the
ordinary patrol approach. Physics is ready, with no IO/tree/consumer fault.
The Original stops at `[-4202.774,2404.195]`, heading `-2.550`, against genuine
Hatch1:6 and Hatch1:20; the actual patrol is18.6m away. The final pair contacts
close at0.128/0.145m/s. Repeated throttle produces7510 contacts but only12.83
damage, so this is not a successful fire setup.

The existing Fire-only observer can now prove a bounded reverse sweep through
read-only Source surface queries, retain original identity/clock/Scene tickets,
back up with ordinary throttle/brake by at most5m, then request the actual route
again. It permits two attempts. Other police scenarios keep their current
control policy. Praha's existing summary now preserves the approach/PIT rows;
the failed R36 trace did not contain them and is not backfilled.

Captured-state preflight derives132 Source world-sample queries, wholly inside
the already-required52_61 tile. Syntax and refusal/no-mutation checks pass.
Live surface validation and driving remain qualification work for the shared
candidate. Those NPC Hatches are still proxy-only; this observer correction
does not complete their required finite authority or global density scope.
