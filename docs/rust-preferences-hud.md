# Preferences and HUD boundary

This slice prepares source-backed preference data, edits and HUD numbers.
It adds no native settings dialog, sound backend control or rendering widget.
The integration owner must bind only commands whose actual runtime effect is
available, and keep unsupported imported choices visible as intent rather than
claiming they were applied.

## Stored source inventory

| Source | Persistent keys / fields | This slice |
| --- | --- | --- |
| `src/i18n.ts` | `lang` | English/Czech selection and writes |
| `src/streetView.ts` | `playerView`; `firstPersonOptions` with fov, sensitivity, motion, vrShortView; old embedded handling; `carHandling` and `.overhead`, `.first`, `.third`, `.vr` | Typed import/edit, Physical-only override, optional explicit handling migration |
| `src/audio.ts` | `sound`, `mix` (engine, tyres, traffic, horns, trams, city, weather, radio, bangs), `anc` | Data/preferences only, no audio-device operations |
| `src/radio.ts`, `src/radio-preferences.ts` | `radio`; `radio-preferences` blocked IDs and random/audience distribution | Radio on/off preference only; stations/distribution deferred |
| `src/settings.ts` | `settingsTab`: game/display/controls/sound/more | Import/edit selection data |
| `src/graphics.ts`, `src/textureQuality.ts` | `graphics`, `graphicsCustom`, `water`, `reflections` | Audit only; native renderer controls deferred |
| Other presentation/input modules | `character`, `difficulty`, `haptics`, `minimap`, `motionBlur`, `crashSlowMo`, `pistol`, `touchDrive`, `tunnelView`, `telemetry`, `help-folded` | Audit only; keys remain untouched |
| Developer/notices/startup | `dev-tab`, `dev-mist`, `dev-driving-2`, `dev-picture`, old `dev-motion-blur`, `beta-note`, `test-version-notes`, `slow-hint`, `loadTimes` | Outside this preference slice |

Session-only `graphics-retry` and `reloaded-for-update` are startup recovery state,
not preferences migrated here. `save:*` keys retain the separate source SaveData
and storage adapters. No new native replacement preference document is invented.

## Shared preference contract

`sop-app::persistence::preferences::Preferences::load(Storage, LoadContext)` reads
the source keys. Language uses query, then stored value, then injected host
language, with nullish precedence: empty/invalid explicit values select English
rather than falling through. `setLang`'s same-language no-op is preserved as
`PersistenceOutcome::NotNeeded`; no write or language notification is needed.

Source view priority is presence of vr, then tps, then fps, then a recognized
stored view, else overhead. `ViewOrigin` records query/stored/default/edit
provenance. Source writes an explicit `overhead` selection even though its reader
returns the same value by fallback; provenance retains that stored intent. The
host can keep native TPV as its default when there is no explicit valid choice.
First maps to core Eye; VR remains an imported intent with no current native
mapping. This does not claim native VR readiness.

First-person FOV and sensitivity use source finite checks, half-up rounding and
45–80 / 25–200 clamps. Motion and short-view settings retain source values. They
are preferences awaiting actual camera consumers, not functioning new controls.

Sound, mix and ANC reads retain independent source catch/default behavior. Mixer
values clamp to 0–2; valid JSON overflow numbers clamp like JavaScript infinities.
Unknown opaque JSON strings do not prevent reading known fields. Radio defaults
on unless storage contains `off`. Tab defaults to game on invalid/missing data.

`PreferenceEdit` mutates preference state before attempting storage, and returns
Stored/Failed/NotNeeded. There is no native runtime-effect acknowledgement.
Language/first-person/view/sound/ANC/tab changes survive failed persistence,
matching their source state. With no Radio backend, the source radio setter only
writes storage and its getter reads again; radio edits therefore report the
persisted/default-on result, including read/write failures. No source DOM or audio
callbacks run here; the integration owner owns those consumers and ordering.

Handling has exactly one typed value, Physical. No Classic/Advanced enum,
selection command or UI is ported. This intentionally overrides the source's
legacy per-view/default handling by user requirement. Loads never rewrite keys.
Optional `migrate_handling` explicitly attempts all five source handling keys with
`physical`, returning independent outcomes; partial failures cannot change the
runtime policy. Legacy embedded first-person handling is ignored, as source does,
and omitted when those options are explicitly written.

Preference import is bounded to 64 KiB per value, 64 JSON container levels and
1024 object members. Failed/over-budget reads use source-style defaults. These
are native resource policies, not claims of unlimited JSON.parse equivalence.
Typed known JSON fields can be read beside opaque lone-surrogate extensions;
native scalar storage strings still use the UTF-8 Storage boundary.

## HUD sampling contract

`sop-app::hud::sample_hud(&mut Wallet, &Health, &Clock)` computes source numeric
facts without allocations or strings: rounded money, paid/got values and timer
visibility, health ceil/bar/low flags, quantized hurt opacity, and ticket validity
amount/unit. At 5400 seconds the source changes from minutes to hours; its ceil
there displays two hours, and this source behavior is retained.

The source HUD calls `wallet.ticketLeft`, so sampling can expire a ticket.
`ticket_expired` returns that owned transition once. The integration owner records
`TicketCapture::Expired` for the lossless save adapter rather than overwriting
ticket metadata on every frame. Unchanged tickets retain their authoritative raw
extras. Sampling itself performs no save or storage write.

## Evidence and remaining release gates

`node scripts/rust-reference-preferences-hud.mjs` executes actual source preference
initializers/setters and the audio constructor's preference prefix, excluding
browser listeners and device work. It runs actual main HUD variable/show blocks,
with source money rounding and a recording translation/HTML boundary. This is
numeric evidence; it does not test Intl currency or localized text layout.
Source SHA-256 hashes record provenance.

Four CPU tests cover 59 preference cases, 28 successful/failed edits and 56 HUD
observations, including read faults, same-language no-op, partial write failures,
finite option validation, JSON overflow/opaque fields and ticket expiry. Separate
checks cover explicit handling migration and view provenance/capability mapping.

Native `sop-render/src/hud.rs` currently uses a small bitmap glyph table; unsupported
characters become blank. Czech diacritics, currency `Kč`, grouping punctuation,
percent/star symbols, source translations/plurals, accessible labels and real
font/layout coverage remain unqualified. The optional egui text probe is not a
default settings/save UI consumer. Avatar-name preferences also need the actual
formed-avatar picker/renderer connection. These gaps must not be represented as
working language, sound, graphics, VR or avatar settings controls.

Native settings input/focus/pause behavior, actual effects and persistence across
restart, save/load/delete flows, localized font rendering and normal gameplay
scenarios remain integration/release gates. No GPU or performance claim is made.
