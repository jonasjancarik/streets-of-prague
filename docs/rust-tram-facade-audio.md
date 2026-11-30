# Retained tram Sound facade checkpoint

This extends the [bank](rust-tram-bank-audio.md) and
[controller/DSP](rust-tram-dsp-audio.md) CPU checkpoints into the actual native
`Sound`/`Voice` graph. Live transit actors, their ordered snapshots, asynchronous
bank loading and global Sound.update scheduling remain integration-owned.

## Host contract

`prepare_tram_bank(&impl AssetSource)` asynchronously prepares an immutable
`Arc<TramBank>`. Preparation does not attach a context, read its clock or draw
random numbers. `Sound::attach_tram_bank` attaches once; repeat attachment fails
before clock/RNG reads. `tram_ready`, `tram_stats` and
`tram_retained_pcm_bytes` expose readiness, resource outcomes and retained PCM.
The context keeps immutable sample ownership through sink shutdown; `_sink`
remains Sound's first field. Final context destruction is separate from the
zero-allocation/deallocation callback claim.

`Sound::trams(TramFrame)` accepts the existing complete, ordered, bounded source
snapshot contract, including actual actor lifetime keys, all three parts and
path/controller outcomes. A known-empty source list is a real snapshot;
unavailable actors mean no call. No frame is fabricated in Sound.update.
`Sound::tram_environment(aloft)` independently queues the source Trams bus
automation. The host must preserve its actual position before Traffic environment
and later source selection. Both submission outcomes remain visible; the two
queues have no cross-queue atomicity guarantee or hidden retry.

Every ordered attach/update/release/play clock operation calls the actual
`mix.clock_frames()` accessor afresh. A single frame timestamp is not reused
across source clock reads. Constructor clack preparation now occurs after the
existing foreground noise preparation and before WeatherSound, using source
`clackBuffer` arithmetic. Whole-context noise/radio/rotor RNG stream equivalence
remains unfinished and is not implied by this constructor insertion.

The optional private `Voice::with_trams` builder leaves existing constructors
unchanged. One stereo tram DSP frame feeds only `Bus::Trams` for each Voice
stereo pair. The cached right sample does not advance either clock. Source
running/on guards remain independent of Playing; hold freezes retained clocks,
mute advances voices under master mute, and ordinary scene epochs preserve
tram phases, queued controls and tails. Source producer-state synchronization
propagates to the tram control without implicitly selecting actors.

## Offline evidence

The existing blank, GPU-disabled Chrome158 OfflineAudioContext oracle now emits
25 actual source graphs: the original 11 raw and three shared graphs, plus all
11 raw scenarios through the real source shared mixer. Fourteen shared graphs
also run through the actual native Voice iterator. They cover moving pitch,
squeal, departure/arrival/joints/bells, stable four-slot selection/reuse and old
tails, hold/mute/epochs, late attachment and four separate constructor clock
reads, ANC/aloft/settings/duck/quiet/master/compressor. The deterministic test
clock is injected per source operation; this is CPU graph evidence, not a live
device timing or actor-producer claim.

Export kernel PCM with `SOP_TRAM_DSP_PROBE_DIR`; export actual Voice PCM
separately with `SOP_TRAM_VOICE_PROBE_DIR`. Compare the full graphs with:

```powershell
node scripts/rust-tram-dsp-audio-levels.mjs
node scripts/rust-tram-dsp-audio-levels.mjs .codex-attachments/audio-tram-dsp .codex-attachments/audio-tram-voice --voice
```

All 25 kernel graphs and 14 Voice graphs pass the unchanged .3 LU, .995
correlation, .03 normalized error and .03 max-sample gates. Voice worst values
are .002431 LU absolute delta, .002327 normalized error and .0005336 max sample
error. Voice output is byte-identical to the separately composed native shared
tram/mixer graph in all 14 matching cases. There is no gain adjustment.

A separate 1024-cycle actual Voice test exercises source submission, stereo
callback consumption, mute, hold and epochs with zero heap allocation or
deallocation and unchanged bank reference counts. The earlier bank/controller
tests retain their explicit queue/slot exhaustion, invalid clock/RNG, unwind,
same-slot tail and cross-thread queue coverage. No native instance, hardware
audio device, playback, GPU scene or performance benchmark is run here.

Validation: all 86 selected `audio::` tests pass, including the existing host
audio query tests selected by that filter; strict all-target sop-native Clippy
passes with warnings denied. These checks use the pinned offline workspace.
