# Source context request mapper

`sop_app::sound::SourceContextClock` is a platform-independent owner of source
sound-on intent, observed context presence/state and main.ts's `soundHeld`
transition checkpoint. It makes no device calls and invents no hardware suspend
or resume promise. Native rodio's software clock can be changed synchronously;
the host then reports that observed result. Browser/platform request failures
leave observed state unchanged until an actual observation says otherwise.

The initial sound preference is caller-owned. A new helper has no context and
`soundHeld=false`, exactly as in the source. `ContextState::NotRunning` covers
all nonrunning states, including suspended, closed and interrupted: the source
only compares against `'running'`, and retains the existing context even when a
resume attempt fails. `ContextRequest` is None, Create, Resume or Suspend.

- `hold(true, hidden)` requests Suspend if a context exists, even while off.
- `hold(false, hidden)` requests Resume only while on and visible. Off leaves
  the previously observed held context held.
- `toggle()` flips sound intent without needing a context. Toggle-on requests
  Resume whenever one exists, even while hidden or gameplay is paused.
- `start()` requests Create when absent, including while off. With an existing
  context, it requests Resume only while on and nonrunning.
- `sync_game_pause(paused, hidden)` records only a change in the source main-loop
  pause value, then calls hold. It records changes even before context creation.
  Repeated sync does not reissue a request after visibility/start/toggle resumes.
- `visibility_changed(hidden)` issues the source independent visibility hold.
  Direct holds can map other real source suspend/occlusion events. Neither
  changes the gameplay-pause transition checkpoint.

Requests do not optimistically change `running()`. After actually creating a
context, the host calls `created(sample_rate, state)`; invalid new contexts must
be closed. Source admission is exactly `sampleRate > 0`, including its tagged
mock-only Infinity boundary. An already-present context cannot be overwritten.
`observe(state)` updates only an installed context and cannot create a phantom
one. Native can apply the actual Gate running state and immediately observe the
result; an unavailable backend must not be reported running.

`on()`, `context()`, `running()`, `last_game_pause()` and
`start_listeners_removable()` expose the state needed by consumers. The last
getter follows the source gesture-handler condition: listeners can be removed
when the actual context is running, including while sound intent is off.
Mixer/quiet targets, radio streaming, preference writes, UI input ordering and
graph/device creation remain with their real owners. This helper does not
pretend those effects occurred.

`scripts/rust-reference-context-clock.mjs` executes actual audio.ts hold,
toggle, resume and the start prefix through context assignment, plus the actual
main.ts `soundHeld` initializer and conditional. Recording objects collect
requests; constructor outcomes, observed state changes and failures are injected
separately. Graph construction is intentionally outside this fixture. The 67
source decisions cover pre-context pause, held release while off, hidden toggle,
independent visibility/game holds, repeated sync, start retries, zero/negative/
NaN sample rate, failed creation, closed/interrupted contexts and listener removal.
Two Rust unit tests match those source traces and reject phantom/replacement
installations. All-target sop-app Clippy with warnings denied, rustfmt and the
offline wasm32-unknown-unknown sop-app compilation check pass.
There are no per-frame allocations, platform dependencies or new Cargo features.
No native host integration, hardware interruption or browser execution claim is
made from this CPU-only request-mapper test.

## Native software context integration

Native now owns this mapper rather than deriving its audio clock from every
Game.paused snapshot. Actual game-pause transitions and window visibility/
suspension events submit source requests independently. Repeated rendering and
status reads do not repeat holds. Toggle-on can therefore resume audio while
gameplay remains paused; an unpause while off leaves a held context held.

Successful native graph creation applies its running Gate before observing that
state. Its software context rate is 44,100 Hz before the OS sink resamples;
this is not a claim about the hardware device rate. An unavailable default sink
leaves context absent, retains bounded decoded clip Arcs and retries from later
pointer/key start gestures. Constructor-equivalent start listeners retire only
after a successful running observation. The opt-in audio_start command exercises
that same listener path; it cannot revive a listener already removed. Native
settings/radio persistence and real device-interruption notifications remain open.

The mixer publishes its existing context frame counter after each completed
128-frame quantum. The earlier start-of-poll publication remained one quantum
behind at an exact boundary, then appeared to catch up during the first held
poll. Full radio callback comparisons exposed this; moving the same single
atomic store to quantum completion fixes scheduling and preserves the command
poll order. Tests pin 0/127/128 frames, held polls, muted time and resume. This
is a shared native audio clock correction, rather than a radio time offset.

Root repeated the actual native output check after this correction in
`docs/evidence/rust-stage8/audio-clock/1796038980969-36448`: hold/mute/resume,
unpause-while-muted, toggle-on-while-paused, removed start listener, six footfalls
and seven horn input/release calls pass. TPV, overhead and eye captures were
inspected; they retain the existing MVP presentation limitations. This check
uses an exclusive correctness lock, confirms this child's API port before
commands, and makes no audible, OS-interruption or performance qualification.

Reads do not advance time; no extra per-sample atomic, output
readback or callback allocation is introduced. `node scripts/rust-audio-clock-smoke.mjs`
opens the actual default output and verifies callback time through hold, mute,
unpause-while-off, toggle-on-while-paused and removed-listener cases. It passes
six ordinary FPV footfall submissions with zero unready/lifecycle-drop results.
All 28 selected audio/native-producer CPU tests, strict native Clippy and shared
Wasm checks pass. The first scene assertion used a bare Queued string, then was
corrected to inspect the actual Queued(Recipe) result; no audio gate was changed.
These results do not measure audible loudness, hardware loopback, interruption
recovery, settings UI, full producers or game performance.
