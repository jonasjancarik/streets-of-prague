# Browser saved Source Bus and Minibus

`owned=bus` and `owned=minibus` explicitly request the existing Source material,
detailed SELF and shared Rapier profile. B1, plain Source and Native defaults
retain their selection rules. These are genuine saved empty vehicles, using
the same linear City lease/return reservation, one CPU Scene/body, normal E
boarding/cancellation/parked re-entry, damage and geographic Source-save codec.
They do not manufacture a BusRun, Car.line, passengers or a donor driver.
Scheduled routes/F takeover and the living transit world remain required.

The saved TYPES records use the real 12m/12,000kg Bus and 7.5m/5,500kg Minibus,
fixed `#c8102e` paint and no variant. The exact Native normalization codec now
lives in App with a Native re-export. Source ignores saved paint/variant for
these classes; the observer exercises opaque UTF16 paint and a nonempty variant,
then requires canonical capture without changing unrelated/opaque fields.
Existing native damaged-bus capture/restore checks still cover actual dent
tuples and broken lamps. Shared Core physics, wheel readback and door response
stay authoritative; Source's rigid cab wheels have no invented spin shader.

The model is the complete existing `bus-service-v1.bin` from the successful
Native bus owner, losslessly compressed into the shared asset. Its raw SHA is
`69177968213e95b6c71a7bbf2cc0378904f59fea0c56c5e9ae4cbc3202eeddbd`.
Both authentic near/far bodies, real fittings, all 1,523 compressed caption
records and 602 routes remain present. Saved buses have blank boards, so no
caption pixels are decoded or caption slots assigned. `car-drivers.glb` is
authenticated against the bank even though no NPC driver is invented.
SELF is attached using the real model's driver seat and existing dent/rig math.
The browser retains its Source outside-vehicle Eye camera; Native cockpit policy
is unchanged. The shared restored-bus picture helper supplies both hosts.

| Complete family | Bytes |
| --- | ---: |
| Original bank | 13,383,676 |
| Lossless gzip, paid once by common road assets | 8,873,510 |
| Actual driver input | 616,000 |
| Metadata JSON / existing 32x charge | 759,634 / 24,308,288 |
| Prepared model geometry | 4,288,108 |
| Source retention before actual headers | 41,980,072 |
| GPU geometry, poses and fittings | 6,926,676 |
| All existing 64 caption-slot textures and mips | 33,556,736 |
| Added retained GPU | 40,483,412 |

Actual model/header and renderer CPU getters are charged before publication.
Renderer pose/input/header allowance is
`7168*(368+sizeof(Instance))+64KiB`; it preserves the same existing bank and
has no new actors. The selected cold child is the existing 128MiB native recipe,
reserved before gzip expansion/driver decode and independently through actual
GPU/Queue preparation. Expanded source and current pictures are separately
retained; the shared far catalogue and Hatch plate atlas are not duplicated.
No caption decompression is hidden in the saved-vehicle path.

The material/road phases are ordered. Before the full atlas upload, an exact
deferred-road proof requires the genuine far bank and zero near/formed/bus
allocations; only the total-minus-actual-far future banks are excluded from that
phase. Atlas Queue acknowledgement releases its existing staging allowance.
The complete actor old/new/Queue plus retained materials/target/pages gate then
runs before near/bus allocation, on initial preparation and GPU recovery.
The 768MiB CPU, 384MiB cold and 512MiB World-tile GPU admission stay unchanged.
The bus family's own 64MiB GPU guard also remains. These formulas are not a
browser heap/performance or whole joint-profile fit claim; actual admission and
device execution remain mandatory.

`PortableSourceRoad` requests the actual three storage bindings and 2,637,824B
maximum binding required by the existing complete banks. Actual adapter limits
are checked before device creation. Plain Source/material/B1 limits and optional
features do not change. Unsupported WebGL2 is explicit; genuine full GL2 road
compatibility remains required, rather than a model downgrade.

The current CPU models, Scene, full ID, damage, parked body and controller survive
GPU recovery. The existing job drain owns any unfinished acknowledgement before
the mutable graphics await. Actual Queue/loss checks precede readiness, with
LIFO error scopes. Scene/save replacement resets renderer city identity history
only at the successful candidate commit; failures and same-scene GPU pauses keep
the old owner. A successful on-foot restore withdraws the old bus draw.

The existing route is extended, without a new scenario framework:

```
node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --rapier --owned=bus --source-saves --recovery --settings
node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --rapier --owned=minibus --source-saves --recovery --settings
```

It derives only the actual saved car descriptor/heading from an ordinary Hatch
exit, preserving real map position/clock. It requires the complete bus source
and actual body draws, seated Eye/TPV/top, normal boundary driving, same-ID/body
exit/cancel/re-entry, Source saves/settings and paused current-pose recovery.
After the save observer finishes on foot, it restores the same occupied capture
before recovery and requires the current bus draw again. Source hashes include
the actual World, renderer, bank and canonical shared ownership/save code.

Focused local evidence covers byte-for-byte Native-bank equality, full gzip/raw
and driver hashes, exact geometry/texture counts and both actual Source save
validator fixtures. Rust parser/JS syntax and whitespace checks run without
Cargo/link/GPU. Root owns authoritative Native/Wasm, real adapter, ordinary route
and appearance gates. Audio qualification remains the existing supported door
recipe scope; full engine/world recordings, mobile, scheduled passengers, heavy/
service/two-wheel classes and full browser parity remain required.
