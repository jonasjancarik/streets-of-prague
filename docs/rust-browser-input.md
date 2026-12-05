# Shared standard controller input

The browser MVP now consumes the same Source controller state machine as native,
in `sop_app::gamepad`. Native only maps its logical keys to winit. The normalized
body and five existing checks are preserved, including dead zones, trigger/stick
composition, action edges, menu repeat, disconnect/device switches and the first
fresh-sample latch after losing focus. No second movement authority was added.

The browser samples one standard pad through `navigator.getGamepads`, bounded
to16 slots, four axes, sixteen button bits and two normalized triggers. Sparse,
disconnected, short, nonstandard or invalid samples stay neutral. Policy-denied
device access also stays optional rather than stopping the game. The Rust input
boundary accepts at most1KiB and fixed-size typed values. Native and browser
share the resulting `Controls`; browser JavaScript only dispatches the existing
MVP interaction/pause/jump actions and displays controller hints. Right-stick
street look uses the native angular convention. Browser A/D steering now matches
native's positive-left convention. Keyboard and controller jump edges share the
normal next fixed tick. Pause, hidden/focus loss, Source import and GPU recovery
clear pending movement/jump actions and preserve held-button latches.

One browser batch includes the merged retained-world/context recovery changes,
actual input, door audio, Source saves and graphics recovery:

- WebGPU `1796254441287-116` passes X entry/hold/exit, RT driving, A handbrake,
  background-held X suppression, ordinary movement, trusted audio activation,
  Source save/import guards and device rebuild.
- WebGL2 `1796254456585-6560` passes the same combined flow plus loss/restoration
  of the real canvas context and preservation of Game, progression and Source
  bytes. TPV and recovered views are reviewed.
- Five existing shared input tests, browser Wasm strict compilation and release
  pass. Native's thin key adapter joins the next combined native build; no
  redundant native dependency/release build was started for this extraction.

Controller readings in these host scenarios are synthetic standard-device
inputs through the actual browser polling and Rust paths, not hardware receipts.
Source activation after pause requires a pressed button/full trigger before
easing pressure. The first failed scenario omitted that gesture; the second
advanced a tick between retained Source checkpoints. Both receipts remain
unchanged (`1796254345808-3784`, `1796254416925-8464`); corrected scenarios pass.
They do not qualify physical controllers, haptics, touch, XR, full browser game
content or overhead zoom. Those required gates remain open.

Public-only Claude CLI Opus high assessed API boundaries without receiving
application source or local access. Its draft-spec inferences were not treated
as device evidence. Independent primary checks confirm sparse arrays and the
possible policy `SecurityError`: [getGamepads](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/getGamepads),
[Using the Gamepad API](https://developer.mozilla.org/en-US/docs/Web/API/Gamepad_API/Using_the_Gamepad_API).

## Browser thumb and pedal controls, 3 December

The bounded browser MVP now has ordinary on-screen entry/exit, walking, pedals,
handbrake, jump, camera and pause/resume controls. They appear for a coarse pointer,
the first touch, or `?touch`. Source thumb dead zone/travel, control precedence and
one-hand reversing thresholds live in `sop_app::touch`; the host submits intent to
the existing Core movement. The existing `touchDrive` preference key selects
pedals or one-hand stick driving. Physical remains the only handling mode.

Pointer cancellation, capture loss, blur, hidden state, pause, loading and graphics
recovery release held intent. Entering/exiting also releases obsolete pedals and
handbrake. Real HTML buttons provide keyboard activation. Responsive HTML hints
replace the fixed desktop bitmap instructions; small nonblocking notifications
preserve the scene view on a phone. Native HUD behavior is unchanged.

The shared Source-policy check, strict Wasm and release build pass. Actual Chrome
WebGPU `1796264484393-23788` and WebGL2 `1796264523521-744` pass the combined
ordinary movement, touch, Source saves, existing audio gate and graphics recovery
flow; the latter also restores the real canvas context. Reviewed390x844 portrait,
760x390 landscape, eye-height and overhead views are readable. The touch flow
uses real browser-automated pointer handlers, not state/position mutation. It
approaches the actual reconstructed car door using the existing model geometry.

The initial observer assumed the former parked car survived the Source-save
reconstruction and failed (`1796263010113-11188`). Intermediate raw software
passes (`1796263190913-3168`, `1796263206194-4300`) have rejected phone appearance:
overlapping hints, a large toast and an observer resize-before-render capture.
Those receipts stay unchanged; the corrected presentation passes are separate.

Run the existing `scripts/rust-browser-smoke.mjs --touch --audio --source-saves
--recovery`, adding `--webgl2 --context-loss` for fallback. Physical phone/tablet
input, pinch/overhead zoom, haptics, XR, complete localization/accessibility, full
streamed content/Rapier and broader audio/browser release gates remain required.

## Shared overhead zoom and canvas gestures, 3 December

Browser wheel, two-finger pinch and the controller right stick now use the same
Source zoom policy as native. The existing native100m camera transformation,
0.5–4 clamp, wheel exponent and ground-relative target moved unchanged to
`sop_app::overhead_zoom`; native retains its OS line/pixel/DPR adapter. Browser
wheel uses the original raw `deltaY`, pinch uses previous/current finger spread,
and the shared controller supplies its existing zoom factor. None moves actors.

The canvas retains at most two touch pointers. Street swipes use Source's
short-screen angular scale; overhead gestures do not orbit. View changes, pause,
focus loss, loading and graphics recovery clear gesture ownership. A resumed
stale finger cannot continue a prior pinch. Zoom is retained across GPU recovery,
and ordinary input cannot change it while paused or in a street camera.

Strict Wasm and release pass. Combined WebGPU `1796268792942-21216` and WebGL2
`1796268806189-6832` pass actual canvas wheel/two-touch events, controller zoom,
clamps, focus cancellation and retained camera recovery, alongside the existing
walking/driving, touch, Source saves, door audio and context-loss checks. Reviewed
near/wide overhead views show the expected projection with readable controls.
Run the existing browser smoke with `--zoom`; the native OS/shared zoom checks
join the next combined native batch. No physical phone/controller or XR receipt,
full streamed browser/Rapier capability or overall platform completion is claimed.

## Player horn and bicycle bell input, 5 December

Source `honk(on)` now reaches the browser. The horn key is **Q**, not H (H only
folds the Source help card). Every path sends press and release edges to
`WebGame::horn`, which is audio only:

- Q keydown without repeat, and Q keyup. The help line now reads `Q horn`.
- Controller Y (standard button 3). The shared pad maps it to `KeyQ`;
  `WebGame::gamepad` passes those changes on, as Source gamepad.ts dispatches
  them as key events. The controller hint reads `Y horn`.
- A touch **Horn** button, shown only while driving, as in Source touch.ts.
  The first finger or key sounds it and the last one releases it. Pointer
  cancel, capture loss, blur and `touch.clear()` also release it.

`WebGame::pause` (pause, Settings, focus or visibility holds, recovery and
resize), `gamepad_suspend` and a Source load release the horn, as native's
pause, focus and reset paths do. A keyup skipped during a host hold is covered
by those releases. The shared `road_horn` gameplay follow-on now delivers car
scare-ahead and the immediate browser `tick` through this same ordinary action.
It is independent of the audio context, sound preference and optional devices;
the browser tram bell remains required. See `rust-browser-host.md` for the sound.
