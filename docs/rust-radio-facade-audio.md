# Opt-in controlled radio facade

This connects the qualified radio controller/DSP to the actual native Voice at
an explicitly controlled decoded-PCM boundary. Native main, settings and storage
wiring are unchanged. Ordinary Sound constructors still have no radio owner or
reader, and native radio intent still reports RadioUnavailable. There are no
station requests, decoder dependencies, fake stations or live playback claims.

Root integrated validation passes all 17 focused radio tests and strict native
Clippy. The release build's unchanged default Sound path also passes the actual
output/hold/mute/resume/footfall/horn smoke in
`docs/evidence/rust-stage8/audio-clock/1796039701129-22008`, with an exclusive
device lock and the child's confirmed API port. This validates the constructor
refactor's existing native path; the opt-in controlled endpoint has CPU Voice
evidence and does not acquire an actual live radio/device acceptance claim.

## API and ownership

`Sound::open_with_radio(clips, volumes, anc, on, factory)` returns Sound and a
separate RadioOwner. Its one-shot synchronous factory receives
RadioConstruction at the source point after Weather and before Sirens.
`construction.prepare(preferences, store, listener_id, hidden, endpoint)` uses
the existing shared RadioPreferences, Storage and canonical radio-intent reader.
It preflights native initialization/listener capacity, reads actual saved intent,
constructs/selects the controller, registers the source listener, applies initial
streaming eligibility and installs later onFail effect dispatch in source order.
There is no write on construction or attachment. The factory must return that
attachment immediately; failing or reentering after delivered registration is a
provider contract violation, not a fictitious transactional rollback.

ControlledRadioEndpoint requires an explicit Send DecodedMedia reader and the
actual retained immutable PCM owner. There is no default/always-unavailable
reader. Its checked 1..16 MiB PCM-byte declaration is a caller-attested provider
invariant, not introspection of arbitrary reader memory. Providers must account
for their real bank and obey nonallocating/nonblocking peek/consume. This API
exposes only ControlledPcm: readiness says controlled_pcm=true,
live_transport=false and live_decoder=false. It says nothing about a particular
station Playing. Individual missing/invalid PCM still follows the DSP's explicit
no-consume status and never fabricates a media event.

RadioOwner contains the source Controller and non-Send/non-Sync numeric Control.
PreparedRadioAction retains the non-Send Lease. Neither enters Sound, Voice,
worker results or callback closures. Sound holds only a Send flags/context link
that cannot publish queue commands, plus the retained PCM owner. Voice owns the
optional Send DSP/reader, routes it only to the existing Radio bus and preserves
all existing voice routes. The callback is assembled before sink.mixer().add.
`_sink` remains Sound's first field, Some for every successful public open;
None exists only in private unpublished preparation used by CPU tests. The
retained owner outlives actual sink shutdown. Ordinary context destruction is
separate from steady callback work.

`owner.prepare(command, &mut sound, &mut host_effects)` reserves complete native
and host effects and returns a domain/revision-bound PreparedRadioAction.
`commit` consumes it; `apply` composes those steps. A context wrapper replaces
host clock/RNG methods with fresh actual Sound clock reads and the same mutable
Sound RNG used by other sound events. Source car, storage, paused/media and
failure effects remain synchronous host operations. No separate radio RNG or
captured per-action timestamp is introduced. A test advances the actual Voice
between Open and StaticStart within one action and observes the second clock
read at 128 rather than zero. Wrong-context preparation refuses before effects;
foreign/stale commit remains a contract violation.

PolicyEffects must prepare every registered RadioOwner's PolicyChanged action
BEFORE preferences memory/storage mutations, then commit those exact actions in
registration order. The facade test fills the native queue, proves zero policy
or storage mutation on refusal, then proves a caught storage write failure still
delivers the already prepared listener. It does not call a potentially-Full
apply after an external write.

Sound state synchronization changes only the radio callback's running flag.
Hold freezes its queue/filter/envelope/PCM time; master mute advances it. Scene
epochs preserve the context, owner, queued targets, loading static and tails.
Host source commands remain distinct: hold(true) submits SetStreaming(false)
before suspending; source radio-volume, visibility, toggle and update calls
retain their own ordering/conditions. This checkpoint does not implement those
native callers or claim atomicity between the radio and mixer queues.

## Source constructor stream

Only the opt-in path generates the shared 88,200-frame source noise from the same
Sound RNG before clack. Foreground::new_with_noise retains that actual Arc and
prepares the existing tables without another draw. Its existing seeded
constructor remains unchanged. For the 44.1 kHz reference profile the source
sequence is noise 88,200 draws -> clack 6,615 -> Tyres zero draws -> Weather
799,200 -> Radio one draw iff saved on (including all-blocked) -> three Siren
phase draws -> Passing/Rotors zero. The source radio-intent read occurs after
Weather; its listener registers after selection. Initial SetStreaming uses
on && !hidden && radio_volume>0, independently of quiet/running.

