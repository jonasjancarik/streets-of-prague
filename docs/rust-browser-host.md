# Secondary Rust browser host

This initial B1 implementation uses the same Core walking/Physical driving,
bounded actual Újezd reader, collision raster, chase/eye/overhead camera,
canonical avatar/car assets and retained wgpu renderer as the Stage2 native
MVP. JavaScript owns browser inputs, canvas sizing and presentation scheduling.
It does not implement a second game simulation. Native feature completion
continues independently.

## Ordinary fixed-step receipts

`await __rust.step(N, input)` requests N nominal control frames of exactly1/60s.
Ready work keeps the existing batches of up to eight nominal frames with one
picture/ActorFlight/IO window, not a draw or full status per world tick. Each
nominal prelude (bus watch/Board/PID) still advances once. Presentation time from
completed frames stays retained if a later frame in the batch holds.
Source bus waiting retains its genuine acceleration up to12×: accepted world
ticks remain fixed1/60s and are reported separately in `step_batch` and
`control_frame`. `fixed_steps` / `completed_steps()` always count accepted world
ticks; they need not increase by N. A partially accepted frame keeps its input,
scale, remaining accumulator and once-only bus Board/watch/PID phase until
Source support and Queue readiness resume it. Polls acknowledge no new frame.
A retained RAF frame is drained first and reported as `warm_frames` /
`warm_world_steps`, separately from the requested frames. Paused and Metro UI
frames explicitly report their mode and may accept no street world ticks.
Explicit pause, load, arrival and recovery boundaries discard unaccepted
scheduling debt under the existing owner/cancellation policy. The inline retained
state is prepaid by its actual target `size_of` in the Source CPU invoice.

Presentation keeps accepted world animation separate from unscaled view time.
Camera, Eye, bus follow, minimap and mist springs consume the latter through
bounded CPU updates; batching still submits one picture. Weather receives one
completed frame's exact world and real deltas, and FX phase follows real time.
A same-player pause/recovery settles the accepted part of an interrupted Weather
frame once and retains accepted animation; its unaccepted ticks are explicitly
reported as world_discarded. Controlled animation time is tied to actual Scene,
full body ID and role; it cannot cross a handoff. Successful Source replacement
retires the old Scene's presentation instead of lending it to the new owner.

Build with the locked Rust dependencies, installed wasm32 target and
`wasm-bindgen-cli0.2.130`:

```powershell
./scripts/rust-browser-build.ps1 -WasmBindgen C:/path/to/wasm-bindgen.exe
node scripts/rust-browser-host.mjs --assets=C:/path/to/project/public
```

An isolated feature worktree can supply `-ToolchainRoot` to use the main
checkout's portable Rust installation. Cargo output stays in its own
`rust/target-browser`; generated web glue stays in `rust/browser/pkg`.
The local server binds127.0.0.1, serves `/rust-host/index.html` and mounts the
canonical public assets without copying them. `?backend=webgl2` explicitly
selects the same renderer's GL backend; default is WebGPU. A successful Wasm
build alone establishes neither backend's actual browser acceptance.

Controls: WASD/arrows, Shift to run, Space handbrake, E enter/exit,
V camera, drag to orbit, P/Escape pause. F5 or the Save button writes a new
canonical Source manual slot; Load resumes the most recent slot. Blur and hidden visibility pause and
discard scheduling debt. RAF feeds bounded fixed1/60s Core steps; a read-only
status and bounded ordinary-input control seam permit actual browser scenarios.
There is no position mutation or JavaScript physics mirror.

The bounded ordinary lifecycle runs in actual Chrome158.0.8127.89 on
NVIDIA RTX5060Ti: walk, timed E entry, Physical acceleration/braking, E exit,
pause and resize pass on WebGPU and WebGL2. Three initial WebGPU camera views
are reviewed. The GL backend reports ANGLE/D3D11 on that hardware. This covers
the simple Stage2 scenery and actor kit, not current native visual parity.
The prepared Wasm linear-memory extent is402,980,864B; this is not process RSS
or a mobile acceptance result. The glue Wasm is approximately7.4MB before
HTTP compression. Startup observations made alongside builds are diagnostic,
not clean performance measurements. Failed initial spatial-page/canvas-format
receipts stay preserved alongside the corrected runs.

Reproduce the existing ordinary lifecycle with
`node scripts/rust-browser-smoke.mjs`, optionally `--webgl2` and
`--assets=C:/path/to/project/public`. It uses the shared exclusive game lock,
pins the bundle inputs and records the actual adapter, without claiming FPS.

The next browser slice connects actual Prague civil time and the existing shared
lossless Source save adapters. `--source-saves` extends the same ordinary smoke
with foot and occupied-Hatch geographical/progression round-trips, Source-v1
upgrade, actual Source TypeScript validation, opaque-field preservation, refused
newer/other-area imports and protected corrupt slots. WebGPU receipt
`1796238859351-3152` and WebGL2 receipt `1796238714827-20608` pass; both include
the real Save/Load buttons. The final WebGPU case also checks dynamic-weather
refusal; prior fixed-clear WebGL2 inputs are unchanged. Same-origin keys are `save:hand:<millis>`.
Quota/permission failures propagate without deleting prior data; no incompatible
private Game JSON is written. Slot mutations commit the raw baseline only after
the storage write succeeds. Explicit import/export methods use Source documents.

This bounded host admits fixed clear weather, no police heat, on-foot and the
canonical matching empty-variant Hatch without wider vehicle/dent/box state.
Unsupported saved content is refused before live or stored state changes.
Wider source-save consumers, menus, autosave/settings and quota/device matrices
remain required browser parity; the original documents stay intact.

`--recovery` also destroys the actual graphics device while paused and prepares
a replacement from retained CPU world/model data. The old GPU resources drop
before replacement allocation. Gameplay, progression and Source export bytes
remain unchanged; the renderer generation advances once. WebGPU receipt
`1796239568673-11984` observes its real lost-device callback. WebGL2 receipt
`1796239557157-20984` records the real explicit host destroy separately because
that backend does not report the same callback. The initial GL callback-wait
failure is preserved. These checks do not qualify unexpected hardware/context
loss beyond the explicit host action in those earlier receipts. The host offers automatic callback
recovery and a retry control while retaining recoverable CPU/save state.

Paused capture uses a read-only collision-readiness query; paused restore validates
support before retaining the caller's pause state. No simulation tick is advanced
to save or recreate graphics.

