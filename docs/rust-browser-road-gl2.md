# Portable road poses on WebGL2

`PortableSourceRoad` keeps the existing storage transport when the actual adapter
has three vertex-readable storage bindings and the complete 2,637,824B binding
capacity. If storage is unavailable, the same explicitly requested road profile
validates `Rgba32Uint` sampled/COPY_DST support and the actual texture limits
before requesting a storage-free device. Plain Source, B1 and Native defaults
are unchanged. Unsupported hardware fails explicitly before road readiness.

The fallback is a private GPU resource/loader adapter, shared by the existing
near car, formed Sedan, formed Coupe and bus pipelines. Public `Instance`,
`Packed`, `FormedPose`, `POSE_BYTES`, source geometry, CPU producers, shader
lighting, motion and actor capacities stay unchanged. Coupe reuses the actual
near bank. Ordinary driver donors already use vertex instance matrices. Cab
exclusion and shared main/depth/reflection vertex modules retain the same current
records and range ordinals; no second caster/model/body is created.

The pinned `wgpu-hal 30.0.2` GLES backend maps this format to
`RGBA32UI/RGBA_INTEGER/UNSIGNED_INT`, supplies NEAREST texture defaults and handles
nonzero first-instance ranges. Pinned Naga emits integer `texelFetch` plus
`uintBitsToFloat` for the explicit-LOD WGSL `textureLoad`/bitcast adapter. No
filtering, float texture extension, pixel normalization or new sampler is used.
Existing Source dent math reads the exact requested row directly; it does not
rebuild all sixteen blow rows inside every dent-loop iteration.
The adapters run after the integrated car-environment assembly, including its
group2 strip texture/sampler and area metadata. The complete packed lamp/area
word is transported unchanged; it is never masked to the old low eight bits.

Each texture is256 texels wide, one mip, single sample and16 bytes per texel:

| Existing complete bank | Records / stride | Texture | Bytes |
| --- | ---: | ---: | ---: |
| Near Hatch pose |1,024 /144B|256×36|147,456|
| Actual wheel readback |1,024 /64B|256×16|65,536|
| Source blow rows |1,024 /256B|256×64|262,144|
| Formed Sedan |1,024 /416B|256×104|425,984|
| Bus/Minibus |7,168 /368B|256×644|2,637,824|

There is no retained row padding: pixel bytes equal the replaced buffer bytes.
The near total is475,136B, shared by Coupe. Sedan adds425,984B; the complete bus
adds2,637,824B. Actual getters classify these bytes as textures, retain the shared
registration owner once, and preserve the same total family GPU charge.

Queue updates borrow the existing validated typed staging Vec directly. A write
uses the full4096B-row prefix and at most one narrow final row; no full-image
repack Vec or extra per-frame allocation is introduced. Rounded Queue row staging
cannot exceed the already prepaid full bank: each capacity is a whole number of
4096B rows. Existing actor/current/candidate/Queue and selected family guards
therefore remain authoritative, including material-before-road phases. The
768MiB CPU,384MiB cold and512MiB World-tile GPU admission are unchanged.

Private resource headers are included by the existing actual Ready-family CPU
getters before installation; a compile-time bound keeps each Bank header within
1KiB. Near's existing3MiB staging and the selected64KiB header allowances remain.
No additional persistent CPU image or permit is claimed. Shader assembly and
GPU/Queue preparation stay in the existing prepaid cold phases through actual
acknowledgement; error scopes retain their LIFO order. Device loss reconstructs
the same CPU-owned current pose bank without advancing Game or replacing Scene.

GLES has a16-slot combined image/sampler map. Focused actual complete-shader
checks validate WGSL, emit WebGL ES300 vertex/fragment entries and check the
union of reflected image/sampler associations. This includes the existing
atmosphere/material and new environment bindings, not only the vertex textures.
No slot-fit claim is inferred from counting binding declarations. Native storage
shader constructors remain the original public variants.

