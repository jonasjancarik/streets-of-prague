# Native Shift lane assistance

Hold **W + Shift** in an admitted four-wheel car to follow the current lane.
W/S still controls speed and braking; A/D chooses the next left/right turn.
Releasing A/D retains that junction choice; releasing Shift restores manual
steering. The normal driving HUD shows the actual limit and retained intent.
Both Shift keys work. Directional gamepad input is normalized before junction
intent using Source's retained almost-behind steering direction. Physical
hardware and the live scenario below remain unqualified until Root reviews them.

The pure Core helper ports `src/assist.ts:45–144` and the Physical steering
conversion in `src/physicalHandling.ts:241–252`. `src/main.ts:2548–2557` owns
the input order; `src/steerGuide.ts:25–35` owns directional normalization.
Acquisition uses the actual Source-ordered loaded lanes within 40 m, the 5 m /
0.8 rad match, retained local projection, 7 m reacquisition and original strict
tie order. The Source default `prefer = null` stays unchanged: a read-only
DriveRoute never installs a Satnav goal. Ordinary brakes/throttle are preserved;
only assisted steering and the actual road limit in m/s change.

`native_lane_assist::State::filter` runs after real support/recovery/boarding
preflight and immediately before the same `Game::tick_with_options`. It uses
the actual controlled body key, including a City-owned car. Metro/Photo holds,
Crowd/body contacts, shared-bike billing/refill and R1 phases are untouched.
The output can feed the later Rapier mover without a second contact authority.
This profile admits four-wheel assistance only; two-wheel lane guidance and a
Satnav preference consumer remain separate. Existing manual input stays usable
when lane resources are unavailable.

The adapter retains two genuine edge references under the actual DriveGraph
identity. Each reference is checked against its live graph entry before use;
retirement or a foreign graph cannot authorize stale steering. The existing
GraphBudget reserves the Core owner header plus a 4 KiB native header before
allocating its bounded 49-tile scratch. Retained steps allocate no vectors and
perform no whole-graph scan. Acquisition caps at 4,096 candidates / 100,000
point work, with at most 64 transitions. Missing receipts or refused budget
produce manual controls and a typed status hold. Release/load/reset drops the
cursor resources; GPU recovery preserves them. No RNG, wallet, clock, body,
saved field or graph population is introduced.

Diagnostics/capture expose `lane_assist` with actual body, edge/next identity,
input before/after filtering, limit/intent/target, bounded work and hold reason.
Allocations for JSON happen only on explicit status/capture.

## Ordinary practical check

```powershell
node scripts/rust-lane-assist-smoke.mjs `
  --binary=rust/target/release/sop-native.exe `
  --near-traffic-cache=.codex-attachments/cache/near-traffic-v1.bin
```

The isolated profile copies the unchanged genuine Praha foot seed
`1796120036036-47364`, hand `1796120040582`, SHA-256
`8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd`.
It walks to the actual Hatch door, uses ordinary timed E, aligns with the real
Zborovská lane, then uses W+Shift and one A input. Its Source lane comes from
actual `52_61.json`; DriveRoute remains read-only. The first acquired identity
is pinned, a real selected junction must be traversed, and Shift release must
return the exact manual steer/cap. Source support, obstruction, endpoint,
identity, wallet and ordinary stop guards remain enabled.

The runner records normal TPV/driver Eye/top frames, actual contact/damage
counts, paused GPU recovery, F5/menu/fresh foot save and two owned process
exits. It holds the shared game lock, caps logs/inputs/output, hashes immutable
source/data/binary/seed, and uses the existing fixed-step partial-readiness
protocol at exactly 1/60 s. Five-Hz muted preview is a correctness profile,
not an audio, hardware, visual or performance acceptance claim.

CPU checks cover retained intent/selection, graph-owner and retirement refusal,
resource retirement, unavailable-provider rollback, mixed keyboard/directional
input order and cached localized HUD rows. `--self-test` only checks observer
contracts and actual map input; it launches no game/device.

## Connected ordinary checkpoint, 2 December

Shared `77ac0e18` (source `256165ab`) passes
`docs/evidence/rust-lane-assist-smoke/1796169524674-15808`. The unchanged genuine
foot seed walks/boards the Hatch, aligns on Zborovská 25674673>25674684>0 and
retains the chosen left junction onto Petřínská 25674684>25674694>0 after 948
controller steps. Shift release restores exact manual steering/cap. Collisions
and damage remain zero; Wallet stays 10,000 Kč. Paused GPU recreation, ordinary
exit, foot save, menu/fresh resume and two clean process exits pass.

Five selected TPV/driver Eye/top/recovered/fresh views were reviewed. Existing
coarse-world/cockpit limits remain. Mixed directional input has focused CPU
coverage; physical hardware and every vehicle/junction are unqualified.
66.62 simulated seconds / 10.88 seconds of commands are correctness throughput,
not frame-time/audio results. Real picked Satnav preference remains separate;
diagnostic directions still install no destination.