Actual WebGL context restoration is now connected separately. Canvas listeners
are installed before GPU creation; loss opts into browser restoration, holds
input/movement and silences voices. The host waits for `webglcontextrestored`
before dropping/rebuilding the old GPU owner once from retained CPU data.
Repeated/stale events are guarded and listeners are removed on final page exit.
This uses the documented [context-lost event](https://developer.mozilla.org/en-US/docs/Web/API/HTMLCanvasElement/webglcontextlost_event)
and [restoreContext readiness](https://developer.mozilla.org/en-US/docs/Web/API/WEBGL_lose_context/restoreContext).
The pinned wgpu-hal30.0.2 GL canvas adapter installs neither listener; a public-only
Claude Opus high assessment and local source inspection confirmed this boundary.

Actual Chrome/ANGLE receipt `1796245938346-21616` uses `WEBGL_lose_context`
on the real game canvas, observes default prevention and lost/restored events,
refuses movement while lost, and rebuilds exactly one GPU generation. It retains
Game, progression and Source bytes and presents the reviewed recovered view.
The same short flow includes walking/driving, audio, saves and explicit device
recovery. Hardware GPU-process crashes, loss during initial preparation,
mobile/other browsers and XR still need their own qualification.

Browser sound now activates from a trusted key or pointer gesture and plays the
actual `bump-door.m4a` recording for shared `Game.advance_presentation` door-shut
events. This also connects the previously missing Source door presentation clock.
Shared Rust `sound::door_recipe` supplies spatial gain, stereo, filter and rate;
its independent audio random stream does not advance gameplay randomness. The
Web Audio adapter retains the Source0.8 master and -14dB/4:1 compressor, bounds
voices to8, disconnects retired nodes and stops voices on pause/mute/recovery.
Decode is generation guarded and bounded; the actual clip is0.520s/99,832B decoded.
The M key and Sound button work. No recording is queued before readiness.

`--audio --source-saves --recovery` reuses the ordinary walk/entry/drive/exit
scenario. Actual WebGPU receipt `1796245506601-15544` and WebGL2 receipt
`1796245522025-26308` pass trusted activation, actual shut event/recipe playback,
pause/mute cleanup, Source saves and graphics recovery with no console errors.
Eye and TPV pictures were reviewed. This qualifies bounded door playback and
activation; engine, footsteps and remaining world sounds are still required.
It is not full audio, mobile, performance or exact PCM qualification.

## Browser foreground audio, 5 December

Walking and driving in the browser now sound like native, with one shared
implementation. Eye-view footsteps and jump landings come from the shared
gait. Engine, drivetrain and tyres use the Source graph, and collisions use the
Source crash control, recipes and recordings. Doors keep their existing path.

- **Shared code.** `sop-web/src/foreground_audio.rs` compiles the native
  `audio/foreground.rs` (+`specs.rs`) and `audio/crash/{control,names,recipe,dsp,shaper}.rs`
  and `audio/wave.rs` unchanged through `#[path]`. The native side only gained
  explicit module paths, a verbatim split of `crash.rs` into `control.rs` and of
  `recordings.rs` into `names.rs`, `Frame::from_game` (moved from
  `native_audio::foreground`, which now calls it) and a `Foreground::drive()`
  readback. Behaviour is unchanged.
- **Events.** Every fixed step drains the actual `Game::take_native_impacts`
  bound to the occupied body (the Original Hatch key or the owned body's
  `CityActorId`). It never reads `last_impact`. Owned-road `PersonCrash`
  events become Source `Person` crashes. Gait contacts go through the shared
  `FootfallPicker`, using the real Source sound receipt at the walker's layer,
  the perch override and the weather cover. Each render frame sends exactly one
  `Sound.update` with the occupied car's actual speed and slip, its variant's
  engine, its `vmax` and the last step's throttle. Doors, footfalls and crashes
  share one epoch/sequence; a Source load starts a new epoch.
- **Clock and gates.** The rendered-frame counter is the only audio clock.
  Hold (pause, hidden page, graphics/restore/resize holds or a suspended
  context) renders nothing and stops scheduled blocks, so the clock freezes.
  Mute fades the master, keeps the clock running and suppresses admission, as
  native does. A running context at 44.1 kHz is required (`sampleRate:44100`);
  any other rate is reported and leaves doors/footfalls working.
- **Playback.** Rust renders planar 1024-frame blocks: engine, tyres, crash L/R
  and the Source duck offset. WebAudio schedules them about 80 ms ahead. The
  output stage is the Source graph: stored `mix` bus gains, the ANC 500 Hz shelf
  on noisy buses, the duck driven at audio rate by the rendered channel, the 0.8
  master and the -14 dB 4:1 compressor. Doors play on bangs and footfalls on
  city, using the actual `bump-door.m4a` and `footfalls.wav`.
- **Tyre material.** The browser has no `DriveGraph`, so the Source
  `surfaceUnder`/`surfaceT` rule runs over the resident tiles' own street
  receipts. The shared `sop_world::sound_surface::tyre_surface_streets` and
  `TyreLatch` (native `Events` uses the same latch) are called in native
  `update_audio_frame` order, just before the one `Sound.update`. The query
  runs every 0.2 s while a car is occupied, at the occupied body's actual
  position (Original or owned). It uses the 20 m Source `around` tiles in
  order, each admitted exactly as `DriveGraph::add_batch` admits it, with the
  lane-offset distance and the first copy of a repeated edge id. It reports
  asphalt, setts, pavers or pavement, and the current Weather wetness goes with
  it. A tile that is not resident or has no receipt, a refused batch, a legacy
  world or a changed set of resident streets gives no material: squeal stays
  silent and `tyres_ready` is false. A changed set forgets the material at
  once, and the next scheduled query, at most 0.2 s later, restores it. This is
  where the port differs from Source, which keeps the last material. Asphalt is
  never assumed. Source has no
  gravel, grass or snow tyre material. Its wetness and `TYRE.level`/`rumble`
  are inaudible, and snow changes only Rapier road conditions.
- **Resources.** One permanent loan pays for the synth and the tyre query
  scratch. On x86-64 it is 6,171,012 B: `Synth::retained_bytes_bound` of
  6,170,724 B (engine tables, control queue, 16 crash event slots, the exact
  13-clip recording bank of 3,133,756 B, and the block) plus a 288 B
  `NearbyTiles` with 16 slots. The wasm32 figure follows from `size_of` and is
  reported as `synth.invoice`. The loan is reserved from the Source tile cache
  with `reserve_temporary_cpu` before any table exists and is kept for the life
  of the game. The query allocates nothing and keeps no graph, path or Arc. Render, submit and crash do not allocate. The page bounds blocks in
  flight to 8, its buffer pool to 8 and voices to 8. Recordings are admitted only
  with the qualified Source frame count. The base B1 profile has no Source cache
  and reports the gate.
- **Scripted bursts.** If 16 `Sound.update`s arrive with no rendered audio, for
  example from `__rust.step(N)` with the context clock frozen, further updates
  are deferred like native Held (drivetrain frozen). This replaces overflowing
  the 64-slot queue and resetting the graph. Ordinary frames never reach it.
- **Preferences.** Startup reads the stored Source `sound`, `mix` and `anc`. M
  and the Sound button store `sound` through the shared `PreferenceEdit`.

Still open:

- Covered-passage roofs and snow exposure now read the World-owned Source
  roof cohort (see "Browser roof exposure and shelter" below). They stay
  `Missing` wherever any contributor is not certified ready.
- Traffic and tram audio, radio, hardware loudness and performance (world and
  weather audio and Settings > Sound followed; see the next section).

`--audio` in `scripts/rust-browser-smoke.mjs` now also checks:

- the prepay;
- an engine run on real animation frames (Queued updates, drivetrain readback,
  blocks reaching WebAudio, no queue/voice/invalid errors);
- an eye-view walk and jump on real frames with played footfall recipes;
- a muted walk where the gait advances with no footfall calls;
- Source tyre material refreshed on real frames from resident street
  receipts (`Queued { tyres_ready: true }`). Status has three states: a known
  material, a typed `error`, or unknown (`surface` and `error` both null).
  Source has no empty result, because off-street is `pavement`. After a query,
  unknown happens only when a change in the resident street receipts makes the
  shared latch forget its value. The check then requires `tyres_ready: false`
  and a pending refresh (`refresh_in` within 0.2 s). It waits up to 2 s of real
  frames for the next query to give a known material, and records that wait as
  `unknown_before_material`. An error or an unresolved unknown fails the
  check. Example: receipt `1796487424643-12720` sampled that window with the
  Ujezd bus on Zborovská (tile 2_1). The Source rule over that tile's receipt
  gives asphalt there (1.2 m inside the carriageway). Then a real keyboard handbrake
  turn past the 2.5 m/s squeal threshold that must deliver squeal PCM on the
  tyre channel (`tyreBlocks`/`tyrePeak` in the page adapter);
- the pause hold (no blocks in flight, audio clock unchanged);
- the stored `sound` preference;
- with `--haptics`, that the same actual collision reaches crash audio.

CPU evidence is in `.codex-attachments/audio-carrier` (`run.cjs web|clippy|test`).

Still required for B1: native input/state
comparison, remaining audio,
startup/size/memory and mobile results. This initial host intentionally writes
no private Game JSON as an incompatible Source save. Wider native features,
controllers/touch/accessibility, WebGL2 alternatives and actual headset XR
presentation remain separately tracked browser release work.

The existing public-only Claude Opus assessment is in the ignored
`.codex-attachments/claude-public-wgpu-xr` receipt. It is an API feasibility
report, not device evidence. Normal canvas surfaces do not establish XR
compositor support. The exact pinned public wgpu/HAL APIs and real headset
capabilities must be checked before choosing an XR binding or bounded adapter;
the existing TypeScript game is not counted as Rust XR completion.

## Browser weather events: Settings > Game > Weather, 5 December

Before this change the browser's `Progress.weather` was built as Source fixed
Clear and never stepped. Now the shared Core `Weather` is stepped, and an
ordinary Source control changes it.

- **Producer and order.** `Session::advance` is the browser's one Weather
  producer. It runs once per fixed 1/60 s simulation step, in native order:
  the clock (step prefix), then `Weather::update(dt, clock.t, dt, …)` on that
  same clock and step (Source `weather.update(dt * run, clock.t, dt)`; native
  `update_weather_conditions`), then the wallet. The forecast and season come
  from the shared clock and `Season::at(season_day)`. No second weather or
  simulation clock exists. Lightning draws ambient `Math.random`, which is
  independent of gameplay randomness and of Weather's own forecast stream. A
  draw is taken only while `storm > 0.3`, and `status().weather.lightning_draws`
  counts them. Pause, holds and hidden pages run no step, so the forecast,
  transitions, flash age and lightning stream all stand still.
- **Selector.** `sop_app::weather_settings` is Source's Settings > Game >
  Weather row (`settings.ts`): Changing, Clear, Cloudy, Rain, Thunderstorm,
  Mist, Snow, in EN/CS from `cs.ts`. It reads `fixed ? kind : 'auto'`. Picking
  a kind is Source `weather.set(k)`: gradual, fixed, and it ends Live
  following. Changing only clears `fixed`. The browser Settings gains Source's
  Game tab, first in Source order (Game, Display and controls, Sound). It
  stores `settingsTab = game` like the other tabs. Left/Right/Enter choose,
  Left/Right/Home/End move between tabs, LB/RB step through the tabs, and a
  tap on the row cycles it. Settings only opens while paused, so a choice
  waits for play, and the transition then runs over Source's 25 s/150 s
  rates. Settings still opens on the main rows unless the stored tab is
  Sound. That is the browser's existing behaviour: Source's fallback for an
  absent `settingsTab` is `game`, and a stored `game` cannot be told apart
  from it. The weather is not a preference; Source keeps it in the saved game.
- **Startup default (unchanged).** The browser still starts on the shared
  `Progress` fixed Clear (forecast seed 11, as native). Source's default with
  no `?weather` is Changing with a random seed, but this host has no start
  screen or `?weather` link, and every existing browser reference and observer
  starts from fixed Clear. Choosing Changing in Settings gives the Source
  automatic forecast.
- **Live weather.** Source starts following real weather only from its start
  screen (`begin(kind, clock, live)`). The Settings row has no Live chip, and
  Changing keeps Live following when it is already on. The browser has no
  start screen, so `Weather.live` never becomes true. No report request,
  timer or network adapter exists, and `status().weather.live_reports` says
  `unavailable_without_start_screen`. Native keeps its bounded Open-Meteo/ČHMÚ
  adapter for its own selector.
- **Consumers (all read the same `Progress.weather.conditions()`).**
  - WeatherSound: rain hiss and patter, snow wind, and thunder from the strike
    counter.
  - Ambience inputs: rain and snow.
  - Foreground tyre wetness.
  - Rapier road grip: wet, snow cover, street snow.
  - Footfall footing: cover/cleared.
  - Source sky lighting: cloud, mist, cover, lightning flash.
  - Facade wetness, asphalt wet/rain/snow/cleared, roof snow.
  - Formed-car wet/snow.
- **Saves.** Capture over an imported document now patches only
  `weather.kind`/`weather.fixed` from the live owner, as native does; sibling
  raw keys stay lossless. A fresh capture already wrote them. Load admits
  every Source kind and mode. The old "wider browser profile" refusal is gone.
  Load applies Source `begin(fixed ? kind : automatic(kind), clock.t, false)`
  and then `fixed`, which settles the wet street or snow cover. Live following
  is never saved. A failed import keeps the live state.
- **Rain/snow presentation.** The opt-in Source material profile now requests
  the same retained native `with_precipitation` bank and 36x36 exposure cover.
  Plain Source/B1 keep the explicit missing-particle note. Default/local mist,
  umbrellas, spray and chimney smoke remain required browser consumers. Snow footfalls with `cover > 0.48` use the browser
  precipitation top (see "Browser roof exposure and shelter" below) and stay
  `Missing(Exposure)` wherever it is not ready. They are never guessed.

The `--audio --source-world` observer (`observeWorld`/`observeRain`) does the
following with ordinary controls:

1. Opens Settings > Game and checks that it starts on Clear.
2. Presses Right twice to pick Rain, and checks the stored `settingsTab=game`
   and the not-drawn note.
3. Checks that the paused choice leaves the conditions unchanged.
4. On real frames, waits for Source's rain ramp (`cloud > 0.8`, then
   `rain > 0.1`, about 22 s) and asserts:
   - WeatherSound is `Queued` and weather-bus blocks and peak are above 0;
   - the Ambience reads the same rain;
   - no lightning draw happens without a storm.
5. Checks that pause holds the Weather exactly and that `M` holds WeatherSound.
6. Picks Clear again through the same row.

The Source save observer imports rain/fixed, mist/changing (→ cloudy),
snow/changing and clear/changing. It checks the settled conditions, and that
the export has the live kind/fixed with a sibling key kept. CPU tests are in
`sop_app::weather_settings`. They cover chip order and keys, the gradual
choice reaching the shared conditions, storm lightning drawing only the
supplied stream, Live kept under Changing, and save patches and restore
fallbacks.

## Browser world and weather audio, Settings > Sound, 5 December

The browser now has the Source city Ambience and the Source WeatherSound, plus
Settings > Sound, with one shared implementation of every rule.

- **Weather.** `foreground_audio.rs` compiles the native `audio/weather.rs`
  unchanged (rain hiss and patter, snow wind, thunder) on the engine graph's
  shared Source noise, and the native command slots it uses
  (`audio/mixer/queue.rs`, moved verbatim out of `mixer.rs`). Rust renders it
  as a sixth block channel into the Source `weather` bus. Each render frame,
  after the foreground update and only on the Source world, the browser
  sends the owned Weather conditions with the shelter latch through
  `WeatherFrame::from_conditions`. This is native `weather_frame`, moved into
  `weather.rs`; native now calls it. Thunder follows the Weather's own strike
  counter. The browser starts on Source's fixed Clear, so the weather bus is
  silent until the player picks other weather (see "Browser weather events"
  above). That is the live answer, not a gate. Bursts with no rendered audio
  defer like the foreground update.
- **City ambience.** `world_audio.rs` compiles the native ambience targets
  (`audio/ambience/targets.rs`: ambienceGains, ambienceMuffle, shelter, aloft,
  moved verbatim out of `ambience.rs`) and runs the native ambience input
  chain over the resident Source tiles:
  1. density, the Source `footfall.json`/`footfall.png`;
  2. the player's own tile and Source `around(150)`;
  3. every named tile's admitted street receipt, for `roadNoise` via
     `sop_world::ambience_spatial::road_noise_streets`, which matches the graph
     query in every load order;
  4. footfall `busy_150`;
  5. the shelter latch, the Source clock hour, the season and the Weather.

  busyT is 0.5 s on the render clock and stands still while paused. Source
  `footfall.beyond` reads `world.builtUp`, which only countryside tiles fill,
  so on a map without a countryside the area beyond the raster is a checked 0.
  A map with a countryside reports `BuiltUp`. Ujezd has no
  motorway/trunk/primary/secondary street, so its Source roadNoise is 0. The
  browser has no aircraft, so `aloft` is 0.
- **Recordings.** The page decodes the seven actual `amb-*.m4a` recordings one
  at a time, within the native caps (4 MiB each, 16 MiB encoded, 90 s, 128 MiB
  PCM). Rust admits them only at their qualified Source frame counts
  (111,308,400 B in total) and draws their Source start offsets
  (`Math.random() * duration`) from the audio stream, once per context. The
  page plays each one, as Source's Ambience class does, through a 20 kHz
  lowpass and a gain into the city bus. It moves them to the targets Rust
  queued: gains over 2 s and muffles over 1 s. As in Source, that PCM lives in
  the page's AudioBuffers, not in Wasm memory.
- **Footfall density.** The page fetches the Source world's footfall files and
  decodes the PNG unscaled and without colour conversion. Rust checks the
  encoded PNG against the native loader profile
  (`ambience_spatial::qualified_gray8_png`) and reads the red channel of
  opaque gray pixels. It reserves the map's exact bound from the Source cache
  before allocating: 18,820 B for ujezd.
- **Output graph.** All nine Source buses are built. The noisy buses (engine,
  tyres, traffic, trams, city, weather) get the ANC shelf, and the ducked
  buses (the noisy ones plus radio) get the crash duck. A volume change moves
  that bus over 0.05 s. ANC moves the noisy buses and shelves over 0.4 s. The
  Sound toggle moves the master.
- **Context lifecycle.** The first trusted key press, click or tap anywhere
  creates the context, inside Settings too and with sound off (master 0).
  Gamepad buttons cannot start browser audio. Hold (pause, hidden page,
  graphics or restore) suspends the context, as Source `sound.hold` does, so
  the loops, weather and engine freeze with the Rust clock. Mute keeps it
  running. A closed context is replaced at the next gesture; its loops are
  detached and re-attached with new offsets.
- **Settings > Sound.** `sop_app::sound_settings` is the Source Sound tab:
  Sound, Car radio, Noise cancelling, and a Mixer of nine 0–200 % sliders in
  steps of 5, in EN/CS. It is a sibling page of the main rows behind a tab
  list. Left/Right/Home/End work on the tabs, and LB/RB on a controller.
  Up/Down/Left/Right/Enter move the rows; pointer and touch use the chips and
  sliders. Every edit is the Source key write: `sound`, `mix`, `anc` and
  `settingsTab`. Car radio is read-only, keeping its stored value, until a
  browser radio exists. Mixer groups with no browser producer (traffic, horns,
  trams, radio) keep working sliders, with a note saying so. (Traffic and,
  in part, horns now have producers: see the passing traffic and horns
  sections below.) A status line
  shows whether output is off, waiting for a key or tap, loading, ready or
  failed.
- **Resources.** The one permanent audio loan now also pays for WeatherSound
  and the 150 m ambience scratch. On x86-64 it is 6,889,004 B:
  `Synth::retained_bytes_bound` of 6,888,428 B (WeatherSound 710,648 B, and a
  sixth block channel) plus two 288 B `NearbyTiles`. The wasm32 value is
  `synth.invoice`. The density is a second, separate loan.
  `status().audio.ledger` gives both and their total.
- **Startup stack (R78 fix).** The `Synth` struct (52,288 B on wasm32,
  52,776 B on x86-64) is heap-owned in `audio::Paid` as `Box<Synth>`. Inline,
  it made `Audio`, and so `WebGame`, 52 KB larger even before activation
  (`Option<Paid>` is `None` then). Every `WebGame` temporary in the
  `WebGame::prepare` poll and the `future_to_promise` task poll carried it.
  The R78 WebGPU Bus startup then overran the 1 MiB Wasm stack, ending in
  `Scene::new_boxed`. The box is the `size_of::<Synth>()` term of the
  existing invoice, paid before allocation, so the loan is unchanged. Only
  the pointer, the two scratch headers and the loan stay inline. On x86-64,
  `Audio` dropped from 56,384 B to 3,616 B. The audio owner is still built
  only at activation (`audio_prepare` from the page frame path, at the stack
  base). It survives Source loads, mute, pause and GPU recovery, and is never
  rebuilt.

`--audio` with `--source-world` now also runs `observeWorld`:

- the seven loops at their qualified lengths and the density admitted;
- Ambience `Queued` on real frames with the Source clock, the Weather and
  `road` 0, and the page applying the latest targets;
- WeatherSound `Queued` on the live Weather, with the bus silent while it is
  Clear (and then rain PCM after the ordinary Settings > Game > Weather
  choice, see above);
- the ledger;
- Settings > Sound tabs, keyboard mixer steps, ANC chips and the Sound row
  writing the Source keys;
- pause suspending the context, with its time frozen, then resuming.

CPU evidence is in `.codex-attachments/world-audio` (`run.cjs web|clippy|test`).

## Browser passing traffic audio, 5 December

With the shared Traffic running, the browser now plays Source's passing cars
(audio.ts `PassingVoice`, soundmix.ts `PASSING`). The nearest four within
60 m each have a soft engine, whose note climbs through the gears, and the
whoosh of its tyres. Each is panned to its side and Doppler-shifted. Bikes
and the car you are in make no sound of their own.

- **Shared code.** `sop-web/src/traffic_audio.rs` compiles the native
  `audio/passing.rs` (nearest-four selection, slot identity, Source gears,
  levels, falloff, pan and Doppler, and the retained oscillator, noise and
  filter DSP) and `audio/wave.rs` unchanged through `#[path]`. The shared
  command slots (`audio/mixer/queue.rs`) compile `push` only off wasm32. A
  small local `mixer::Queue` wrapper forwards `push` to the shared `push_with`
  with the same words. No shared file changed.
- **Input.** Once per render frame, after the Ambience (Source `Sound.update`
  order), the host borrows `city.runtime.traffic.agents()`. Each agent's
  `vehicle()` gives the actual CityActorId, position, velocity and body.
  Nothing is copied between frames, and there is no RNG or clock. Detached
  loose cars are not in Source `SoundState.traffic`, so they are not heard.
  The listener is the car while driving, else the walker. The occupied car is
  excluded by identity (`owner.player.city_id()`, or the Original's lifetime
  key) and its velocity sets the Doppler. Ears turn with the camera only in
  an eye view, as Source `sound.right`. The browser has no aircraft, so
  `aloft` is 0 and the traffic bus stays at its mixer level.
- **Kinds.** The Source order is an electric variant, then `spec.heavy`, then
  a moto, else a car. car.ts marks truck, artic, bus, minibus, fire and
  garbage heavy; police and ambulance are not. Native `native_traffic_audio`
  refuses a whole frame on a class other than the eight ordinary ones and
  buses. The browser instead gives every Source body its kind.
- **Known or unknown.** Traffic is known only when the City exists and its
  genuine constructors have finished. An empty known list releases every
  voice. A Legacy world, a Source world without a City, or a City still in its
  initial cursor is reported as `Unavailable(...)` and submits nothing, so it
  never becomes silence-as-fact. Before the first trusted gesture the agents
  are still read and checked (`NoDevice`).
- **Output.** `foreground_audio::Synth` renders the voices on its audio clock
  as block channels 6 and 7 (now 8 channels). The page merges them into the
  Source `traffic` bus (volume, ANC shelf, crash duck). Hold freezes them with
  the clock. Mute holds submissions (`Submitted(Held)`). A Source load retires
  every voice. More than seven updates with no rendered audio defer as Held,
  so the 64 command slots never overflow.
- **Resources.** The permanent audio loan grows by the passing DSP's fixed
  heap, two block channels (8,192 B), the inline voices (inside the boxed
  `Synth`) and a 1,024-entry input scratch (49,152 B). All are paid before
  allocation, and `synth.invoice` gives the wasm32 total. The heap figure
  comes from `passing::Control::retained_bytes_bound()`. The browser no longer
  copies private layout constants. The figure has two parts:
  - The two `Arc::new` blocks, `Shared` (64 command slots and counters) and
    `Prepared`. Each is sized as std's ArcInner: two `usize` counters
    extended by `Layout::new::<T>()` and padded.
  - The four `Prepared::new` tables at their exact-size range lengths:
    4,096 wave f32, 1,745 tone and 21,981 road `Coeff` (40 B each), and
    1,025 pan pairs.

  `retained_bytes()` counts the same parts using the actual capacities. The
  existing `retained <= charge` guard runs after construction. The native
  lifecycle test asserts that retained equals the bound. With the current
  layouts the bound works out to 980,536 B on x86-64 (`Shared` 6,728,
  `Prepared` 152, 16 B of counters each). On wasm32 it is 980,456 B (`Shared`
  6,720, `Prepared` 96, 8 B counters each). These are hand figures; the code
  reads the real `size_of` values. The old hand-written 64-bit constant was
  equal on x86-64 and 80 B over on wasm32, so it was sufficient but
  duplicated. The shared noise remains the foreground's one Arc.
- **Settings > Sound.** "Traffic around you" is fed only when the last
  render-frame passing update reached the voices with the actual agents
  (`traffic_audio::fed`: any `Submitted(..)`, `Held` included). The host passes
  each frame's outcome to `Settings::set_traffic`, right after the update.
  Otherwise the row keeps its "nothing plays" note. That covers a Legacy
  world, no City, a City still in its initial cursor, no synth yet or a
  refused one, a refused snapshot, and the time before the first update.
  `settings_state().sound.traffic` reports `producer`
  (`installed`/`unavailable`), the `last` outcome and `muted`. `muted` is the
  stored Sound off or a 0 % Traffic mix; the producer stays installed. Horns
  and sirens, Trams and Car radio stay unfed. Edits, stored keys and saves
  are unchanged, because `fed` only annotates rows. The page re-reads the
  panel on each Settings interaction, as it does for the output line.
- **Status.** `status().audio.traffic` gives the outcome, source count,
  kinds, nearest distance and most cars heard. `status().audio.synth.traffic`
  gives the voice submissions, deferrals, DSP frames, peak and queue stats.
  `audioStatus().foreground.trafficBlocks/trafficPeak` show the PCM reaching
  the page.

`--audio --traffic` (with the Source profile) extends `observeWorld`. It checks
that every actual agent and nothing else is read, that it is known after the
constructors, the bike count from the actual bodies, that updates are
`Queued` and the DSP runs with no queue errors, and that heard cars reach the
traffic bus. It also checks that mute holds the update. When no car comes
within 60 m it records `silent_because_far`. The Settings > Sound checks
cover the Traffic row. Its note, `supports.fed`, and
`sound.traffic.producer` must all agree with the last outcome, and with
`--traffic` the producer must be installed. The Horns and sirens and Trams
groups must stay unfed (Horns only partly fed, see below).
Sound off must mark Traffic muted without dropping its producer.

## Browser traffic horns and bicycle bells, 5 December

A waiting driver now sounds the horn and a cyclist rings the bell in the
browser, as in Source (`Traffic.onHonk` -> `Sound.toot`).

- **Shared code.** `sop-web/src/foreground_audio/horns.rs` compiles these
  native files unchanged through `#[path]`:
  - `audio/honk.rs`: the honk transport native `consume_vehicle_honks` now
    uses (kinds, origin index, caps, stamp dedupe, receipts);
  - `audio/toot.rs`: Source toot control, 16 tails, the queue reserved before
    the clock and pitch draws, and the retained DSP;
  - its `horn.rs` `Kind`;
  - the shared lowpass `audio/oneshot/filter.rs`, moved verbatim out of
    `oneshot.rs` and re-exported, with no DSP or tuning change.

  The module sits under `foreground_audio`, so it reuses the one compiled
  `wave.rs` bank. It also reuses the existing `traffic_audio::mixer` words
  shim, which now passes `push_with` through, over the one shared queue.
- **Input, once per accepted step.** The insertion is audio-only and comes
  right after `source.traffic_step(..)` returns accepted, before the clock,
  Weather and `finish_tail`. The host borrows
  `city.runtime.traffic.{events, honk_origins, cycle_honk_origins}` before
  the next step replaces them. It stamps the step with
  `EventStamp { epoch: city.epoch, sequence: step_sequence() }`, as native
  uses the scene epoch. The listener is the accepted pose with the cached ear
  right; the occupied identity is the same `city_id` or hatch key.
  - Native's once-only phase (`receipt.updated`): the host reads the City's
    `(epoch, step_sequence())` before `traffic_step` and calls the consumer
    only if the same City's sequence advanced. An accepted call that ran no
    controller step still holds the previous step's events; it is not
    offered and counts no step or duplicate.
  - A held or retried step returns earlier and never reaches the consumer.
  - A repeated or older stamp is a duplicate: no toot, no clock read, no draw.
  - A Source load starts a new City epoch, so its steps are never duplicates.
  - There are no new actors, population, clock, event registry or gameplay
    RNG.
- **Kinds (native policy, not copied).** Buses and minibuses are Heavy. The
  eight ordinary classes are Car. A Bike rings the Source bell; a Moto has
  its own notes. Any other class (police, truck, …) is counted `unsupported`,
  with no horn invented. A honk whose origin is missing is `missing_origin`.
  A step with more than 1,024 origins, more than 2,048 events or a doubled
  slot is refused whole. Origins are keyed by full `CityActorId`, so an
  adopted parked car's Parked-pool id (slot past 1,024) is accepted.
- **Randomness and clock.** A horn's two pitch draws come from the audio
  random stream (`Audio::random`). They are drawn only after toot.rs has
  reserved its tail and queue slot. A bell draws nothing. The toot clock is
  the synth's next rendered frame (native `mix.clock_frames()`).
- **Output.** `Synth` renders the tails as block channels 8 and 9, so blocks
  now have 10 channels. The pinned layout is: engine, tyres, crash L/R,
  duck-1, weather, traffic L/R, horns L/R. The page refuses any other count
  and merges 8 and 9 into the Source `horns` bus, which has volume, master
  and compressor but no ANC shelf or duck, as Source.
- **Hold, mute and epochs.** Hold freezes the tails with the clock. Mute and
  hold make new toots `Inactive`; they are consumed once and never replayed.
  A Source load leaves admitted tails to finish, because they belong to the
  context, as native. Before the first gesture, accepted steps are consumed
  as `NoDevice`, with the same caps and no index.
- **Resources.** These come out of the existing single audio loan, paid
  before creation:
  - `toot::Control::retained_bytes_bound()`: the static heap invoice
    described in `docs/rust-traffic-audio.md`, checked against the actual
    `retained_bytes()` by a native test;
  - two more block channels (8,192 B);
  - the inline control and 16 tails, inside the boxed `Synth`'s `size_of`;
  - the 1,024-row honk origin index (`Index::bytes_bound()`,
    `1,024 * size_of::<Origin>()`).

  The existing `retained <= charge` guard still applies. No noise is added.
- **Settings > Sound.** "Horns and sirens" stays unfed as a group
  (`supports.fed[3]` is false), because the browser has no siren voice. While
  horns and bells are fed, its note says "HORNS AND BICYCLE BELLS PLAY HERE -
  NO SIRENS YET" instead of "nothing plays" (with your own horn installed it
  also names it; see the player horn section). Fed means the last accepted step
  reached the tails and the current frame's traffic is known on a synth.
  `settings_state().sound.horns` reports `producer` (`partial` or
  `unavailable`), `horns_and_bells`, `sirens: "required"`, `last` and `muted`.
