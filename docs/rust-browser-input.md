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
