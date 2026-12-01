# Native audio publication stack

The unmuted startup failure was reproduced by the integration owner in
`rust-wall-audio-smoke/1796080777128-41732` on release binary SHA256
`05b60bf03efea93917be5d9c87475c74c107417a15c949c72ab507ec4386b0a0`. Its Windows PE stack reserve is 1,048,576 bytes;
no reserve or audio preference is changed by this fix.

Read-only LLVM prolog inspection of that same executable found:

| Nested function | Reserved bytes |
| --- | ---: |
| native main | 227,544 |
| winit user_event | 187,496 |
| App audio_request | 58,632 |
| Sound open_with_radio | 370,296 |
| Rodio Mixer add with inline Voice | 56,928 |
| Rodio UniformSourceIterator Voice bootstrap | 113,608 |

These six frames alone sum to 1,014,504 bytes before event-loop/Windows wrappers,
saved registers and guard-page overhead. The source callback itself is 56,736
bytes in that release (the bootstrap copy size), including all retained DSP.
This is a concrete by-value publication problem; the fixed-capacity event
history uses VecDeque allocation and is not an inline 64-event stack array.

Both device open paths now use the same private cold context constructor. It
returns one Box<Voice> and installs optional DSP in place in the same source
order, avoiding consuming callback builder copies. The shared publication
helper transfers that existing Box into Rodio normalization without allocating
a second owner.
Rodio sees a concrete one-pointer DeviceVoice, with statically delegated Source
and Iterator methods. DSP operations, clocks, RNG order, radio ownership and sink
shutdown order are unchanged. This adds one cold allocation; sampling adds no
allocation or extra virtual dispatch. Existing CPU Voice constructors remain
available unchanged to the source reference checks.

The focused test configuration reports Sound=17,976 bytes, Voice=56,840 bytes
(the cfg(test) DSP adds fields), DeviceVoice=8 and Rodio normalization wrapper=168.

A focused CPU regression publishes through the same normalization path on a
128 KiB thread, checks owner/wrapper sizes, then compares every output float bit
against the old inline publication at 44,100 and 48,000 Hz using genuine active
foreground DSP. No device/game/GPU is opened. Integration must still rerun the
real unmuted wall and radio lifecycle checks; this CPU check is not a claim that
all Windows audio devices or startup paths have been qualified.


The first publication fix passed the actual unmuted wall run in
`rust-wall-audio-smoke/1796081394409-22812`. Mandatory radio menu reload then
exposed the remaining constructor peak in binary
`1b0680398af7a26ded81663d3f4f307bdfeb74c0492516320d993989e0b66446`:
`maybe_commit_menu_load` adds 118,432 bytes (context recreation itself 64) to
main 227,544 + user_event 187,496 + audio_request 58,632 + open_with_radio 370,296,
about 962,464 bytes before deeper constructors/OS calls. This failed run remains
recorded at `rust-playable-route/1796081484468-2976` and is not accepted as a
successful menu lifecycle.

The follow-up keeps private prepare_context out of caller inlining, returns the
boxed callback directly and updates passing/ambience/trams/rotors/toots/radio
fields in place. The former private offline Voice builders remain available to
existing source tests; their context adapters unbox only when that test API
requires it. Source factory/RNG/ownership/drop order and public device APIs are
unchanged. A 512 KiB CPU-thread check constructs, publishes and drops three whole
contexts with all ordinary DSP fields and exact original RNG draw count. Both
that check and the 128 KiB publication/bit-PCM check pass. Final release prolog and
actual radio menu-recreation acceptance are integration checks, not replaced by
this bounded CPU result.

## Connected reload receipt, 1 December

The final release prologs reserve 37,112 B in `open_with_radio` and 194,712 B in the
separate cold `prepare_context`, a combined 231,824 B versus 370,296 B previously.
The large inline-Voice Rodio normalization frames are also absent from that path.
The PE stack reserve remains 1 MiB. These are compiled-frame measurements, not RSS
or a promise about every future call chain.

The actual radio receipt `1796082143194-6704` passes unmuted startup, real source
PCM/Playing, R/previous, F10 off/on/volume, pause/mute, ordinary exit/reentry,
exact saved station, menu audio-context recreation and fresh-process playback.
The earlier startup and menu-overflow receipts stay failed and preserved.
This verifies the current Windows device/lifecycle slice; audible quality, other
devices/platforms and full producer coverage remain separate gates.

The same final binary (`e7af8b2c5ac0c4e37bab09b10116bb3b588242f05f2df1196c87824556c55352`)
also passes the normal-timing wall receipt `1796082519779-26000`: actual mapped
collision, recorded crash submission, callback progress, pause/no replay,
ordinary exit and owned-process cleanup. Neither live check claims audible
quality or frame performance.

A later quick-Hatch-restore candidate (`4fa6d5b0…`) has no new full radio
acceptance: receipt `1796083242906-45308` expected the new context's remembered
owner before submitting its first producer frame (observer order corrected),
and `1796083308693-14440` reached `NativeUnsupported` on the randomly selected
Kiss media before reload. Both remain failed. Muted exact-clock quick-restore
receipt `1796083382135-31900` qualifies that gameplay change separately; it
does not convert those network/audio results into passes.