- **Status.** `status().audio.horns` gives steps, outcome, stamp, receipts,
  duplicate and refused steps, and index bytes. `status().audio.synth.horns`
  gives toot submissions, DSP frames, peak, retained and bound bytes, and
  stats. `audioStatus().foreground.hornBlocks/hornPeak` show the PCM reaching
  the page.

`--audio --traffic` runs 30 accepted steps and checks:

- the steps were consumed on the synth with the paid index;
- nothing was refused, and every observed honk has one receipt;
- toot reported no queue-full or invalid packets;
- retained bytes equal the static invoice;
- rendered toots reach the horns bus.

A natural honk is not forced, so a run without one records
`silent_because_no_natural_honk`. The Settings check requires the partial
note and `producer: partial` together (now also with `player_horn`).
Sirens stay required.

Still required:

- Sirens (Source `Sound.siren`) and Trams in the browser.
- Running these checks: the combined build and the browser and device
  checks for horns are still pending with Root. Until then, device loudness,
  CPU cost per block and listening checks are also unconfirmed.

### Browser player horn and bicycle bell, 5 December

Your own horn now sounds in the browser for as long as you hold Q (controller
Y, touch Horn). On a bicycle you get one bell ring per press. This is Source
`Sound.horn` and its `Horn` graph.