The existing ordinary route now requires `road_transport="rgba32uint"` on GL2
and actual pose texture bytes; the storage WebGPU route requires its fast path.
The same values and current owner/body must survive paused GPU recovery:

```
node scripts/rust-browser-smoke.mjs --webgl2 --source-world --materials --detailed --rapier --owned=suv --source-saves --recovery --settings
```

The existing selector also admits the genuine formed and saved bus profiles;
their current whole model/Source-save and E-return checks are retained. No new
scenario framework or geometry corpus is added. Device execution, appearance,
joint-profile fit and serialized performance remain Root-owned gates. Parsing or
GLSL generation is not WebGL2 completion, and there is no speed claim. Heavy/
service/two-wheel classes, scheduled passengers/living world, audio/mobile and
full browser parity remain required.

## R63 actual Bus cold-to-retained repair

WebGPU receipt `1796435976801-30892` failed before publishing `__rust` with
`Source material retained CPU credit`; it remains failed. The complete material
fetch had finished, but its384MiB cold permit was still held while a second
permit attempted to charge those same completed pixels plus4MiB metadata.
The Bus model/catalogue made this redundant handoff refuse. The old receipt has
no cache-counter totals, so no complete historical used-byte value is claimed.

After the actual fetch future returns, all encoded input Vecs, decoder/scan
scratch and child futures are gone. Only the completed `Prepared` pixels remain.
The loader checks the actual target's `retained_bytes()+4MiB` and same-cache
owner against that existing permit, then monotonically shrinks the SAME permit
into `MaterialHold`. Pixels drop before their retained permit on cancellation
or retirement. There is no uncharged gap, new reservation, hidden copy or cap
increase. The original canonical decode recorded124,008,496B pixels; runtime
uses the current target's actual getter, not that historical header size.
Existing `material_cpu_bytes` reports the transferred charge. Every following
GPU/cold/page allocation still passes its existing real credit gate; later joint
admission and the ordinary Bus device rerun remain required.

## R64 posed-lamp GLES depth access

The actual R64 GLES writer refused WGSL `textureLoad` on a depth texture. The
pinned wgpu GLES backend has the same restriction; this was a real active Source
lamp receiver, not an accepted device result. That failed receipt stays failed.

A single shader-creation adapter now lowers that exact immutable posed-lamp
recipe on browser GLES only, including the identical no-normal mist receiver.
It uses G3 binding18, a nearest `CompareLessEqual` sampler, at the same clamped
texel centres. Comparison computes the original `step(reference, depth)` result;
all16 taps, weights, /9 normalization, source-slot bounds and normal/position
bias stay intact. The Source lookup/frozen WGSL files remain unchanged. Native
and browser WebGPU pass their original shader through, retain linear sun
sampler14, and alias that existing object in the unused new binding.

Browser GLES adds one sampler object and at most64B of retained optional-handle
metadata inside the existing4MiB Source material allowance (compile-time bound).
There is no new texture, buffer, Queue upload, per-frame allocation or clock.
Layout construction adds one stack entry to each existing descriptor array;
both current and fallback atmosphere binds include it. Binding count19 and the
conservative aggregate sampler requirement10 are checked against actual device
limits. Existing World texture/buffer GPU charges and512MiB envelope stay fixed;
opaque driver sampler overhead is subject to the same API allocation/error scopes
as existing samplers and is not reported as measured texture memory.

The existing actual-road shader test now names family/stage/entry errors,
processes overrides and compacts each selected entry exactly as pinned GLES does,
and checks the actual combined image/sampler union using original resource
bindings across stages. It covers legacy/atmosphere near cars, formed Coupe,
formed Sedan, Bus and the mist receiver. Native/WebGPU source behavior and pose
ABIs are unchanged. Authoritative GLSL execution and actual GL2/Bus joint-profile
device acceptance remain Root gates; this repair alone is no completion claim.
