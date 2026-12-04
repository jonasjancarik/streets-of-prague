# Browser detailed Source foreground

`?world=source&materials=source&actors=detailed` explicitly requests the genuine
formed Hatch and detailed Rocketbox player. B1, plain Source and canonical Source
material defaults remain unchanged. A missing codec/asset/budget/device capability
fails the request; it never creates a substitute Model or reports a downgrade as
ready. The material profile's off-axis XR gate remains explicit.

## Codec and shared preparation

The existing native `models/decoder.rs` preflight still owns GLB structure,
source/destination ranges, strides, filters, accessor alignment and aggregate
storage bounds. Its native decoder implementation is unchanged. Wasm replaces
only the old unconditional decoder refusal with a synchronous copied-array call
to the pinned meshoptimizer1.1.1 standard `decodeGltfBuffer` API, after the actual
`ready` Promise. No Rust linear-memory views escape to JavaScript and no private
compression/filter algorithm is copied.

The unmodified MIT decoder and upstream license are retained under
`rust/browser/vendor`. Decoder SHA256:
`d428e73a000057c6c94bfcedc3412d0c2dc14ca8800e88553aab05113ad2bf19`.
The embedded Wasm payload is12,273B. It uses no workers or gameplay RNG.

The narrow bridge admits at most1MiB rounded output plus encoded source per
stream before allocating output/copies. All actual requested streams fit:
Hatch maximum91,146B; current Rocketbox catalogue metadata maximum33,727B.
Copied target+source scratch is at most1MiB. A conservative2MiB persistent codec/
module allowance is charged while this host is active; actual requested decode
heap was131,072B. The pinned wrapper's scratch allocations are bounded by those
preflighted dimensions and reclaimed between calls. Larger unqualified streams
refuse explicitly rather than altering the native format bounds.

The additive shared App contract is
`ForegroundRequest::PortableCanonical | Detailed { character: u8 }` through
`finish_prepared_home_with_foreground`. The old method retains Native detailed
character0 and Wasm portable defaults. `prepare_character` validates the existing
14-entry AvatarChoice catalogue and reuses actual GLB/clips/actions/wardrobe
preparation. This body-selection helper initially uses lookNone/outfit0. It does
not rewrite stored custom look/outfit values; complete clothing/hair/face
preferences remain required and belong to the shared UI selection flow.

## Runtime, publication and recovery

Browser detailed mode currently requests character0 (`female-adult-01`), the same
existing default key. It uses the real shared AvatarController, rig/material/
Basis texture chains, phone and action pipeline, plus canonical car-driver seat
metadata and formed Hatch geometry/registration/glazing. Native and browser now
share the fieldless ordinary player AvatarAction extraction. Core Game,
Physical movement, boarding, doors and Source persistence remain authoritative.

The browser presentation owner translates actual Core frame transforms, wheel
travel, steering, damage/lamps, boarding/action clocks and support into the
existing HatchMotion/HatchPose and AvatarController. It adds no actor, collision
solver or movement loop. Actual floor is required by controller contact queries.
The simple avatar remains for overhead; street views use the detailed bank.
SourceScene uses its unchanged strict detailed actor contract, color/caster
pipelines and real model-owner checks. No shader, Post or reflection is changed.

CPU assets/controller, codec allowance and exact GPU recipes are charged before
publication. A32MiB temporary construction loan remains held until detailed GPU
preparation/Queue acknowledgement completes, then is released before the later
material preparation loan. Installation replaces only the canonical car slot;
there is one visible car authority. Recovery reuploads the same retained Source
assets/current controller and Hatch pose. Import/reset initializes the actual
supported pose before a recovery can consume it. Paused presentation supplies zero delta; recovery reuses the current controller
and private visual RNG state without advancing gameplay clocks.

## Actual input and resource proof

| Actual owner | Bytes |
| --- | ---: |
| Hatch GLB / meshopt aligned views |307,576 /677,040|
| Character0 GLB / aligned views |1,132,396 /5,112,804|
| Driver-seat GLB |616,000|
| Prepared detailed avatar, including19,573,412 texture bytes |21,790,484|
| Actual controller / authenticated controller allowance |46,316 /262,144|
| Prepared formed Hatch / driver seats |3,028,124 /24|
| Avatar GPU / formed Hatch GPU |19,880,040 /3,202,520|
| Detailed GPU retained / conservative cold overlap |23,082,560 /46,165,120|

The whole material+three-page cold GPU bound becomes502,642,170B inside the
unchanged536,870,912B World-tile allowance. Actual detailed CPU assets plus
controller/codec metadata keep the previously measured material/World/cold-worker
candidate below approximately650MB before existing small host bookkeeping,
inside805,306,368B. Runtime checks still use actual capacities and current extent.
These are owned logical payload/overlap invoices, not RSS, a global renderer cap
or a performance claim.

The standard JS bridge decoded all187 real Hatch streams and matched the
EXISTING frozen view fixture byte-for-byte; no new reference corpus was made.
Actual character0/seat/Hatch complete native CPU preparation passed, including
Basis textures and procedural formed additions. Affected Core/World/App/Render/
Web strict Wasm metadata and modified JS syntax passed. Root owns authoritative
Cargo/link/bindgen and serialized device acceptance; this lane ran no GPU.

The existing ordinary Source boundary/save/recovery scenario accepts:

```text
node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --settings --source-saves --recovery
node scripts/rust-browser-smoke.mjs --source-world --materials --detailed --settings --source-saves --recovery --webgl2
```

It checks actual detailed GPU/pose readiness and formed registration alongside
ordinary walk/E/drive/exit/views/Source save and paused GPU recovery. Full native
Rapier, all actor classes/characters and saved appearance selection, native
camera/cockpit parity, browser world density/materials, Post/AO/reflections,
weather/audio/mobile/XR and resource/performance qualification remain required.
No previous failed or default-profile device receipt is relabelled.