- **Shared code.** `horns::Player` wraps the SAME native `audio/horn.rs`
  `Control` and retained `Dsp`. It is already compiled by `horns.rs`, so it
  reuses the one `wave.rs` bank, the one queue shim and the shared lowpass.
  There is no DSP, pitch or gain change. The traffic toots are unchanged.
- **Input.** `player_horn::State` follows native `Events::horn`. In a vehicle
  it sends `set(on && driving, kind)`; on foot it sends a release as Car. A
  per-frame rule releases a horn still held after leaving the vehicle. For
  input paths see `rust-browser-input.md`.
- **Kind.** The actual controlled body decides it, as Source `hornKind`:
  - Bike rings the bell and Moto has its own notes;
  - Source `spec.heavy` bodies (truck, artic, bus, minibus, fire, garbage)
    use the Heavy notes;
  - every other four-wheel class uses the Car notes.

  Native maps four-wheel bodies to Car because native drives only ordinary
  classes; native is unchanged.
- **Gate, hold and epochs.** A muted, held or not yet running context only
  releases (`Unchanged`/`Inactive`), as Source does. Hold freezes the DSP with
  the synth clock. A Source load resets held state, and the synth epoch
  retires the graph (native `begin_epoch`). Nothing exists before the first
  trusted gesture (`no_device`).
