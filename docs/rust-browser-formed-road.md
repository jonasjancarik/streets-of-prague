# Browser formed Sedan and Coupe

`owned=sedan` or `owned=coupe` explicitly requests the genuine complete street
family with `world=source&materials=source&actors=detailed&physics=rapier`.
It uses the shared Source save/profile codec, linear player/return owner,
canonical class cabin, wheels, doors, dents and sole Rapier controller. B1,
plain Source, BASE Van and ordinary profiles remain selectable. Other road
classes, all traffic/jobs/audio/mobile and complete browser parity remain required.
Only real named Source profiles are admitted here; null-constructor RNG support
remains required. Unsupported box/armour options still refuse before mutation; no model substitution
or implicit downgrade is allowed.

World already owns both complete formation decoders. Portable preparation adds
only lossless bounded gzip loading, then calls those same decoders with the real
`cars.glb`, `sedan-street.glb`/`coupe-street.glb` and required Sedan upholstery.
Native cache IO and preparation defaults remain unchanged. The manifest
`rust/assets/formed-road-v1.json` preserves the original generator, source,
geometry, material and full raw SHA provenance. Historic TS hashes use CRLF;
current LF checkouts have identical text under that exact recorded encoding.

| Source family | Full vertices / indices | Raw cache | Gzip | Added GPU |
| --- | ---: | ---: | ---: | ---: |
| Sedan | 84,006 / 368,424 | 5,850,966 B | 1,520,768 B | 8,365,160 B |
| Coupe | 33,578 / 142,824 | 2,326,882 B | 527,795 B | 2,317,368 B |

The existing renderer supplies actual coachwork/coach-glass or Coupe Phong/glass,
the shared registration atlas, genuine instrument pixels and upholstery/mips.
Explicit portable wrappers retain the same source/device limits, shader math,
HDR blend/format validation and error scopes. Real pipeline errors prevent
readiness. Native waits retain their behavior; Wasm awaits the actual Queue
acknowledgement with loss ownership/deadline. Both scopes pop in LIFO order
before yielding. No browser shader/device qualification is inferred from Native.

Only the selected formed World Arc is retained. The complete eight-body near
catalogue and existing 1,024 slots remain intact. Sedan's existing 416B pose bank
and near formed staging are prepaid through their actual type recipe; Coupe
shares the existing near poses. Common road ownership pays both embedded gzip
blobs plus the 21,751B embedded instrument source once (2,070,314B total).
Selected retention additionally pays the model getter, actual Family/header
bytes and `1024*(416+8+sizeof(Instance))+64KiB` renderer CPU allowance.
Actual renderer getters must fit before publication.

The 64MiB selected cold child is reserved before reads/decompression/decoding.
Its checked recipe includes actual input capacities, exact expanded cache,
existing 16MiB prepared/decoder bounds, JSON*16, 1MiB bridge copy, 8MiB canonical
texture decode and 2MiB metadata overlap. Preparation is sequential: material
Queue acknowledgement releases its 32MiB loan, the near bank owns its own
32MiB phase, then the selected formed family owns its 64MiB phase. GPU admission
adds the selected exact retained cost to the existing actor old/new/Queue charge.
The 768MiB CPU, 384MiB worker and 512MiB World GPU envelopes are unchanged;
actual joint admission remains mandatory, with no measured-fit/performance claim.

Publication uses the existing current full-ID near packet and the current
Session weather (`wet`, snow `cover`). The shared renderer routes formed
geometry only when its whole current family is ready. Both classes use the
same parked/E cancellation/return/re-entry consumers. Capture preserves the
actual variant, paint, damage tuples and opaque fields; Sedan keeps its genuine
`ram:false`, Coupe omits undefined ram. GPU recovery drains the existing cold
job, retains the CPU Scene/body/owner/model and reuploads the current picture.

The existing ordinary route selects the corresponding authentic Source save:

```
node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --rapier --owned=sedan --source-saves --recovery --settings
node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --rapier --owned=coupe --source-saves --recovery --settings
```

It requires the selected whole formed family and actual instances, then reuses
2_1→2_2 driving, full-ID/body continuity, Source saves, normal E return/cancel/
re-entry, seated Eye/TPV/top and paused GPU recovery. Because the Source-save
observer intentionally finishes on foot in a new scene, the same genuine
occupied capture is loaded before road recovery; a live current owner and
formed draws are required before and after the existing paused checkpoint.
These remain parent-owned
device/appearance gates. Local checks cover immutable artifact/provenance and
the actual pinned browser codec: Sedan320 calls/max241,502B and Coupe142 calls/
max71,637B match the unchanged complete decoded-view hashes, under the existing
1MiB call bound. Rust parsing and JavaScript syntax are separate from compiled
Native/Wasm and joint resource/device acceptance.
