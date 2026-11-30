# Private bounded MP3 byte-feed checkpoint

The test-only `audio::radio::mp3` worker extends the injected
[media handoff](rust-radio-media.md). It uses the pinned native Symphonia 0.5.5
MP3 codec; it does not attach to Sound, perform HTTP, request stations, start a
native worker, infer Playing/Error, or change current RadioUnavailable/settings.
Default/controlled Sound construction is unchanged. Real transport, media-event
policy, file timeline/priming and platform playback remain separate gates.

## Ownership and worker API

`media::Worker::split(self)` consumes the original non-Clone worker into one
`EncodedProducer` and `DecoderPorts { input: EncodedConsumer, output:
DecodedWriter }`. All ports are Send and not Sync. The unsplit API is preserved.
Three independent retirement bits, callback disconnection acknowledgement, and
drainage of pending notices are required before the slot can be reused. Split
only performs infallible field moves and Arc clones: the original owns all bits
until both additional handles exist, then becomes the PCM writer. No user code,
allocation or fallible operation occurs in that ownership transfer.

`EncodedProducer::push` admits an entire <=16 KiB chunk or returns Full without
copying any of it. `finish(InputEnd::{Eof, TransportFailure, Cancelled})` is
out-of-band and needs no ring/notice space. Finish occurs once. Dropping an
unfinished producer means cancellation, never EOF. A dropped input consumer
prevents further pushes. Only explicit EOF drains remaining encoded bytes;
transport failure/cancel invalidates unread input. The low-level consumer exposes
Data/Starved/End, and an empty destination is Data(0), not EOF.

`mp3::Worker::open(ports)` blocks only on the decoder thread. `step()` yields an
entire Packet(frame_count), Backpressure, or sticky Stopped(reason). Temporary
input starvation waits on a worker-only mutex/condition variable and rechecks at
most every 5 ms. The source paused flag is not EOF. No main/callback lock or
wait is introduced. Producers and close/cancel notify without taking that lock;
timed recheck also handles a lost notification. Output Full retains the exact
1152-frame pending packet and codec/bit-reservoir state. Caller scheduling of a
subsequent step is explicit; there is no busy-loop worker hidden in the module.

Profile metadata/its existing bounded notice precedes PCM. Notices remain local
diagnostics; this worker never turns EOF, sample arrival, starvation, refusal or
cancellation into source MediaEvent. Backpressure on that notice requires its
separately admitted consumer to drain it. Cancel still works while all rings and
notices are full. The actual immutable shared owner remains alive through sink
shutdown; final worker/context destruction is separate from callback no-heap.

## Admitted raw profile and parser limits

The profile is MPEG1 Layer III, 44,100 Hz, mono or stereo; each demuxed packet's
header must retain the initial profile before codec.decode. Unsupported initial
rates/layers, profile changes or unsupported PCM values are LocalUnsupported.
The existing PCM ring admits finite used samples of magnitude <=16 and performs
no clipping, resampling or channel invention. The codec's genuine mono sample
is duplicated only at the existing stereo ring boundary.

The direct public MpaReader bypasses the default Probe/metadata-reader pipeline.
Cached upstream source inspection found that Id3v2Reader::new ignores
MetadataOptions in 0.5.5, so that option cannot provide a resource bound.
Instead, an opaque leading prefix reader skips at most four ID3v2.2/2.3/2.4
tags, version revision zero, flags zero, synchsafe size, <=65,536 total bytes
including headers. Other layouts/flags are LocalUnsupported; count/size excess
is LocalLimit. It never allocates strings, artwork or metadata objects. Truncated
tag bodies fail. Non-ID3 prefix bytes are preserved. Repeated/in-band metadata
is not parsed as ID3 or accepted as a full source metadata implementation.

The unseekable MediaSourceStream ring is 65,536 bytes. Opening allows 131,072
new input bytes; one next_packet permits 65,536 new bytes in addition to at most
65,536 already buffered. Exceeding either budget is terminal LocalLimit using
io::ErrorKind::Other, never Interrupted/WouldBlock that upstream could retry.
The upstream strict first-frame lookahead tolerates a failed next-header read;
we explicitly reject a recorded terminal budget/cancel error even if that
lookahead returns a candidate frame. No partially consumed parser is restarted.
Strict resync advances by at least one byte per rejected candidate; maximum
upstream MPEG frame is 2,881 bytes. This bounds scanned work, not elapsed time
or a hard preemption deadline. A codec error ends the worker; no skip/reset loop.

Gapless is explicitly false. Every returned codec frame, including genuine
bit-reservoir-underflow output, is copied faithfully. No guessed trim, delay or
replacement silence is introduced. Symphonia does not expose enough boundary
information here to distinguish clean raw EOF from a truncated final frame:
UnexpectedEof is deliberately `EofBoundaryUnknown`, never a qualified source
Ended event. No Chrome whole-file timeline, metadata, priming or general station
readiness claim follows from this raw profile.

## Bounds and measured allocation evidence

The four-slot media ownership/ring budget is now 2,812,144 bytes, including the
three handles and worker-only wait objects. The encoded/PCM payload is unchanged
at 2,621,440 bytes. Retained buffers are never copied into callback commands.
The existing callback operations remain allocation/deallocation-free under
concurrent producer/decoder activity.

