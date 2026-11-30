# Source passing-traffic sound

`Sound::passing(PassingFrame)` consumes a complete snapshot from the actual traffic
owner. It creates no traffic, routes, cars, sightings or collision/boarding events.
Unavailable/incomplete data means no call; a genuinely complete empty list releases
the old voices. Visibility is not a selection filter. Physical remains the only
gameplay handling mode; audio traits do not admit additional vehicle gameplay.

```rust,ignore
PassingFrame {
    sources: actual_cars, // &[PassingInput { key, x, y, vx, vy, traits }]
    listener: PassingListener {
        x, y, // actual source listener actor, not displaced camera eye
        occupied, // Option<PassingOccupied { key, vx, vy }>
        right, // actual view EarRight{x,z}, or None for overhead
    },
}
```

Keys represent actual car lifetimes including generation, with zero valid.
Repeated entries represent the same live Car and its same payload. `PassingTraits`
requires actual `electric_variant`, `heavy` and `two: None/Bike/Moto` observations.
The electric flag means exactly `car.variant?.id === 'electric'`, not a guessed
car type or renderer model. Source selection excludes the occupied identity and
all `spec.two === 'bike'` cars before classification. Then electric variant wins
over heavy, heavy over moto, otherwise car. No caller-supplied duplicate speed:
the qualified source `distance(vx,vy)` arithmetic derives actual Car.speed.

The finite native input contract bounds complete snapshots to 1024 cars. Nearest
four use strict distance <60 m and stable input-order ties. The same voice follows
a key while heard, release happens first, then first-free/reused assignment. A
fresh key immediately sets oscillator and filter frequencies; gains fade in with
.3 s targets and pan .1 s. Continuing keys use .06 s frequency and .1 s gain targets;
release is .3 s. Duplicate rows preserve ordered setValue-then-setTarget behavior,
which would be lost by keeping only a slot's final targets. Kind changes on the
same actual car take effect each update, as in source.

Each retained voice has the actual normalized PeriodicWave harmonics [0,1,.3,.1]
through LP300 Q.7, plus the same shared two-second noise at .8+i*.11 with initial
i*.37 s offsets through HP60 and road LP400 Q.5. Exact source gear-band notes,
engine/whoosh levels, 8 m falloff, 60 m fade, distance dulling, Doppler with ±40 m/s
toward clamp, view pan and AudioParam targets are retained. These are procedural
source recipes, with no recording substitution or new randomized events.

Raw stereo output joins Traffic before the existing shared ANC/duck/master/
compressor. `Sound::traffic_environment(aloft)` is a separate ordered mixer command:
the source active update retargets Traffic to current `level('traffic')` times
`1-.9*aloft`, with .5 s target, before passing selection. It uses actual retained
volumes/ANC at command application. Interleaved volume or ANC operations can then
overwrite that target with their source .05/.4 s targets, until the next source
update retargets it. Scaling individual voices would break that shared bus behavior.
Actual normalized finite aloft is required; no helicopter owner is inferred.

Both submissions report their own Queued/Held/rejection outcomes; they are separate
source operations and have no cross-queue atomicity claim. Environment Full must be
handled explicitly by the caller. Passing stages at most eight ordered operations
and one commit in its bounded 64-packet queue. An incomplete/full submission applies
no partial snapshot and leaves the old control and audible state intact; the next
complete sequence replaces staging. Stats expose full, invalid, retired and
incomplete counts. Epoch retirement is explicit native policy, separate from normal
key release, mute or hold.

Source updates require actual running context and sound on. Gameplay `playing` is
not a second clock. Existing oscillator/noise phases, filters, releases and targets
continue under master mute, freeze under context hold, and survive key reassignment.
No callback heap allocation/free, lock, decoding or ownership transfer occurs.
Prepared waveform/filter/pan data is 973664 bytes (about 951 KiB), excluding small
fixed voice/queue state and the already-shared noise. No per-frame traffic collection
or live producer is included, and no performance/device claim follows from this.

`scripts/rust-reference-passing-audio.mjs` extracts actual PassingVoice, nearest-four
Sound.update statements, Traffic-bus retargeting, soundmix helpers and the actual
Car.speed getter. Twenty-one controls check identity, exclusion/precedence, strict
range, displaced stable ties, duplicates, gearing, Doppler, pan and held/muted gaps.
Nine Chrome OfflineAudioContext graphs cover all kinds, four noise offsets/wraps,
crossings/reassignment, late fresh/repeated/reused identities, mute/hold, and
interleaved Traffic volume/ANC/aloft/duck. GPU is disabled, requests blocked, and
there is no game/server/device/playback.

The actual interleaved native callback replays these traces. Maximum full-PCM
K-weighted max400 ms/50 ms-hop loudness difference is .000612 LU, normalized waveform
error .000793 and sample error .0000540. Existing .3 LU / .995 correlation / .03
normalized and sample-error gates are unchanged. Sparse source samples always run;
full evidence uses `SOP_PASSING_PROBE_DIR` and `scripts/rust-passing-audio-levels.mjs`.
All 38 audio CPU tests, all-target native Clippy with warnings denied, rustfmt and
whitespace checks pass, including callback no-allocation/free, partial batches,
queue/slot bounds, muted/held clocks and ordered settings/full-queue outcomes.

Actual traffic producers/keys, native host admission, moving/heard-versus-visible
checks, device interruptions and performance remain integration/release gates.
