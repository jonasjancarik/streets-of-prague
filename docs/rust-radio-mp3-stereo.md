# Nonzero stereo raw MP3 qualification

This CPU-only test/evidence slice adds a genuine nonzero stereo corpus to the
[private persistent MP3 worker](rust-radio-mp3.md). It changes no decoder,
resource reserve, Sound/main/default/Cargo behavior or live radio readiness.
There is no station request, native audio output or GPU work.

## Primary fixture and attribution

Existing public/audio assets were inspected first: they are WAV/AAC, with no
MP3. The pinned WPT media, webaudio, html and media-source trees also had no
suitable44.1 kHz stereo MP3; WPT webcodecs/sfx.mp3 is48 kHz mono. No installed
encoder/toolchain was added to manufacture a replacement.

The selected original fixture is
[RustAudio/rodio assets/RL.mp3](https://github.com/RustAudio/rodio/blob/685e05765c2aff8fbb51e32cda5b18428d09ffbe/assets/RL.mp3),
pinned revision685e05765c2aff8fbb51e32cda5b18428d09ffbe,439,110 bytes, SHA256
`e3a70cbef9b07c0324f6131edd6424329daf6301282ed5723139161fd2471105`.
The adjacent committed LICENSE-MIT retains “The Rodio Project Contributors”
copyright and complete permission/disclaimer. The source assets/README.md is
also retained: its cc-by-sa exceptions name music.wav/music.ogg; those music
assets were deliberately not selected. This fixture is retained under the
project's MIT option, not labelled public domain/CC0.

The MP3 was added by dvdsk in
[7eb13be2883039fcdc72a106e5fa76be54a76aa5](https://github.com/RustAudio/rodio/commit/7eb13be2883039fcdc72a106e5fa76be54a76aa5)
as an additional seek-test encoding of the existing RL asset. Its original
RL.ogg source was introduced by dis-da-moe in
[268dddae64a9370831dccd841313d0ecf15d719a](https://github.com/RustAudio/rodio/commit/268dddae64a9370831dccd841313d0ecf15d719a)
for a stereo queue-boundary regression. These origin commits and attribution
are pinned in provenance.json. Tests compile the fixture; runtime native
packages do not gain this recording. Any distribution including these test
assets must retain their adjacent licence/attribution.

## Raw boundary passed; full-file boundary failed

The actual file begins with45 bytes of ID3, then a208-byte MPEG1 stereo Info
frame (Info marker at byte81, Lavc58.13 metadata). MpaReader with gapless=false
skips that actual Info frame; it returns1050 ordinary encoded frames. The first
returned packet is417 bytes, header fffb9064: MPEG1 LayerIII44,100 Hz joint
stereo. This is the same demuxer/profile used by the persistent worker. The
exported length-prefixed packet stream SHA256 is
`c58f37aacd00f1116d0d318cc0276777892192d227d7355d821aa01bf871e901`.
No manually selected offset, removed PCM or guessed priming was used.

Chrome158.0.8127.89 WebCodecs AudioDecoder receives exactly those1050 packet
bytes in order, once per complete MPEG frame, with no intermediate reset or
flush. Its queue is bounded to16 in the offline oracle. The primary
[MP3 WebCodecs registration](https://www.w3.org/TR/2026/DNOTE-webcodecs-mp3-codec-registration-20260924/)
defines complete-frame input, key chunks and initial priming0 when the initial
packet is not an Info/Xing header. Thus this proves the explicitly raw-codec
boundary, not a browser file/media-element presentation timeline.

Both persistent Rust and actual Chrome raw decoding return1,209,600 stereo
frames /2,419,200 samples. Every sample is bit-identical at literal offset0:
max error0, unequal samples0, normalized error0, correlation1 and delta0 dB.
Left/right energies are42025.50293183571 /56013.30503728967, with peaks
0.7968622446060181 /0.7852632403373718. Both channels have genuine distinct
activity; this is neither mono duplicated nor stereo silence.

The unchanged full-file OfflineAudioContext.decodeAudioData check is explicitly
FAILED: Chrome returns1,208,256 frames, versus1,209,600 native raw frames
(1,344 fewer). Comparing only the literal common prefix, without aligning or
fitting, gives max error1.538114845752716, correlation-0.5066395727082138 and
normalized error1.735616549537243. The unequal file-frame count itself is a
failure. The oracle stores both exact outcomes; raw success never overwrites
the failed full-file result. Encoder metadata, priming, end padding, source
HTML media timeline, EOF and source Playing/Error/Ended remain open gates.

## Native lifetime/profile and unchanged memory reserve

Four new tests use the complete licensed stereo file with a unique997-byte
encoded producer, persistent decoder and callback-side consumer. They verify:

- Actual first demuxed header/codec profile is44.1 kHz/two channels. Concatenating
  real mono→stereo and stereo→mono corpora returns LocalUnsupported before
  decoding/publishing the changed channel profile; the complete first corpus
  remains intact.
- Full PCM output retains the exact pending packet.100 repeated Full steps
  leave packet/frame counters unchanged; releasing backpressure produces the
  same complete PCM byte-for-byte as an uninterrupted run.
- Cancellation works with both encoded and PCM rings backpressured. Worker/
  producer retirement, callback acknowledgement and notice drainage still gate
  physical reuse. Source loading static remains active: no playback event is
  invented from decoding.
- The existing256 KiB per-worker reserve is checked without widening.

Warm full stereo decode requested heap peak99,818 bytes, cumulative538,551,
and net retained0 after complete worker destruction. The actual Worker layout
is9,504 bytes; adding it and the unchanged32 KiB fixed scratch reserve yields
142,090 bytes, below262,144. Fixed shared codebook initialization remains under
the separately qualified512 KiB global allowance. The test output recorder
(1.3 million stereo-frame capacity), immutable439,110-byte fixture and Chrome/
oracle buffers are test evidence allocations, outside the decoder reserve and
native callback; they are never added to Sound. No heap or performance claim is
made about a general media player from this test.

## Reproduction

In the isolated worktree, set SOP_MP3_STEREO_OUT to an absolute existing evidence
directory and run the native test filter `mp3_stereo_tests`, locked/offline.
The test writes native.f32 plus exact MpaReader packets.bin. Then run
`node scripts/rust-reference-radio-mp3-stereo.mjs <that-directory>`.
The oracle verifies the pinned fixture hash and Chrome version, compares raw
and full-file results separately with no tolerance/offset/trim/gain search, and
requires raw bit equality. comparison.json is committed with the fixture; full
PCM, packets and logs remain local ignored evidence.

WebCodecs requires a secure context. The oracle fulfils an artificial .invalid
HTTPS page entirely in memory through Playwright routing and aborts every other
request. No DNS, TLS connection, station or network server is used. Chrome runs
with GPU disabled, fake audio input/output and mute; WebCodecs/OfflineAudioContext
do not render to a real audio device. The source media owner and live backend
remain unavailable in this slice.

Validation passed: all164 native CPU unit tests, the final four stereo tests,
strict all-target native Clippy, rustfmt, Node syntax and diff checks. The raw
oracle was rerun with full IEEE754 byte equality (including signed zero), not
only zero numeric sample error. No tolerance was added to make it pass. Local
logs are radio-mp3-stereo-{focused,all-tests,clippy}.log; full native/Chrome PCM
and exact packet bytes remain under .codex-attachments/mp3-stereo-reference.
