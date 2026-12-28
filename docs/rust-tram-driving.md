# Native manual tram driving

## Line 9 · Škoda 15T duty

Board a **stopped 15T on line 9** with **E** and press **J** before departure.
This puts you on the existing scheduled run. The same vehicle keeps its line,
direction and place in traffic. The driver change is free and legal. Switches
follow the scheduled route. **F** still starts the separate free-drive mode.

* Use **X** at a platform to serve passengers. Press **X** again for the
  three-second departure warning. The warning repeats if boarding is still
  in progress. During closure each portal checks for people independently.
  An obstruction reverses the affected door. Its indicator turns red and the
  card gives the door number, counting from the front. Traction stays locked
  until all six doors are closed.
* Hold **W** for power, release to coast and hold **S** to brake. **Space**
  applies emergency braking and **Q** rings the bell.
* Stop with the front within nine metres of the target. The card shows
  signed distance, track speed and served or skipped stops. Pass the marker
  by more than nine metres without serving it and the stop counts as missed.
* To hand back the run, press **E** at a stop with the doors fully closed.

The [controller](../rust/crates/sop-core/src/trams/t15.rs) uses estimated
forces and a fixed loaded mass. It blends electric and mechanical braking,
limits wheel force with weather wetness and adds a separate rail brake
under emergency demand. The native physics snapshots provide the rise
between the rear and front sections. Without both heights the track is
assumed level. The existing speed ceiling and gap protection still apply.
Inspect `trams.runtime.manual.t15` in diagnostics for the handle, force
components in newtons, grade as a ratio and adhesion limit flag.
Acceleration there is the drive model output before obstacle correction.

