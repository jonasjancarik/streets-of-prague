# Native contextual keyboard help

F1 opens a Czech or English controls card for the actual on-foot, car, Bike or
Moto context. F1, Escape or P closes it and restores the previous pause state,
including when opened over the pause menu. The normal HUD advertises F1.

The content adapts `src/keyhelp.ts` to installed native bindings: numbered
camera views, right-drag orbit, overhead wheel zoom, ordinary entry/exchange,
lane assist, jobs, map destinations, radio, audio/camera preferences and saves.
Only actual runtime job/radio/Photo availability adds those controls. C means
Photo only in a currently eligible overhead view; street C centres the camera.
This is a native text card, not the browser keyboard graphic or complete
controller/touch/accessibility parity. Metro retains its own existing controls
panel and does not open this card during a ride.

Opening clears held keyboard/pad/mouse input and pauses the same Game. The card
consumes keyboard, pointer and wheel input. Scripted gameplay/settings commands
are also held while it is open; status, paused steps, captures, genuine GPU
recovery and close/exit remain available. No save field, new simulation owner,
GPU resource or gameplay RNG is introduced. Text is built only on open and
retained in fifteen bounded rows, using the existing high-contrast HUD/font.
Source scene adoption dismisses the card; GPU recovery preserves it.

The focused native feature-bin strict Clippy check passes. The optional
`--controls-help-check` on the existing Praha/R2 runner adds English/Czech
pedestrian Eye and actual car overhead cards, frozen Game/Clock/weather/Scene
checks, gameplay-input refusal and prior-pause restoration to that same scenario.
No additional launch/release/lifecycle is required. Actual pictures and live
acceptance await the next shared candidate; hardware-key testing and full UI
acceptance are not claimed by compiling this implementation.
