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

Both device open paths now use the same private publication helper, transferring
the already prepared Voice into one Box before entering Rodio normalization.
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
