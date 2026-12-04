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
No additional launch/release/lifecycle is required.

## Connected native acceptance, 2 December

Frozen `ccb189db` (Rust `b894a022`) passes the complete help checks in receipt
`1796186113164-14092` before that run's unrelated live-traffic reverse failure.
All three actual English/Czech pedestrian Eye and English car-overhead pictures
were reviewed at960×640: readable text/glyphs, prior-pause restoration and held
gameplay-input refusal pass. The entire receipt remains failed; these completed
help stages are reused without a separate build or full replay. The shared
Native/Render strict build, six affected HUD tests, release and shared Wasm pass.
Hardware-key testing, Bike/Moto pictures and full accessibility remain open.

## Native credits and source access

F1 then C opens the same paused card as an attribution summary in English/Czech. Enter opens the public full credits/licences, S the project source and A the sound-author catalogue in the normal system browser. C returns to controls; closing restores the prior pause state. Destinations are fixed shared sop-app data; no save, map label or user string reaches a shell. Windows uses ShellExecuteW with live terminated UTF-16 buffers; macOS/Linux use direct open/xdg-open arguments with one bounded tracked child, never a shell or a blocking render-thread wait. Requests are rate-limited to one per second. Browser denial is reported in the card with the public address retained.

The existing controls-card observer now checks attribution visibility and unchanged paused gameplay, then returns to controls; it deliberately does not open a tab per repeated mode/language check. Connected Native feature development strict compilation passes43.62s, including the actual Windows shell bindings. Final compatible all-target/default/release checks, one actual native card/browser action, macOS/Linux desktop execution and release source/notices publication remain pending. A successful OS request is not a claim that the page or current native release source has been published. No simulation, money, save format, city entity, camera or world resource changes are introduced.

The next combined banner scenario accepts `--controls-help` to reuse its existing standing approach for English/Czech Help and credits, with paused gameplay/weather checks. Explicit `--open-credits` additionally requests the fixed credits URL once through the real OS adapter; it records request success separately from page availability. This avoids launching another game and replaying the unrelated R1 lifecycle just to inspect the card. Device results remain pending.