The decoder reserves a conservative 256 KiB per physical generation, plus
512 KiB once for shared codec/codebook initialization. Source audit identifies
the fixed 64 KiB input ring, maximum 2,881-byte packet, 2,048-byte reservoir,
fixed Layer3 samples/overlap/synthesis state, 1,152x2 f32 codec buffer and
1,152x2 f32 pending output. MpaReader has one track, empty cues and no accumulated
metadata. Its buffered rewind does not request a larger ring on this path.
Codebooks are generated once from fixed source tables, not stream-sized tables.
Fixed local scratch is conservatively reserved as 32 KiB in the allocation test,
in addition to the complete Worker struct. These bounds are specific to this
unseekable, no-ID3-parser, fixed-profile path.

The transparent existing test allocator now records requested allocation bytes
on the audited thread, including conservative overlap during realloc. A fresh
single-test process measured cold full decode: peak 134,914 bytes, retained
125,788 bytes, cumulative requested 287,437 bytes. Warm full decode: peak 95,210,
retained 94,792, cumulative requested 175,953. Shared retained initialization
delta is 30,996 bytes. Tests add the entire Worker size plus the 32 KiB scratch
reserve to the measured peak before checking caps. Cumulative allocations are
not retained memory. The 6 MiB application media+decoder cap has a conservative
4,385,008-byte subtotal (media + four 256 KiB decoders + 512 KiB global).
Future HTTP/TLS allocations, OS thread stacks, allocator bookkeeping, other
Sound resources and final teardown are outside this subtotal; this is not RSS
or a claim that a general network decoder has that memory cap.

## Actual nonzero reference and reproduction

The committed 80,666-byte `rust/tests/fixtures/radio-mp3/sine440.mp3` is from
[WPT revision 2d536a791720823dba5041fe9205859f85df866e](https://github.com/web-platform-tests/wpt/blob/2d536a791720823dba5041fe9205859f85df866e/media/sine440.mp3).
Its adjacent LICENSE.md retains the upstream BSD-3-Clause notice and
provenance.json pins SHA256
`d86437635c6877c6fb5a35dcf5d673c4cb0feadf74e3994eb392fd7ffa748e4c`.
No station was requested. Only blank, GPU-disabled Chrome158.0.8127.89
OfflineAudioContext.decodeAudioData was used, with all browser requests aborted.

For this raw fixture, both Chrome and persistent Symphonia emit 193 packets /
222,336 mono frames at 44,100 Hz. All 222,336 samples are bit-identical at offset
zero: max error 0, normalized error 0, correlation 1, delta 0 dB, peak
0.6949378848075867. No offset search, trimming, gain fit or tolerance adjustment.
The integration worktree independently repeated all 35 radio tests and the full
222,336-sample bit-exact comparison. Its local receipt is
`.codex-attachments/mp3-root-reference/comparison.json`. The oracle now rejects a
Chrome version that differs from the pinned reference.
A constructed four-frame standard MPEG1 LayerIII stereo silence stream also
matches Chrome: 4,608 frames, two channels, peak zero. That is a narrow stereo
profile check, not a nonzero stereo quality corpus.
The later [nonzero stereo raw-codec checkpoint](rust-radio-mp3-stereo.md)
adds bit-exact real two-channel evidence while explicitly retaining its failed
whole-file metadata/timeline comparison.

From this worktree, set SOP_MP3_PCM to an absolute output path ending
`.codex-attachments/mp3-reference/native.f32`, run the
`mp3_persistent_nonzero_raw_pcm_and_backpressure` native CPU unit test, then run
`node scripts/rust-reference-radio-mp3.mjs`. The oracle takes an optional output
directory, verifies the committed fixture SHA256, decodes it offline, compares
full PCM with no alignment changes and writes comparison.json. Local full PCM
and test logs stay under ignored .codex-attachments. Committed comparison.json
records the actual check. Run the allocation test alone in a fresh process to
include cold lazy initialization; a later parallel run can already be warm.

Nine new tests cover retained packets/output Full, byte-by-byte starvation,
explicit cancellation/transport failure, all six retirement orders and unwind,
input profile changes, prefix/scan/truncation limits, full-queue cancellation,
notice drainage/exhaustion, constructed stereo, and separate concurrent feed/decoder/
callback across ring capacity. Main/transport/source gameplay admission remains
root-owned.

Final validation: all 150 native CPU unit tests, strict all-target native Clippy,
rustfmt and diff whitespace checks passed with locked/offline dependencies.
The existing unit HTTP server used only authorized localhost access. No native
game, live audio device, GPU scene, performance run or station request occurred.
The new terminal-notice test also found and fixed an eager `then_some(v + 1)`
overflow at u64::MAX in the prior media ticket guard; exhaustion now returns its
explicit resource outcome without evaluating the increment.

Primary implementation references:
[Symphonia0.5.5 demuxer](https://github.com/pdeljanov/Symphonia/blob/v0.5.5/symphonia-bundle-mp3/src/demuxer.rs),
[decoder](https://github.com/pdeljanov/Symphonia/blob/v0.5.5/symphonia-bundle-mp3/src/decoder.rs),
[Layer3 reservoir](https://github.com/pdeljanov/Symphonia/blob/v0.5.5/symphonia-bundle-mp3/src/layer3/mod.rs),
[ID3 reader](https://github.com/pdeljanov/Symphonia/blob/v0.5.5/symphonia-metadata/src/id3v2/mod.rs).
