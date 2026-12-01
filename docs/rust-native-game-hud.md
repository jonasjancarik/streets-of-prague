# Native English/Czech gameplay HUD

`native_game_hud::State::rows(Input)` is connected to the final ordinary gameplay
text branch in Main. It reads no files, clocks, preferences, Game or backend; the
host passes the already cached pause-menu `status().language` and actual facts.
It owns no gameplay, save, audio or timer state. Existing menus and stop boards
keep their existing precedence. This slice does not localize audio settings, the
start/map UI, or unimplemented gameplay.

The eight retained rows are capped at 64 Unicode scalars (within the existing
960px HUD capacity). They show activity/speed, appropriate movement controls,
interaction/pause, actual audio availability, current camera/key names, shared
clock/money/visible health, the actual save receipt and four-wheel radio state.
Walking offers Run/Jump; cars offer throttle/brake/steer/handbrake; cycles offer
pedal or throttle and brake; actual flight switches to parachute controls. Horn
is not advertised on foot, Bike uses Bell, and radio controls appear only for a
real owner. Native resource/debug enum names are not printed as player errors.

Source `cs.ts` supplies Physical/Fyzikální, camera names, Run/Běh and Jump/Skok.
The native keyboard instructions, bounded host statuses and save-receipt wording
are explicitly native translations. Existing Czech bitmap accents are reused.
The host now maps its actual actor, flight, readiness, audio, clock, money, save
and radio state into the helper. It uses the same canonical language read at
startup as the menus. No assets, fonts or renderer changes are needed. Strict
integrated native all-target Clippy passes. Actual route receipt
`1796092063899-14152` (binary `ffc07bc8…fb055`) passes the canonical Czech
preference through gameplay, pause/saved menus and process reload. Its TPV,
normal-overhead and genuine pedestrian-eye captures were reviewed: accents and
mode-specific controls fit at 960×640. The preference is still supplied by the
existing profile at this checkpoint; ordinary in-game language selection is
subsequent work. Audio settings and the wider product UI remain separate scope.

The helper's key uses fixed-size bounded area/station text and displayed numeric
buckets. Identical and display-equivalent frames reuse row storage and skip
formatting. Strings reserve four bytes per scalar at construction. Oversized
labels are capped before formatting; controls become spaces, huge numbers use
compact notation, invalid numbers/clocks show unavailable placeholders. No
per-frame I/O, unbounded source-string comparison or resource reconstruction is
introduced. These are CPU allocation/work properties, not FPS claims.

## Host adapter

Add one `State` field and pass the existing final-branch facts:

```rust,ignore
let rows = self.game_hud.rows(native_game_hud::Input {
    lang: self.pause_menu.status().language,
    area: &mvp.world.index.area,
    phase, actor,
    flight: g.walker.flight.map(|f| f.open),
    speed_kmh: g.car.speed() * 3.6,
    enter_vehicle: self.options.cycles,
    jobs_available: false, // Host supplies true only for its actual ready J consumer.
    streaming: self.streaming.is_some(),
    view: g.view, audio,
    day: clock.day() as u8,
    hour: clock.hour() as u8,
    minute: clock.minute() as u8,
    rounded_money: progress_hud.rounded_money,
    hp: progress_hud.health_visible.then_some(progress_hud.hp),
    save: native_game_hud::Save::from_message(&self.saves.message),
    radio,
});
gpu.renderer.hud(rows, gpu.config.width, gpu.config.height);
```

`phase` follows the current priority: actual streaming-not-ready → Loading,
pending recovery → Hospital, Game.paused → Paused, wasted timer positive → Wasted,
otherwise Active. `actor` is Foot when not driving, otherwise actual Bike/Moto
logical type or Car for four wheels. No new movement/readiness queries are needed.
`audio` describes the existing real output/intent (Ready, Muted, Loading,
AwaitingGesture, Unavailable), without starting a context. `radio` maps actual live
native gate/failed station/station ID/loading-static/off. Missing owner is
Unavailable{can_tune:false}; a native-gated existing owner has can_tune:true.
Foot/cycle radio rows remain empty. No station/default is invented.

`jobs_available` is an explicit host fact and part of the retained text cache key.
When true, the existing save row appends `J JOBS` (English) or `J ZAKÁZKY`
(Czech), preserving every existing save/control key and all other rows. False
preserves the base HUD exactly. The host must derive readiness from its actual
classic Courier/Taxi consumer; this text helper does not infer a job from an
actor, start a mission or advertise unavailable families. Eight rows, 64 scalar
columns and the existing physical row advance are unchanged. Focused checks
cover all save states/languages, both readiness transitions, cache reuse, exact
unavailable-row preservation and zero allocations on the dirty hint update.

The exact current `saves.message` mapping is F5 SAVE → Ready; SAVING OFF →
Disabled; RESUMED plus F5 SAVE → Resumed; SAVING... → Saving; SAVED plus F5 SAVE
AGAIN → Saved; SAVE FAILED plus F5 RETRY → Failed. The actual three-space strings
are matched in `Save::from_message`; unknown text shows an explicit unavailable
status and never leaks raw errors/paths.

Focused CPU checks cover actor-appropriate prompts, Czech glyph/row fit, actual
save-message mapping, source labels and unchanged/display-equivalent frame zero
allocation. No native device, GPU or broad audio suite is run for this slice.