- **Randomness and clock.** There is no draw, so the audio random stream and
  the toots' reserve-then-draw order are untouched. The DSP renders on the
  same rendered frames.
- **Output.** The output is mono and is added equally to the existing horns
  channels 8 and 9. This matches Source's unpanned `Horn` into the same bus
  and native `Voice`, which adds the Horn first and then the toots. The layout
  stays at 10 channels.
- **Resources.** These come out of the same single audio loan, paid before
  creation:
  - `horn::Control::retained_bytes_bound()`: two Arc blocks from the actual
    types, the 4,096-entry sine table, the saw bank from its range and two
    44,100-sample bell tables. A native test checks it against
    `retained_bytes()`. It is about 552 KB on wasm32: 352,800 B of bells,
    175,644 B of saw bank, 16,384 B of sine, plus the two Arc blocks read by
    `size_of`;
  - the inline `Control`/`Dsp`, inside the boxed `Synth`'s `size_of`.

  Rendering and input never allocate.
- **Settings > Sound.** "Horns and sirens" stays unfed as a group, because
  there are still no sirens. Its note names exactly what plays:
  - "YOUR HORN AND BICYCLE BELL PLAY HERE - NO TRAFFIC HORNS OR SIRENS YET";
  - or "YOUR HORN, TRAFFIC HORNS AND BICYCLE BELLS PLAY HERE - NO SIRENS YET".

  `sound.horns.player_horn` is `installed` while the synth exists, and
  `producer` is then `partial`.
