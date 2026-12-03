# Two-star dispatch and PIT control

This slice extends the existing real police/crime/arrest route to Source two-star
response. Heat 4 through values below 9 requests one chaser, an 8-second dispatch
base and a 35% ram-frame chance. Genuine silver and City police bodies, with and
without the ram, already have canonical 1,500 kg RWD finite profiles and actual
prepared model pages. All four were checked against public/cars.glb: the retained
bank is 4,497,893 B, with real mounts and geometry. Live renderer readiness remains
required; this CPU preflight does not qualify a draw or gameplay route.

The Source PIT state is a control policy on each existing chase car: line up
beside the actual player's rear wheels, keep pace, steer into the rear quarter,
then brake behind it. Source speed, heading, distance, level, target-class,
one-attempt-at-a-time, cramped-side and rest rules remain. Bus/Minibus and both
two-wheel kinds remain ineligible targets. The original trick timer also runs
for nearby one-star chases, preserving its observable RNG phase. Room queries
use the actual Source base grid and existing frozen body obstacle snapshot.
Missing room data holds before changing that timer, attempt or RNG.

The policy emits ordinary aim/pedals into the existing Source chase phase and
next Controls-to-Rapier step. The current Scene remains the sole finite mover;
its real off-centre contact supplies the response. No Car.upset impulse, pose
override, actor relocation or second solver is added. Existing damage, HitCop,
Wreck, officer exit/arrest, confiscation and once-only event consumers remain.
Individual real police wheels and registration use the already integrated
presentation adapter. Existing HUD star rows require no new UI controls.

PitPolicy is 80 B per chase, at most 1,280 B for the existing 16 slots, covered
by the existing 16 MiB Graph reservation and its actual production-size check.
There are no new actors, Controller slots, shape pools, footprint records or
R2 owner records. The current local road/police/person envelope and unchanged
2/94/96/768 MiB partitions still apply; global density remains required/open.

Source-format saves now admit heat below 9 only with the real police consumer
enabled. Heat 9 and above still refuses restore, and a live transition to three
stars still reports the required unsupported consumer without clamping heat or
suppressing crimes. The status exposes current or retained cold police heat so
the observer can compare an exact reload before its first real tick. NPC PIT
timers are transient, as in Source saves. Armed police, three-plus-star response,
PIT at those tiers, multi-car cutoff, helicopters, roadblocks, car shooting and
police theft remain required/open.

The ordinary demo is the existing scripts/rust-police-smoke.mjs with
--rapier-r2 --two-stars and its existing real binary/cache/seed options. It uses
the unchanged genuine Praha foot seed, enters the actual Original, approaches
a naturally admitted patrol and requires an actual hit_cop notice and heat in
the two-star band. It drives the real Zborovska corridor, waits for natural PIT
line/hit phases and a positive already-solved contact with that actual cop,
then uses F5 and the real saved-games menu while wanted. Before any new tick it
checks the exact Source heat, Clock, Wallet and unchanged save bytes. Ordinary
entry then resumes the existing officer/arrest/cell, pause/device, save/menu and
fresh-child continuation. There are no forced heat, RNG, actor or physics edits.
The actual 52_61 corridor is edge 25674684>25674988>0, width 11.9 m and length
124.04621171303319 m, from [-4194.09,2214.57] to [-4188.36,2090.66].

Focused checks pass for real-profile PIT line/hit/off/rest, Source heavy and
two-wheel exclusions, nonfinite refusal, actual obstruction cancellation,
another car's active attempt and readiness holding before RNG/state changes.
Observer syntax and identity/finite-owner self-tests pass without a game.
Native all-target strict metadata is checked against coherent existing pinned
dependencies, without lane Cargo/GPU/release work. The affected Source save
runtime test and actual two-star draw/contact/reload route remain for Main's
shared native acceptance batch; no gameplay or device pass is claimed here.
Earlier failed one-star receipts remain failed and are not relabelled.
