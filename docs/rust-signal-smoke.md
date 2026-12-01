# Native mapped signal-head observer

`scripts/rust-signal-smoke.mjs` is a focused integrated correctness observer.
It does not build the binary or qualify signal artwork by pixel identity. Root
runs the real scene under the same exclusive GameLock as other device checks:

```powershell
node scripts/rust-signal-smoke.mjs --self-test
node --check scripts/rust-signal-smoke.mjs
# After Root has frozen the intended integrated executable:
node scripts/rust-signal-smoke.mjs --binary=ABSOLUTE_EXE --facade-cache=ABSOLUTE_CACHE_DIRECTORY
```

The optional facade cache is forwarded unchanged. No new signal runtime path,
GPU mode, live actor injection, phase setting or model flag is introduced.

The actual Újezd map supplies the target car head on
`1235949541>2100509959>0` at `[-185.4,-42.2]`, and pedestrian head on
`2100509959>1235949541>0` at `[-187,-18.5]`. Both are junction0; their authored
phases differ. Source JSON/index/tile/source-code hashes are recorded.

The cold child starts with `--tile1_2 --at=-185,-45`. The native original Hatch
constructor origin must be `[-187,-40]`. CPU auditing checks the walker and
constructor footprint, actual 3.9m×1.75m Hatch corners,150 paved-route samples and ordinary TPV
retraction-ray building outlines. This is **outline evidence only**; actual
Native World readiness, finite support, solids, zero unintended collisions,
Source avatar and camera checks remain live requirements. Unknown ground is
never replaced with a constant reference floor.

After the initial native tick, the observer separately checks the **current**
`car.x/y/h`, actual body dimensions, four current corners and Source's three
collision circles (radius `W/2+.02`, original lengthwise circle rule), plus finite
native `car_support.gz`. These can differ from the cached constructor `origin`.
Source `Car` assigns x/y directly; native `Car::new` caches origin at creation;
Physical publish later derives its own origin, while plain-car presentation uses
current x/y. No fixed translation is inferred between those fields.

The child writes genuine manual `hand:1`, finishes all writes and exits. Existing
`seedNoonSave` patches **only clock43200** in this newly owned evidence profile,
then the actual `src/save.ts` reader validates the result. A new owned child
resumes it. No user's profile is read or written, and no fabricated complete
save document replaces real source capture.

Ordinary fixed1/60 controls walk5m to the car-head TPV inspection, then walk back
to `[-185.7,-37.2]` for a properly framed eye view. The source pavement bend via
`[-185.5,-35]`, `[-187,-34]` and `[-186.3,-21]` clears the actual parked body.
The final short step to `[-184.4,-18.35]` is on the genuine source **sett**
(cobbled crossing), not the `roads.pavement` polygon. All150 samples are identified:
129 pavement,21 sett. Native support/solids remain live gates. Sampled Source
Walker0.3m/collision-circle clearance is recorded against the current body.
No placement/warp command is used. Captures include TPV, actual pedestrian eye and
the established100m overhead. They require real world and signal draws, both
authored target heads in the gathered packet, correct camera-dependent LOD and
actual Source phase at the capture's own shared clock. Aggregate submitted
instances do not prove that each ID rasterized a visible pixel; pedestrian/TPV
and overhead images still need human review.

A bounded full junction cycle is stepped while muted at5Hz diagnostic rendering.
The observer extracts the actual Source `light` function instead of inventing a
color/phase model. It records all four car phases plus pedestrian go/stop and
captures newly observed phase states. Previous draw status is not compared with
newly advanced CPU time: strict phase/draw coherence uses actual capture metadata.

Before close-eye capture, source heading and the actual camera must have a
front-facing dot >=.92. The actual Source Polyline/offsetLine computes the car
heading; the pedestrian heading retains its authored3°. Camera yaw/pitch are
ordinary look controls aimed using the real published root, actual camera eye
and Source lens offsets. Projecting the real authored housing bounds must keep
the entire head inside32px margins and below190px, clear of the normal HUD.
No HUD or geometry is hidden. Each eye capture retains that framing proof.

The observer waits, using ordinary fixed steps, for both pedestrian stop and go,
then captures `pedestrian-eye-stop` and `pedestrian-eye-go` at the same actual
front position. Waiting is bounded56simseconds; the complete run stays below14
captures. It does not set phases or change the shared clock. Actual red-standing
and green-walking glyph readability remains a human visual check.

Pause must freeze Game and Progress. Actual GPU destruction/recreation must keep
Source provenance, head lifetime keys, retained resource sizes and frozen player
state, then real head draws must resume in eye and overhead views. Each child has
a dynamic confirmed API port, bounded logs, a whole-run deadline and owned
shutdown/kill cleanup. Failure evidence remains in the fresh evidence directory.

CPU syntax/source/observer checks pass without reading an executable, taking a
device lease, building or launching a game/browser/GPU. The real integrated run
and visual review remain pending until Root executes this observer. It makes no
audio/FPS, full traffic, physical shared-post, knock, shadow, flare or mirror claim.

Preserved first run `rust-signal-smoke/1796108012500-9304` (binary
`0ba5ac2b32d101b271c26bc1dc0e1dc7c74cae6352823b5413aac6f965511d51`)
prepared the real head bank but failed the observer's origin/centre assertion
before scripted steps/noon seeding. Its cached origin was `[-187,-40,0]`, current
plan centre `[-187,-38.61995122663266]`; cleanup observed a clean owned exit.
The repaired CPU observer accepts that actual receipt and audits its real body
footprint. The failed run remains failed; a new integrated run is still required.

Second receipt `1796108376938-7312` reached genuine cold capture/noon seeding,
then the resume child was correctly rejected by NativeCLI because the observer
combined `--resume` with `--at`. The cold child passed its clean-exit0 check;
the rejected child also exited (`cleanup_observed:true`; its code was not stored
by that observer version). That receipt remains failed. The shared pure launch
argument builder now supplies `--at` **only** on the initial cold launch and
`--resume hand:1` only on the next launch, preserving `--tile1_2` and the isolated
source profile. CPU checks cover both groups against the current CLI contract.
Future evidence includes each child's actual close code/signal/error.

Read-only review of the current native capture writer confirmed `game`, `camera`,
`capture_samples`, `capture_draw`, `traffic_signals` and `signal_heads`; Progress
and graphics come from that same capture command's status. No old draw packet is
compared with a newly stepped clock. The observer retains all existing NativeCLI
guards, and makes no runtime workaround or new placement/clock command.

Third receipt `1796108832563-12248` is a functional **PASS** on the same0ba5
binary:4335 fixed steps/69.45simseconds, zero readiness retries,101 phase samples,
two clean-exit0 children and12 captures reviewed. Its pedestrian eye/third view
showed the authored hood from the side; the car-eye housing was cropped/under
the HUD. Those visible gaps remain open for that passed receipt. The subsequent
observer-only frontal positions/framing/dual-glyph captures require a new Root
run; they neither relabel that pass nor claim new pixel/renderer qualification.
