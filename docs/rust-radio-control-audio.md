# Source radio preferences and controller checkpoint

This adds shared station preferences and the synchronous source Radio state
machine. It does not add a native media transport, decoder, speaker/static DSP,
Sound/Voice hook, car field, UI control or native main caller. Existing native
radio intent remains supported as before and still reports RadioUnavailable.
Station metadata/request state never means a station is decoded or playing.

The subsequent private decoded-PCM speaker/static checkpoint is documented in
[rust-radio-dsp-audio.md](rust-radio-dsp-audio.md); its live admission remains gated.

## Shared preferences

`persistence::radio_preferences::RadioPreferences` reads only source key
`radio-preferences`, using the existing lossless raw JSON/UTF16 helpers. Source
storage/JSON exceptions take the source defaults; explicit resource refusals
never default an oversized exclusion list to allowed stations. Non-string
blocked items are filtered, duplicate/escaped keys use source last-wins
semantics, and blocked strings retain order, duplicates, unknown IDs and lone
surrogates. `Change::Allowed` supports ordinary Rust strings;
`Change::AllowedUnits` also edits arbitrary JS UTF16 IDs without replacement.
Encoding uses ordinary JSON, including standard lone-surrogate escapes.

The caps are 64KiB raw and serialized policy, depth 256, 4,096 members per
container, 4,096 blocked strings, 4,096 UTF16 units per string, and eight
registration-ordered listener IDs. Opaque strings/containers are bounded too.
Loading does not write. Edits construct and bound a candidate before any source
memory/storage/listener effects, reserve every registered listener's declared
worst-case work, then perform source memory -> caught store -> synchronous
notifications. Storage failure does not revert memory or skip listeners.
Registration mutation, reentrancy and throwing listeners are outside admission.

Canonical `radio` intent stays in the existing preferences module through
`save_radio_intent` and `radio_intent`. Backend-absent edits retain the same
caught write followed by the same caught/default-on reread. A constructed Radio
has different source semantics: its getter reports whether a station is tuned,
while saved intent can remain on when every station is blocked. Native runtime
consumers are unchanged in this checkpoint.

## Controller/effects contract

`sound::radio::Controller` owns policy, tuned station, want/streaming/warm/away,
current owner metadata, one linger record, at most two ordered stream tokens and
one active loading-static handle. Caller-owned actual car lifetimes and optional
remembered station fields are supplied explicitly. Owner-write effects are
synchronous; no Car/Game serialization or new car defaults are introduced.
Actual warm-near and near-linger booleans must come from qualified world queries.

`Controller::prepare(command, effects)` reserves a complete action, returning a
non-clone private `PreparedAction`. `commit(prepared, effects)` delivers its
source effects synchronously and returns a receipt without another capacity
check. `apply` is their convenience composition. Preference listeners must be
prepared by the outer PolicyEffects reservation BEFORE the preference write,
then consume their prepared actions during registration-order notification.
Calling a new potentially-Full apply after that write is not the contract.

Each action reserves at most 48 logical effects, two owner writes, two saved
intent writes, two closes, one open, one static start/stop, three clock reads and
two RNG draws. Source paused observations and conditional saved-intent reads are
infallible after reservation. Permits own the complete future native capacity;
they are not promises to retry a partial effect later. The external native
transport/DSP reservation adapter is not implemented here.

Private-field UnitRandom and ContextFrame types admit valid source RNG and
sample clocks. The clock provider must remain ordered within its context. A
backwards/throwing/reentrant provider or stale/foreign commit is a contract
violation, not a fabricated resource receipt or rollback after delivered writes.
Controller and tokens carry a checked nonrecycled constructor-only context ID;
prepared actions also bind revision. Old media from another context cannot
alias a new station/open generation. Source playing/error events are accepted
only for the current actual stream token and tuned station. Error preserves the
station and stream, ends loading static and delivers source failure only when
want is true; there is no automatic fallback station.
Bare play-promise rejection remains source-ignored; it does not fabricate a
media error event or failure notification.

The source controls preserve equal-chance no-repeat selection versus independent
audience weighting, the constructor draw even with all stations excluded,
duplicate saved-intent writes, per-car remembered stations, strict >20s warm and
>60s linger expiration, output/gain target order and close/open/play ordering.
Source currentTime is read at each actual sync/static operation. Streaming and
want remain separate: source Sound orders streaming eligibility before its early
running/on guard and supplies false want on that path. The pure controller has
no Game.paused/Playing inference or implicit world query.

Native x64 fixed sizes are controller 216 bytes, PreparedAction with the test
u16 permit 56, Effect 48, Budget 10 and Policy 11. Actual permit/policy storage is
additional and explicitly bounded by its adapter/text caps. Hot update/warm
operations contain no collection growth, media/PCM ownership or callbacks that
allocate on the controller's behalf. Policy load/edit is separate cold work
with bounded raw strings/UTF16 vectors and a fixed 256-level iterative shape
scanner; no recursive Value tree or drop is used.

## Actual source evidence and remaining gates

`rust-source-radio-audio.mjs` extracts actual radio.ts/radio-preferences.ts into
isolated scopes with injected storage/media. `rust-reference-radio-control-audio.mjs`
records 73 source actions, eight constructors, 1,725 selector decisions, 14
malformed/duplicate/overflow/UTF16 preference loads and four UTF16 ID edits.
Full low-level traces remain alongside collapsed logical controller effects.
Tests compare every logical clock/RNG/store/owner/media/static/listener operation
and state snapshot. Mock AudioParam values use immediate f32 scalars; they are
explicitly not a proof of real cancellation curves or audible DSP.

Resource tests cover complete refusal before external writes, opaque/deep/text
bounds, all listeners reserved before store, caught store failures still
notifying, stale/foreign reservations and old-context media events. A deliberately
invalid backwards provider demonstrates that an already delivered store is not
rolled back. A separate 1,024-cycle source warm/update/streaming allocator audit
reports zero heap allocation/deallocation with a fixed infallible effects sink.
Existing `node scripts/check-radio.mjs` also passes without network/playback.

No station URL is requested or advertised as available. Current source URLs are
MP3, while the native decoder features currently enable WAV/MP4; MP3 remains a
separate prerequisite and qualification gate. Real HTTP/redirect/ICY/playlist/
HLS/media behavior, codec/rate/channel support, bounded stream rings and genuine
Playing/failure observations require a real transport/decoder owner. Controlled
PCM at the media-element boundary can qualify the later speaker/static graph,
not those network or decoder behaviors. Native actor radio fields, actual warm
queries, global constructor RNG insertion, Sound/Voice/settings integration and
live station acceptance remain gated. No device, GPU or performance run occurs.

Validation: all 45 app tests (including ten new radio/controller/resource tests)
and all nine native audio-preference regressions pass. Strict all-target Clippy
for sop-app and sop-native passes with warnings denied and pinned offline
dependencies. No manifest, lockfile, product TS or native runtime file changes.
