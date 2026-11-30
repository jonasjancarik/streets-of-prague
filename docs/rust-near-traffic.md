# Ordinary near traffic pages

The first near-traffic slice uses the source's actual intermediate close pages:
`prepareStreetCar` calls `bodyGeometry(type, undefined, true)` before the denser
formed body finishes loading. All eight ordinary classes retain their real
body, model-specific wheel assemblies/mounts, cabin, closed underside, glazing
and source paint/hinge/lamp/plate markers. It does not reuse the foreground hatch
for another class. The original `PreparedTrafficBodies` remains the far and
overhead geometry. The later formed coachwork and full vehicle materials remain
separate work, not invented detail in this cache.

Generate the optional working cache from the actual current source and assets:

```powershell
node scripts/rust-generate-near-traffic.mjs
# Optional explicit output path is the first argument.
```

The default is `.codex-attachments/cache/near-traffic-v1.bin`, ignored local data.
The generator executes the actual TypeScript builder, Three geometry and GLB
loader on CPU. It launches no browser/GPU and changes no public source asset.
The native game receives only the prepared binary, never a JavaScript runtime.
Generated provenance records Three revision, source/generator hashes, original
cars.glb hash, payload hash, actual classes and complete solid/glazing ranges.
Source-code pins are migration diagnostics; the runtime authenticates the actual
cars.glb input and complete cache checksum. Changed source should regenerate the
cache as part of reconciling the port ledger.

`models::near_traffic::PreparedNearTraffic::decode(cache, cars_glb)` checks the
versioned 64-byte little-endian header, complete SHA-256, metadata/payload sizes,
source stage, actual cars.glb SHA and all eight class/range/mount/cabin budgets
before allocating geometry. A 52-byte vertex contains position, normal, linear
color, hinge and painted marker; indices remain u32. Every primary triangle must
belong to its actual opaque or glazing range. Finite attributes, exact computed
bounds and index ownership are then validated. The immutable CPU owner is
independent of CityActorId gameplay leases and of renderer/device ownership.

The current cache is 8,710,262 bytes, with 8,704,052 bytes of geometry. Expanded
geometry and encoded input each have a 16 MiB cap; metadata is capped at 256 KiB.
Input is borrowed, so CPU preparation can overlap input+output; these are logical
owned-payload bounds, not a process-RSS or JavaScript-generator scratch claim.
The host retains one CPU Arc for GPU recreation, and can release cache input
after decode. Preparation is optional: absent/rejected data retains the far bank.

Focused actual-source checks can be run after generation:

```powershell
./scripts/rust.ps1 test -p sop-world --test near_traffic --locked --offline -- --include-ignored --nocapture
```

The CPU tests cover all eight distinct models, complete groups, wheel/cabin
markers, source identity, malformed sizes/ranges, indices and nonfinite values.
They do not qualify a live near draw. Root integration owns ordinary TPV/eye/
overhead traffic checks, source camera-distance LOD, real wheel motion, fallback
removal without double draws, and actual device recreation. Drivers, formed
replacement, full reflection/weather/dent/local-lamp behavior and performance
remain explicit until their real consumers are integrated.