- **Status.** `status().audio.player_horn` gives ready, held, presses,
  releases, no_device, kind and last. `status().audio.synth.player_horn` gives
  calls, DSP and sounding frames, peak, retained and bound bytes, and stats.

`--audio --source-world` holds the real Q key for 0.5 s on real frames while
driving. It checks press and release edges, one `Horn.set` per edge, DSP and
page horn-bus PCM, no queue or bell overflow, and retained bytes equal to the
invoice. It also checks that a muted press is `Unchanged`. The bell is checked
only when the controlled body really is a Bike; otherwise it is recorded as
not available.

Still required: sirens and the browser tram bell. The following gameplay
adapter supplies car scare-ahead and the immediate `tick`; physical haptic
hardware and loudness/listening checks remain unconfirmed.

### Horn gameplay reaction

Native and browser hosts use the same `sop_app::road_horn` value, separate from
Audio. Every admitted press sets Source's timer to zero; input adapters retain
their existing repeat filtering. Only an accepted late Source tail, after
contacts and Population, subtracts its dt. A negative timer resets to .5 and
calls the existing Crowd scare loop at the actual car centre plus heading×8,
radius8. Walk/Rejoin/Hold people consume the same three shared Source draws in
roster order. Source has no level filter here. Held/refused prefixes do nothing;
pause, suspend, leave and new epoch release the latch. Native tram14/10 remains
its existing separate Source path.