The [desk](../rust/crates/sop-render/src/tram_service/cab.rs) follows the
early Prague 15T [driver handbook, pp. 9–10](https://www.prazsketramvaje.cz/obrazky/stahuj/testy/ucebnice_15t.pdf#page=9).
The screen shows speed, controller demand, brake and door indicators.
The smaller terminal shows game time and line number. The two rear views
use live side cameras with reduced scenery detail. The layout and proportions
are approximations. In first person, click the raised row below the speedometer.
Press and release on the same key. From left to right the buttons dim and
brighten both screens, ring the bell, reset the emergency stop, open the
doors, cancel a pending warning and start the warning to close the doors.
The two brightness keys provide seven levels. The green key can also
cancel a departure warning before the leaves begin to close.

The large red mushroom on the right latches emergency braking. Release
it with the fourth key **after stopping**. The momentary Space shortcut
remains independent. The membrane keys around the displays, radio keypad
and secondary switch bank are visual details. These assignments are
game controls and the simulation is not a training aid.

Test with `node scripts/rust-worktree.mjs cargo test --release --locked -p sop-core --lib trams::t15`.

### Reproducing the pilot

Run `node scripts/tram-line9-pilot.mjs BANK/praha_now/lines.json` to print
the six outbound stops from Anděl to Národní třída, right-side portal
positions in local metres, speed profile and branches in the shared graph.
Nodes with multiple outgoing edges are route choices in this data set.
They have not been surveyed as individual physical switches.

For the native test, use `node scripts/rust-tram-duty.mjs BANK FOOT_SAVE [EXE]`.
BANK contains praha_now and both native caches. FOOT_SAVE is a hand save or autosave on foot
near the Újezd platform. The tested starting point is the autosave under
`docs/evidence/rust-tram-passenger-smoke/1796221694176-19416/profile/`.
Append `--next-stop` to drive on to Národní divadlo and hand the train back.
The runner
copies it to a new profile, takes the benchmark lease via game-lock.mjs,
walks to the platform and waits for a scheduled 15T. Screenshots, logs
and the isolated save go to docs/evidence/tram-duty.

For the whole route, append `--pilot` instead. The runner sets the starting
coordinates of the isolated foot save to Anděl A, preserving clock and traffic
settings. It waits for the scheduled 15T, exercises all eight controls using
pointer events, drives with throttle and brake inputs and serves each of
the six stops before handing the vehicle back. The trace in `pilot.jsonl`
includes door operations, station errors and time spent over the speed limit.
This is a scripted, muted correctness run with live traffic.

## Free driving

Ordinary **E** boards the genuine scheduled tram. **F** takes that same Source
`TramId` off its timetable, releases its actual driver through the shared Crowd,
leaves PID and reports the Source theft crime. **W/S/Space** accelerate, brake
and brake hard; **A/D** select the next real switch, **X** operates doors at an
actual stop, **Q** rings the bell and **E** leaves, including a rolling exit.
Physical remains the sole handling mode.

The open track uses all 37 actual routes: 11,163 distinct nodes and 12,181
directed edges. Scheduled replacement and detached logical actors remain
Graph-backed; 442 is the prepared scheduled maximum, not a detached-ID cap.
Source control runs once before the existing `Service.update` placement phase.
Rapier retains the same three collision parts and sole Source motion authority.
The original front street section supplies driver Eye; no invented cab offset
is accepted. Taking over suppresses its seated donor while the player drives.

Passengers use the same people, full IDs, navigation, FigureKit and retirement
witnesses. The local profile retains eight ordinary/mission/ejection places
and adds eight lifetime-tagged tram places for the driver and up to seven
Source alighters. Mounted admission remains seven. This is not global city
population or circulation completion. Later waves may wait as unconsumed
commands; stale targets are cancelled, existing people keep updating, and
no actor is evicted or rerolled. Once an actual birth has chosen missing
support, `TramDoors` retains the consumed Source prefix, linear Population and
navigation hold. Resume skips Traffic, earlier actors and clocks, then runs
the remaining tram/Crowd/contact/tail phases once. Pause/GPU recovery preserves
these CPU owners; semantic reset cancels them.

Source saves retain the existing Foot geography/heat/ticket format, including
while driving a tram. They do not persist a tram association or introduce a
fake road vehicle. The normal scene restore recreates service and foot state.

Focused CPU evidence exercises the actual line 9/T15, all five authored driver
anchors, 900 throttle ticks, a selected complete three-part Rapier step and
rolling exit on a 1 MiB stack. A separate shared-Crowd check retains eight
ordinary people plus the driver/seven alighters and verifies held choices,
model readiness, credits and retirement. Actual Praha Home configuration is
checked in both physics modes. Device appearance, live switches, fare/crime
interaction, Source saves and broad memory/performance remain acceptance gates;
the existing failed receipts are unchanged.

Root owns the ordinary device observer:

```powershell
node scripts/rust-tram-passenger-smoke.mjs --drive --rapier-r2 --all-services `
  --binary=<combined-frozen-executable> --near-traffic-cache=<actual-bank> `
  --tram-model-cache=<actual-tram-services-v2.bin>
```

It reuses the real Újezd walk/line 9 T15 boarding/ticket/pause flow, then observes
F, the shared driver and X wave, cab Eye/top, bell and 20 m of manual drive,
Source save, rolling E, menu reload and a fresh process. R2's complete required
terrain/static union must be ready; the observer does not waive support or
collision limits. Native haptic output and global circulation/density remain
separate required work.

Late Source car/tram contacts retain their existing Contacts cursor when the
actual car footprint is temporarily absent. The witness stores at most two full
body keys, canonical poses/dimensions and the sealed owner/sequence; it pins no
World or GPU resource. Only the exact current readiness region becomes mandatory
residency. It does not reserve a Source cook worker or advance a movement clock.

This also works for a zero-rider batch: loading support is not an ejection and
requires no invented rider token. Resume revalidates the same body, clears only
its support hold, then delivers the original contact once. Rider-choice support
can coexist with this body support under the same prefix; cancellation clears
both. GPU recreation preserves CPU state, while a semantic reset discards it.

The focused CPU replay uses the R31 SUV83:g2/tram401 pose and canonical SUV
geometry on analytic NativeKnown support. It checks the missing tile 51_62 footprint,
three unchanged retries, no RNG/birth/lease/clock replay, one contact and duplicate
rejection. Real terrain and ordinary-control acceptance remain with the existing
line 9 observer. The failed R31 receipt 1796328263417-21808 remains failed.

R32 finite-contact admission also follows retained finite bodies. The captured
Sedan 39:g1 remained finite outside the player's primary square, while its real
Moto 7:g2 collision peer was still a kinematic proxy. The resulting legacy relay
launched the Moto to 106.25 m/s. The roster now closes over contact-reachable
canonical leases in the same Traffic/Motion/Police/Medical order before solving.
It retains the existing road/responder caps and refuses an oversized local union;
this is not a global density qualification or a wider standing-sweep allowance.

A Motion-owned bare/ejected cycle can enter through a narrow SourceLoose import.
Its actual matrix, velocity, tip/fall and lease survive the transfer into the
existing finite controller; ordinary player/mounted admission stays unchanged.
An admitted rider's later ejection keeps that same body. One full-ID canonical
support witness lives in the existing pre-solve R2 prefix, revalidates the body on
retry and requests its exact readiness footprint. It holds no World/GPU owner and
reset uses the existing prefix cancellation. The retained 184 B witness and 184 B
transactional slot are explicitly included in the R2 record invoice.

The focused CPU check uses the captured pair/velocities with real profile/lease
factories and analytic ground. Contact closure admits 7:g2 beside retained 39:g1;
the finite pair reaches 21.63 m/s rather than the old 106.25 m/s proxy relay, preserves
both masses and the same body through Source rider release/tip. A separate narrow
import check rejects mounted or already externally owned cycles. Full-ID/pose
support retries and slot-reuse rejection are covered. This is a CPU authority
check; ordinary line 9/manual-F acceptance still uses the existing combined
observer. R32 failed receipts 1796332225888-25716 and 1796332274312-24536 are preserved.
The current production R2 record formula is 18,853,065 B, up 368 B from the preserved
R32 layout. Its same-map aggregate is 19,101,660 B of 19,922,944 B, leaving 821,284 B;
actor, shape and contact capacities are unchanged. This measured fit does not
qualify larger future local unions or alter the standing sweep guard.
