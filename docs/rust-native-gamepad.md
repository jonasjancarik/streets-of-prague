# Native controller input

This connected slice adapts Source `src/gamepad.ts` to the existing native keys,
panels, `Controls` and fixed-step simulation. It introduces no movement or physics
authority. Physical remains the only handling mode. Native reads mapped standard
controllers through pinned [GilRs0.11.2](https://docs.rs/gilrs/0.11.2/gilrs/),
with force feedback and its extra dead-zone filters disabled. Source's0.18 axis
dead zone and squared right-stick response remain in the adapter. GilRs positive
stick Y is converted to the browser's positive-down convention.

The first mapped connected device supplies left-stick aim, LT/RT pedals,
right-stick street look, A/Space, X/E, Y/Q, bumpers, stick clicks and D-pad keys.
Menu opens the native pause/settings entry; menu stick repeat is0.4s then0.12s,
A activates and B backs out. Existing dialogue and action handlers consume the
same keys. Unported native actions remain unavailable. In particular Source L3
means radio only: it cannot invoke native keyboard R's interim on-foot reset.
The current native overhead camera is still fixed-height; right-stick overhead
zoom and complete input parity remain required work.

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
keyboard tests, overhead zoom, full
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