Keyboard/touch receive the immediate tick bool; controller Y carries the same
bool in its returned input frame. The existing BrowserHaptics adapter consumes
it immediately, even when sound is muted or never activated. No haptic queue,
actor, mover, bank or GPU allocation is added. The fixed state is48B on both
targets, checked in production; browser Source admission prepays those48B from
the same Cache before constructing the host. One host state survives GPU
recovery; replacement candidates do not duplicate it. Native has no physical
haptic device adapter in this slice.

`status().horn_gameplay` reports actual epoch, held state, cadence, admitted
presses, pulses and affected people. Existing `--audio` checks the press/release
and muted cadence; the existing `--traffic` street route uses a genuinely
published pedestrian ahead of the actual controlled car to demonstrate the
muted reaction without changing its route or placing an actor. Runtime/device
acceptance remains Root-batched.

### Browser roof exposure and shelter

Snow footfall exposure and the weather/ambience shelter latch now read the
World's own prepared roofs instead of an unconditional `Missing`. The adapter
is `sop-web/src/roof.rs` (`roof`, `precipitation_top`, `roof_revision`), shared
with `audio.rs::footing`. It builds no roofs and no geometry.

- **Roof cohort.** As native `precipitation_roof`, the roof over a point is
  the highest top in the 3x3 home-tile neighbourhood
  (`sound_surface::roof_cohort`). A cell whose centre is outside the actual
  Source coverage is out of the map: absence, not missing data. An in-map
  member counts only when all of these hold:
  - it is the current resident with an admitted CPU payload (Collision or
    later);
  - its World owns that tile of this very Source map (`Arc` identity);
  - its requested Shell receipt exists for that map;
  - its World certifies its canonical roof contributors through
    `World::source_roof_readiness().is_ready()`. Ready covers the OSM, IPR,
    requested landmark and shelter contributors, and is valid even when the
    set is empty. A coarse or historical World without the certificate stays
    Missing even if it requested no Shell.

  The member's top is `World::rooftop_owned(x, y)`. The result is known
  `-Infinity` only when every in-map member is ready. A missing, stale or
  cancelled member, a top that is NaN or `+Infinity`, a Legacy view or a
  countryside map is `Missing(RoofCoverage)`.
