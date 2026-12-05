# Native controller input

This connected slice adapts Source `src/gamepad.ts` to the existing native keys,
panels, `Controls` and fixed-step simulation. It introduces no movement or physics
authority. Physical remains the only handling mode. Native reads mapped standard
controllers through pinned [GilRs0.11.2](https://docs.rs/gilrs/0.11.2/gilrs/),
with its extra dead-zone filters disabled and force feedback enabled for the
vibration slice below. Source's0.18 axis
dead zone and squared right-stick response remain in the adapter. GilRs positive
stick Y is converted to the browser's positive-down convention.

The first mapped connected device supplies left-stick aim, LT/RT pedals,
right-stick street look, A/Space, X/E, Y/Q, bumpers, stick clicks and D-pad keys.
Menu opens the native pause/settings entry; menu stick repeat is0.4s then0.12s,
A activates and B backs out. Existing dialogue and action handlers consume the
same keys. Unported native actions remain unavailable. In particular Source L3
means radio only: it cannot invoke native keyboard R's interim on-foot reset.
Right-stick overhead zoom now consumes the same Source-mapped exponential input
as the mouse wheel; complete input parity remains required work.

Focus loss, occlusion and suspension clear held controls. The first clean resumed
device sample latches buttons pressed while the window received no redraws;
held buttons require release. Modal controls release gameplay keys, and held A
cannot become a jump when a panel closes. Disconnect releases the prior device's
keys and analogue controls. Keyboard and pad releases preserve the other device's
held keys. Ordinary keyboard/mouse input restores keyboard hints. Panel/gameplay
hint adaptation caches bounded source/mapped rows; names and story rows retain
their real text, including Czech diacritics.

Device event drain is capped at1024 per redraw. Backpressure refuses a stale
device sample and clears gameplay input. An unavailable reader logs its error
and leaves keyboard input usable. Scripted runs disable the physical reader,
preventing attached hardware from contaminating deterministic scenarios.

## Controller vibration

Source `src/haptics.ts` kinds, the `haptics` on/off preference key, the 120 ms
gap, `hapticCrash` (horn tick, own-vehicle crashes) and `hapticBlast` (< 60 m boom,
< 120 m thud, beside the two native `sound.boom` sites: Fire blasts and aircraft
explosions) drive the selected controller. One `Rumble` prepares four dual-motor
effects when the selected pad changes and drops them on change/disconnect. GilRs
plays effects on its own 50 ms thread, so pulses are 50/50/150/200 ms; pause,
focus loss, load and turning the preference off stop the current pulse. A pad
without force feedback reports `VIBRATION: N/A` and keeps input usable.

The pause menu's last footer row holds the switch. Keyboard V or a click on its
span flips it; LEFT turns it off and RIGHT on (arrow keys, controller D-pad or
stick), so held-stick repeat cannot flicker or rewrite it. The label names the
side that changes it, e.g. `V/RIGHT VIBRATION: OFF`. Status reports
backend-accepted plays and bounded error counters with `hardware_qualified:false`;
no physical motor output has been verified.

## Practical input path

```powershell
node scripts/rust-route-smoke.mjs --fast --gamepad-check --binary=PATH_TO_FROZEN_EXE
```

The existing owned-child/game-lock/Prague route runner now has an input-only
`pad_step` command. It accepts standard device values and focus state only in
scripted mode, with finite axes/triggers and at most120 fixed1/60s steps per
request (batches require mute). It calls the same pad state, native key actions,
simulation, ground-readiness gates and bounded25ms stepping path as native play.
No actor, position, plan, reward or completion is assigned. Ordinary single-step
commands retain their prior path; both kinds of batched input share one helper.

The observer walks/looks, checks L3 cannot reset on foot, opens and resumes the
pause menu, checks modal/focus latches and a fresh jump, and returns to the real
spawn with stick input. It enters the original Hatch with X, probes RT and A
handbrake on the lane, checks disconnect release, then completes the existing
walking/Physical/streaming/settings/save/fresh-reload route. Captures require
TPV, pedestrian Eye and normal overhead review. Software injection cannot qualify
physical controllers or OS focus.

Six focused native checks pass: action edges/disconnect, Source analogue values
and keyboard fallback, modal/focus latching, no-background-redraw resume, bounded
menu repeat/device switching, and retained hint text/identity. Revised English/
Czech hints additionally pass their focused check. Strict native all-target Clippy
and shared App/Render Wasm checks pass. Initial compilation exposed the helper's
unbatched clock locals during extraction; the prior single-step path was retained
and the shared batch helper corrected. The first Clippy run's redundant f64
conversion was removed. These checks do not establish device/release acceptance.

Remaining work includes physical pad connection/disconnection/focus and mixed
keyboard tests, full
settings/save-management affordances and hint coverage, unsupported gameplay
actions as those systems arrive, and macOS/Linux/browser/touch/XR qualification.

## First connected software route, 1 December

Frozen `9f91dcd14e65f58fdf1db174a1e6c4b2368007532771117f1c61b87e95af4e4a`
(source `e054846a`) passes receipt `1796141596156-47288`: genuine pad-input
walking/look, L3 reset suppression, modal/focus latches, captured jump, ordinary
X entry into the original Hatch, RT acceleration/A handbrake and disconnect
release. The existing Physical route then crosses2_1/2_2, returns/exits, changes
F10 settings and retains its real save/preferences in a fresh process. Eight
selected menu/TPV/pedestrian Eye/overhead/cockpit/lifecycle views were reviewed.
Pad labels are readable; the existing coarse night world is not full lighting
or appearance acceptance.

The first receipt `1796141486544-31668` remains failed: its observer expected
positive jump height at0.1s, although the genuine captured clip remains grounded
through7/24s. The corrected observer requires the real Jump animation at0.1s,
then the real airborne phase at0.3s (z0.09560494); it also checks animation state
when rejecting a leaked menu/focus jump. The same immutable binary passes the
repeat. No movement, timing, ground or reward rules were changed for this repair.

Pad commands cover7.93 simulated seconds in0.203 command-wall seconds (about39×),
and the broader route209.58s in16.14s (13×). Startup/captures are outside those
ratios. They do not measure render performance or audible output.

The user-requested Claude CLI worker (Opus high, resolved `claude-opus-5-5`)
authored a standalone public GilRs probe in its isolated worktree. Safe mode,
disabled tools and an explicit public-only prompt supplied no project source.
After one overwritten-initialization warning was removed in review, its separate
Cargo output compiles and runs on Windows: constructor succeeds,604 bounded polls
over5.003s find zero controllers/events, and explicit drop exits0. This verifies
the isolated backend startup/drop slice, not physical devices or in-game focus.

Normal non-scripted native startup also passes on frozen `c8ad6b6f` at
`docs/evidence/rust-controller-reader-startup/1796143830980-14600`: the actual
application reader is enabled with no initialization error, presentation stays
ready, scripted render-rate override is absent and the owned process exits0.
This muted startup uses no connected pad and does not qualify hardware input,
OS focus, audio or performance. The entrance-free Újezd map allocates no metro
marker GPU bank, preserving the intended cold resource admission.

## Connected native overhead zoom

The native adapter retains Source `main.ts2155–2162`'s zoom factor clamp0.5..4
and wheel factor `exp(deltaY*0.0012)`. Source reads `deltaY` directly; it does
**not** inspect/normalize `WheelEvent.deltaMode`. Winit instead supplies positive-up
line or physical-pixel events. The explicit native OS adaptation maps one line
to100 browser-style CSS pixels and physical pixels through the real window DPR,
then reverses the sign. This is a declared native adapter, not an assertion that
every OS/browser device reports identical wheel units. Menus/settings/save/transfer
surfaces retain their own scrolling; unfocused/held lifecycle input is refused.
Phone conversations keep their existing moving-world input behavior.

Source `gamepad.ts234–238` already produced `exp(dead(rightY)*dt*1.2)`; the host
previously discarded that actual `Frame.zoom`. It now consumes it once per normal
poll/fixed scripted pad step. Right X/Y still use the existing squared street-look
path outside overhead. No new movement, clock, RNG, camera framework or renderer
resource is introduced. One8-byte App-local factor survives view changes, ordinary
R, GPU recreation and successful same-process load. Fresh application startup is1;
Source saves/preferences gain no zoom field. Failed load candidates do not touch it.

The helper changes only the eye height of the existing genuine ready Core overhead
frame, preserving its actual ground-relative target, orientation,55° FOV and near
plane. Factor1 is still exactly100m,0.5 gives50m and4 gives400m. Traffic's existing
camera-centred offscreen radius now uses that actual input height, not a stale100m
literal. No population is truncated to fit a view. Source's speed-dependent
120+3.4*speed driving height, easing, lead/heading-up and free-camera behavior remain
separate gaps: status deliberately reports `source_camera_parity:false`.

The bounded radius2 streaming policy/cache budgets remain unchanged. For the
normal55° projection, mathematical flat-ground half-extents (not device proof) are:

| Viewport |100m normal half-width/depth |400m half-width/depth |
|---|---|---|
|960×640 |78.09m /52.06m |312.34m /208.23m |
|1280×800 |83.29m /52.06m |333.16m /208.23m |
|2560×720 ultrawide |185.09m /52.06m |740.36m /208.23m |

The actual map uses250m tiles. A complete radius2 home neighbourhood has at least
500m to its nearest outer tile boundary, so the two normal viewport examples fit
geometrically even at4×; actual availability/CPU/GPU readiness still applies.
Ultrawide/high zoom can exceed that scope, and map edges/missing geometry remain
visible NativeKnown limits. No extra far-terrain demand or budget increase hides
that gap, and this calculation establishes no frame-rate or full-camera parity.

`Command::Wheel{delta_y}` is an input-only scripted seam calling the exact ordinary
wheel handler in positive-down CSS pixels. It never advances simulation time or
assigns an actor/camera pose. Command status exposes `overhead_zoom` with actual
factor/height/clamps/profile/error. Eight CPU cases include the existing real pad
mapping/latches/hints plus zoom bounds, true nonzero support, invalid-frame/input
refusal, DPR/sign/line conversion and both normal viewport radius calculations.
The standalone carrier opens no device. Explicit child paths in `native_gamepad`
only permit that actual adapter to be compiled by the CPU carrier.

The same practical `--gamepad-check` route includes
`scripts/rust-overhead-zoom-check.mjs`: real wheel clamp/reset, right-stick zoom,
actor/Wallet and wheel-clock invariants, modal/focus refusal, latent wheel zoom
without changing TPV/Eye, and restored100m overhead. Captures include normal100m,
close50m, far400m and genuine pedestrian Eye for Root's visual review. The helper
returns the same actors and default factor before the original Physical route,
save/menu/fresh/GPU sequence continues. Software input does not qualify hardware
scroll units, physical pads, GPU performance or undisplayed/missing world content.
No live acceptance for this new zoom slice is claimed by its CPU checks.

Run the same ordinary observer at each requested normal review viewport (one
game at a time; the existing shared lock applies):

```powershell
node scripts/rust-route-smoke.mjs --fast --gamepad-check --viewport=960x640 --binary=PATH_TO_FROZEN_EXE
node scripts/rust-route-smoke.mjs --fast --gamepad-check --viewport=1280x800 --binary=PATH_TO_FROZEN_EXE
```

The viewport option is bounded to those two actual window extents, defaults to
the unchanged960×640, and is recorded with the observer-source hash in the result.

The first live zoom observer receipt `1796157221059-12756` is preserved as a failed
observer assertion. Its real neutral parked Hatch had `vy=-0.008109592266082736`;
during 18 actual fixed ticks it coasted from y=-179.08158725530265 to
-179.08402013298232 while the walker stayed exactly still. Right-stick controls
were genuinely neutral (`throttle=steer=0`, no jump/run/handbrake). The corrected
observer compares instantaneous Wheel actor/clock snapshots exactly, but compares
identity/profile/Wallet and neutral controls across pad ticks, verifies their
actual 18/60 elapsed/source seconds, and records the real coast without freezing
or resetting a body. Captures also advance ordinary fixed ticks, so the final
lifecycle check preserves identities and walker position rather than requiring
all neutral loose-car coordinates to equal their earlier value.

## Native zoom qualification, 1 December

The corrected observer passes on the same immutable `f2bfed07`/source `08e5195d`
at `rust-playable-route/1796157589178-35836` (960×640) and
`rust-playable-route/1796157616546-42888` (1280×800). Five selected normal100m,
close50m, far400m, restored100m and returned genuine pedestrian-eye images were
reviewed from each run. Zoom changes actual projection coverage, restores the
normal frame and leaves the street cameras intact. At far400m, existing coarse
world/ground-edge artifacts remain visible; this is input/camera qualification,
not acceptance of every exposed world builder.

Wheel commands preserve instantaneous actors/time exactly. Real pad ticks advance
18/60s and retain identity, wallet, walker and neutral controls while recording
the parked car's legitimate2.43mm coast. The intermediate failed receipt
`1796157545057-43452` rejects IEEE signed zero as non-neutral; the script-only
fix accepts both0 and-0 while retaining nonzero-control/ownership refusals.
The earlier coast failure stays preserved too. The sandbox-blocked attempt
`1796157534854-1816` never acquired the external game lock; the permitted retry
uses the ordinary shared lock, without changing its location or bypassing it.

The actual software pad check also covers menu/focus latches, foot movement/jump,
pedals, handbrake and disconnect release. Both ordinary streamed Physical routes,
settings and save/fresh resume pass. No device-loss flag was used in these two
zoom runs; this slice's live GPU recovery remains unqualified. Existing software
path checks and all frozen executable evidence remain distinct from hardware.

Each route advances212.167 simulated seconds in10.181/11.496 command seconds,
about20.8×/18.5×; physics stays fixed1/60s. Those command timings exclude startup
and captures and establish no FPS/audio gain. Full Source height/lead/easing,
physical devices and far/ultrawide availability remain open.
