# Native audio preference binding

`rust/crates/sop-native/src/native_audio_preferences.rs` binds the existing
`sop_app::persistence::preferences::Preferences` to actual `audio::Sound`
parameters. It does not open a device, create a context, run a game, select a
camera, or provide a radio stream. The integration owner wires the host controls.
Physical remains the only handling mode; this adapter never writes handling or
camera preferences.

## Host contract

1. Call `Session::load(options.save_dir.as_deref(), options.mute, LoadContext)`
   once. `None` performs no filesystem operations. Only the explicit `--save-dir`
   root is opened. The same `FileStorage` logical keys are used: `sound`, `mix`,
   `anc`, `radio`; there is no second preference schema or directory. Each file
   read is bounded to 64 KiB. Existing shared parser limits also apply.
2. Initialize `SourceContextClock::new(session.audio().on)`: the persisted intent
   and CLI forced mute are separate. `can_create_context()` is false under
   `--mute`; do not construct a Sound in that case. Loading still reads the true
   sound, nine volumes, ANC, and radio intent. Neither load nor attach writes
   default values or changes another preference.
3. On a real context-creation event, retain `let used = session.initial_mix()`;
   pass exactly `used.volumes`, `used.anc`, `used.effective_on` to
   `Sound::open_with_mix`, then `session.attach(&sound, used)`. The caller attests
   that these are the values actually used for this Sound. A stale configuration
   rejects; matching attachment issues **no parameter automation**. `attached()`
   reports binding status. `detach()` precedes destruction/replacement of that
   context. This module does not pretend to observe backend creation success.
4. Call `apply(PreferenceEdit, &mut clock, Option<&Sound>)` or idempotent
   `set_sound(bool, ...)` on real supported user commands. Source ordering is
   memory edit, independent storage attempt, actual parameter submission.
   `Receipt.persistence` and `Receipt.runtime` are separate outcomes: a failed
   write still submits the real effect, and a full mixer queue remains visible.
   Before a context is attached, edits only configure the next constructor.
5. After a toggle receipt, handle its `context` request **after** master
   publication. Observe the actual context outcome. If `host_sync_required`,
   call `Sound::sync_source_state(actual_gate, existing_quiet)` before any later
   event producer. Construct `actual_gate.on` from the retained intent and CLI
   override, `running` from actual context state, and `playing` from actual play
   state. This synchronizes all producers and the shared software clock, holds
   the clock before producer changes and resumes it afterwards. It preserves
   quiet and issues no master/quiet commands. Do not substitute ordinary
   `Sound::set_state` here: that represents a real source `Sound.update` and
   includes its separate quiet automation. A later real update still runs it.

`Sound::set_source_on` submits one bounded numeric command, master .8/0 with
source tau .05. The callback never writes authoritative host ON flags. Master
targets are owned exclusively by ordered commands 7/8/11: deriving automation
again from ON/QUIET flags could replay a failed command or undo a later toggle.
An immediate flag sync never retries a Full submission. A rejected toggle keeps
the source in-memory and storage intent, reports Full, and suppresses its resume
request. The previous actual parameter remains until a separately admitted real
operation changes it. There is no hidden retry. Context hold freezes existing
DSP/envelopes; sound-off on a running context advances retained DSP under master
mute. Game pause, source playing, source on, and actual context running remain
distinct. The module never claims a queued parameter has already been heard.

All nine source buses bind explicitly. SetVolume and SetAnc preserve repeated
setter calls, source clamps and storage behavior; ANC uses the existing shared
source mixer, not an approximate scalar. Canonical preference values retain f64;
the existing native `MixVolumes` boundary admits f32 parameter values. Native
control commands require finite volume inputs before any mutation/write. This is
an explicit control boundary: source programmatic NaN/Infinity setter inputs are
wider than the real finite slider inputs. Source malformed/overflow persisted
loads continue through the existing tested shared parser without a new parser.

Radio controls retain the source **no-backend** write-then-read getter behavior
and return `RadioUnavailable`. A storage failure can leave the previous radio
intent or the source getter's on-by-default fallback. No streaming capability,
station, or playback is fabricated. Other PreferenceEdit variants reject before
mutation or storage. `set_sound` also rejects a divergent clock-intent mirror.

## CPU evidence and boundaries

`scripts/rust-reference-native-audio-preferences.mjs` extracts the actual
audio.ts constructor preference prefix, setters, level/resume methods and
radio.ts no-backend helpers. Inert storage/AudioParam/context spies export five
cases and 85 finite commands in `rust/tests/fixtures/native-audio-preferences.json`.
They cover running, suspended, absent and imported contexts, independent storage
faults, all nine buses, repeated ANC setters, master-before-resume ordering and
radio intent. There is no browser, device or playback in this oracle.

Binding tests also consume all 59 original actual-source initial-load cases in
`preferences-hud.json`. Mixer tests check source parameter targets and time
constants against the new spy fixture, rapid toggles followed by newer host
flags, Full followed by immediate synchronization and later ordinary update,
held clock behavior, quiet preservation, and 1,024 toggle/sync callback cycles
with zero allocation/deallocation. Existing complete source PCM and lifecycle
tests are run alongside these changes; no gain or native performance claim is
made by this preference slice.

Validation: all 76 selected audio/lifecycle tests and strict all-target native
Clippy pass. Fresh native full-PCM exports also pass all ten existing comparator
commands: 134 graphs across the shared mixer, foreground, reflections/lifecycle,
horn, siren, weather, passing, ambience loops and crash callback. Existing
agreement gates are unchanged, including the explicitly documented late crash
case and unqualified generic stereo footfall-reflection inputs. References are
the retained actual-source PCM; this run starts no browser or device.

Real `FileStorage` tests use isolated local evidence directories. They check the
canonical hex filenames, byte-identical read/attach behavior, unrelated camera
and handling retention, oversize/invalid-UTF8 independent fallbacks, blocked
individual keys, unavailable roots, radio readback and continued parameter
submission after storage failure. Diagnostics are bounded strings and exposed
separately; no automatic migration/default write is performed. Storage and
settings commands run on the host control path, never the audio callback.

## Native host integration

The normal native host now loads this session once, using the existing opt-in
`--save-dir` profile. No default profile is opened or written. The actual Sound
constructor receives the loaded mix, ANC and effective on value; attachment
checks that same configuration without automation replay. Source clock intent
is loaded independently from the permanent `--mute` output override.

The normal M key and existing `audio` command use the same stored sound toggle.
Typed `audio_volume {bus,value}`, `audio_anc {on}` and `audio_radio {on}` commands
bind the supported source preferences. All nine source bus names are accepted.
Radio retains intent and reports RadioUnavailable; no radio backend is invented.
Context observations and toggle completion synchronize flags without master/quiet
replay; later ordinary source updates remain distinct automation operations.
Status reports stored intent, effective output, attachment, independent storage
diagnostics and the last persistence/runtime/context receipt. Reads create no
preference writes, and unrelated camera/handling keys are retained unchanged.

`node scripts/rust-audio-preferences-smoke.mjs` passed four sequential actual
native sessions with isolated profiles: stored-off configuration, edits/reload,
forced mute without context creation, and a non-directory profile failure whose
runtime parameter still queued. The failed-profile probe deliberately terminates
its own process after observations, because it cannot complete a final save;
the other sessions use ordinary shutdown. All 86 native tests pass, with the HTTP
adapter's loopback test requiring the usual socket permission. Full menus,
localized settings UI, radio, OS interruption and product release gates remain.