- **Precipitation top.** Native `precipitation_top`: the ready ground, every
  upper deck and the roof cohort. Any unready or invalid part is
  `Missing(Exposure)`. Snow footing (`cover > 0.48`) takes it into the shared
  `contact_footing`, after the perch override and the Source sound receipt,
  with the native snow/clear rules. Without it the footfall is reported
  missing, never dry or open.
- **Shelter.** `refresh_shelter` feeds the shared `PassageCache::sample` with
  the Source passage receipt and this roof. The result, or its error, is the
  latch that WeatherSound and the Ambience read. An error leaves the latch
  `None`, which they report rather than treating it as open air.
- **Lifetime.** The cache key `joined` (`roof_revision`) combines the map and
  every resident tile, generation and readiness. It is a bounded 64-bit key,
  not a unique proof. Retirement, re-admission and regeneration change it
  (barring a hash collision). Every Source epoch (`Audio::begin_epoch`, on
  each save load) also resets the PassageCache, so a reused map address
  cannot carry an old scene's shelter. GPU recovery keeps CPU payloads and
  generations, so it keeps both the coverage and the latch.
- **Resources.** Every query is allocation-free over the resident cache, with
  no retained scratch and no new loan.
- **Pending and remaining.** `World::source_roof_readiness()` is World-owned
  and is merged in the same Root batch as this adapter. Until then the
  adapter does not type-check, and no stub exists. Buildings without IPR
  (the Source Shell, currently missing on Ujezd 3_0) are a real World
  dependency, so those cohorts stay Missing. Countryside maps have no browser
  roof owner. Landmark replacement roofs count only as `rooftop_owned` reports
  them. Native behaviour is unchanged. There is still no snow particle pass,
  and no device audio or snow qualification.

## Bounded browser asset transport, 4 December

FetchAssets now reads decoded response chunks and checks the existing64MiB
asset limit before allocating/copying each chunk into Rust. Growth is bounded
and amortized; this limit covers retained asset payload, not the browser's
network buffers or total Wasm memory. Completion, error and dropped requests
cancel/release their response reader; cancellation promise errors are consumed.
No data format, gameplay or native adapter changes.

Wasm strict checking passes24.52s; release/bindings pass95.21s. Actual Chrome158
with GPU disabled reads real Újezd2_1 (7,688 terrain/5,196 IPR triangles), refuses
a chunked oversized index at the payload limit and closes its network response
before the96MiB producer finishes (68,419,584B sent including browser buffering),
refuses an interrupted response and then reads the same real tile again without
page errors. Receipt: browser-asset-stream-20261204. This is asset transport
acceptance; it does not qualify wider browser gameplay, mobile or performance.

## Opt-in prepared Source world

`?world=source` selects the connected Source-ground streaming foundation while
keeping this B1 profile as default. See [ownership, resource admission and the
ordinary boundary scenario](rust-browser-source-world.md). Full native content,
Rapier and browser device qualification remain required.

### Browser retained rain and snow (pending device acceptance)

`materials=source` prepares the authentic rain/snow bank. The existing Settings >
Game > Weather chips select the one Core weather, saved with the game. Particle
phase advances only with accepted unpaused fixed steps, independently of gameplay
randomness; pause and GPU recovery retain it. Native selectors, lightning and
forecast scheduling stay local. The exact native cover implementation is now
`sop_app::precipitation_cover::State`, with the native adapter delegating to it.

Street rain/snow requires the complete actual snapped72m square, finite ground
and every deck plus the Source3x3 roof cohort. Unknown data never becomes an empty
roof. Current same-map/tile/Shell/roof-ready World owners are preferred. Up to16
CPU-only donors cover the real edge/corner union without increasing the9 render
pages or10 relief slots. These donors use the existing TileJob, consume only a
Ready World, move/copy its canonical roof tables and immutable shelter rectangles,
then drop all heavy World/IR/chunk/model owners before shrinking the SAME worker
loan. They have typed tile/input/map/source/epoch/serial identities, never normal
Cache tickets or Collision readiness. One existing job slot serves cook/required
page work first, roof donors next, optional view work last. Cancellation waits for
real acknowledgement; stale results drop before their loan. Errors settle
explicitly. A save-load resets the weather epoch; graphics recovery does not.

The cover proof compares exact current tickets and Weak World identities or
current donor keys in canonical cohort order. Unrelated streaming cannot reset
this grid. The audio provider retains its passage-latch epoch semantics and also
sees genuine donor publication/retirement. Terrain/support readiness stays strict
and separate; a roof donor cannot supply a floor or physical body.

Resource admission remains768MiB CPU /384MiB cold /512MiB World-tile GPU. The
rain/snow GPU bank is368,240B buffers (23,000 exact16B cosmetic seeds plus240B
frame/mist-layout uniform) +5,184B RGBA cover =373,424B retained, plus a conservative
373,424B standing Queue allowance, prepaid before allocation. The bank includes
the existing small shared empty/mist layout, but browser inputs explicitly request
rain/snow only; no local-volume depth/bank resource is allocated. Same-cache CPU
credit pays the actual kernel/donor metadata and the bounded seed/shader cold
phase. Each donor holds its actual `RoofProjection::retained_bytes()` loan; the
existing CPU ledger names these separately. Whole-asset donor-route retained/cold
fit is PENDING actual execution, not inferred from a table estimate. Overflow or
missing room remains an explicit hold/refusal; no cap or content is cut.

Native/WebGPU storage seed transport is unchanged where available. Zero-storage
GLES uses the SAME16B rows as instance attributes (rain prefix, snow suffix), with
identical vertex math and counts. No extra texture/sampler is added. Preparation
pops error scopes LIFO and uses `gpu_ready` for actual Queue acknowledgement;
Native wait behavior is preserved. The real installed variants extend existing
Naga/GLES checks; backend acceptance remains pending Root.

Existing ordinary route extension (Root runs, no independent corpus):

```
node scripts/rust-browser-smoke.mjs --source-world --materials --rapier --precipitation --recovery
# Repeat with --webgl2 for its separate required backend gate.
```

This selects Rain through ordinary Game weather controls, waits for real street
cover/draws, drives the existing Source boundary route, exits with E, then selects
Snow, checks Source save fields and takes Eye/TPV/top views. The existing paused
GPU recovery remains the same route's recovery gate. Source parser and Node syntax
checks pass in the lane; Native/Wasm declarations, actual source donor byte/phase
measurement, shaders, device appearance and performance are PENDING Root's batch.
Full browser mist, umbrellas, spray, native-quality weather lighting and full
content/gameplay/mobile parity remain required.