The tests pin the entire resulting Sound RNG state, selected station, source
noise samples, one canonical intent read and exact listener count for saved-on,
saved-off, all-blocked, initially hidden and sound-off construction. A separate
test compares both foreground preparation entry points sample-for-sample across
Petrol, Diesel, Electric and Moto, rejects invalid shared noise, and pins the old
default constructor's original RNG state. This qualifies the given injected
source stream, not V8's RNG algorithm, the game's global SessionRandom stream,
asynchronous asset-completion ordering or hardware-time startup.

The [shared context-clock correction](rust-audio-context-clock.md) is a separate
prerequisite commit: publishing at poll start was 128 frames behind at an exact
boundary and appeared to catch up on hold. Moving the same single atomic store
to completed-quantum publication fixes actual Voice scheduling without a facade
offset. Queue polling and per-quantum atomic work are unchanged.

## Actual caller prerequisites

There is deliberately no Game/MVP radio adapter. Source Sound.update first sets
streaming to running && on && !hidden && !quiet && radio_volume>0. Its early
non-running/off path then updates false/null. Otherwise its actual quiet/master
and engine updates precede radio Update: want is occupied car && !car.two &&
!quiet. Radio volume zero/hidden change streaming, not that want expression.

Later main/HUD calls Warm using actual frame dt, after Sound.update. Near means
not in a car/helicopter/tram ride, plus complete source carsNear(walker,25)
coverage containing some !two && !burnt car with exact geometry gap<20.
Near-linger independently tests the retained actual car's gap<30. Source
carsNear combines moving and resting indexes and deduplicates real car identity.
The existing shared interaction::Vehicle::gap already implements the source
geometry arithmetic; a single MVP car is not full candidate coverage.

Admission therefore still needs actual nonrecycled car lifetimes, synchronous
optional per-car remembered radio fields, two/burnt/geometry, complete candidates,
actual walker/helicopter/tram/metro state, linger lookup, visibility/context/on/
volume and qualified host media/storage ownership. These remain unavailable
rather than inferred from absent fields. Real bounded decoder rings, codecs,
HTTP/ICY/redirect/playlist/HLS handling and generation-bound genuine media
Playing/error observations remain separate gates. Current settings intent uses
its existing backend-absent semantics; integrating a real owner must preserve the
different source live-controller store/getter behavior and complete reservations.

## Bounds and evidence

The previous DSP bounds remain two streams, eight static/tail slots, queue four
batches x 48 operations and 96 retained automation targets. Endpoint PCM is an
additional explicit provider allocation. On x64, RadioOwner is 448 bytes,
PreparedRadioAction<()> 3,176 and callback wrapper 8,040 (DSP 8,024 plus boxed
reader pointer). Whole Sound is 17,936 bytes and Voice 54,744 on this build;
those totals include their existing other producers and are not radio-only
increments. The test bank is 705,600 actual PCM bytes; its 64-record atomic test
media history is fixture infrastructure, not a native stream-ring implementation.
Noise remains the one shared 352,800-byte context bank. Reader/retained Arc
ownership is unchanged through 1,024 action/callback/epoch/hold cycles with zero
heap allocations/deallocations; dropping the separate owner and callback still
leaves Sound's actual PCM owner alive through context shutdown.

`scripts/rust-reference-radio-facade-audio.mjs` extracts actual source classes and
constructor recipes, injects the same global SplitMix stream, and runs 12
GPU-disabled Chrome 158.0.8127.89 OfflineAudioContext graphs with blocked routes.
Controlled PCM replaces only the media-element node boundary. Constructor states,
reads, event frames, source hashes and sparse PCM are committed in
`rust/tests/fixtures/radio-facade-audio.json`; full PCM is local. Set
SOP_RADIO_FACADE_PROBE_DIR when testing to export native actual-Voice samples;
`scripts/rust-radio-facade-audio-levels.mjs` compares full stereo data.

All 12 pass unchanged .3 LU/.995 correlation/.03 normalized/.03 sample gates.
Worst absolute loudness delta is .000006764 LU, maximum sample error .00000299376,
normalized error .000029239 and minimum correlation .9999999995756. Seven facade
tests additionally prove source constructor/control order, fresh clock reads,
full reservation before policy writes, storage faults, domain/Send invariants,
shared-noise/default compatibility and callback heap/ownership. No gains or
acceptance thresholds were changed. These CPU comparisons do not establish
audibility, live native stations, device liveness/interruption recovery or game
performance.

All 45 app tests and 132 native CPU tests pass, including the existing local
HTTP test with loopback permission. Strict all-target app/native Clippy,
rustfmt and oracle syntax checks pass with locked offline Rust dependencies.
Radio tests now use the actual private `audio::radio` module; the earlier
rotor-test-only include is removed rather than compiling duplicate graphs.
No Cargo manifests, lockfile, product TS, native main/settings/storage files or
audio notices were changed.
