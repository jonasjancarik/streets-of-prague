# Source signal-head CPU assets

This is a cold immutable asset bank, **not** placement, timing or rendering.
Root owns the shared model export, actual mapped/surveyed poles, height,
phase/visibility and renderer wiring. No road/support result is invented here.

Native cold loading now prepares the embedded bank beside the other retained
world assets, and keeps its immutable owner across GPU recovery. Geometry readiness,
logical CPU bytes and errors appear in `signal_heads` status. This preparation
alone does not qualify signal-head draws. The native application now connects
placement and the retained GPU bank; actual GPU/visual acceptance remains separate.
The native all-target Clippy check passes with the real shared model export and
application loader.

`scripts/rust-generate-signal-heads.mjs` executes the actual geometry/material
statements from the `Signals` constructor and actual `signalOptics.ts` functions
with installed Three r187. It invokes actual `worn`, `GALVANISED` and `POLE_WEAR`.
The two atlases are Source typed-array pixel loops: no canvas, browser, GPU,
network, model substitute or external image/font is involved. Node checks
compare fresh output with the committed decompressed artifact and verify
determinism, original groups, hoods/rims, material domains and distinct man icons.

## Ordinary startup delivery

`rust/assets/signal-heads-v1.bin.gz` is **30,231 bytes**, embedded through
`PreparedSignalHeads::prepare()`. No additional runtime file, flag or fetch is
needed. `rust/assets/signal-heads-v1.json` is the readable provenance/part/material
descriptor. The decoder accepts this canonical asset only, with bounded
decompression; it does not silently accept old or unknown recipes.

- Decoded: **266,474 bytes**, SHA-256
  `836664c4539799700f343ff8ae9f9aa601ca6f0b3f69883338b5fc2e9e1344b5`.
- Gzip SHA-256:
  `7d6b313869baff0404675027becf51462c90555159804821ab1de1722a0b5427`.
- Source pins: signals.ts, signalOptics.ts, wear.ts, lamps.ts, generator and
  actual Three merge utility. Text fingerprints normalize CRLF→LF so Windows
  checkout line endings do not change asset identity. No absolute host paths.

Source is the existing project-owned implementation under the repository's
AGPL license, with Three's primitives/merge utility under its retained MIT
notice. No map/survey placement data or third-party artwork is baked here.
Keep the existing project/Three credits and packaging notices; this provenance
record does not resolve broader release/corresponding-source obligations.

Prepare a fresh review artifact (parent must exist; existing outputs refuse):

```powershell
New-Item -ItemType Directory -Force .codex-attachments/signal-assets
node scripts/rust-generate-signal-heads.mjs --out .codex-attachments/signal-assets/signal-heads-review.bin.gz
```

A reviewed Source change updates the committed carrier and decoder size/hashes
together. The generator never overwrites canonical files or shared public data.

## Stable asset contract

Original **Y-up / +Z facing** and local offsets remain unchanged. The pole is
the actual six-sided 3.1m cylinder. Housing heights and lens setbacks are already
in the geometry; the renderer must not add them twice. Lenses retain local y=0
and receive their actual Source per-lamp offsets from the later instance owner.

| `Part` | Vertices | Indices | Material |
| --- | ---: | ---: | ---: |
| Pole | 40 | 72 | 0 |
| OverviewCarHead | 144 | 216 | 1 |
| OverviewCarLens | 77 | 300 | 2 |
| OverviewPedHead | 48 | 72 | 1 |
| OverviewPedLens | 24 | 36 | 3 |
| StreetCarHead | 582 | 2,520 | 1 |
| StreetCarLens | 26 | 72 | 4 |
| StreetPedHead | 404 | 1,704 | 1 |
| StreetPedLens | 26 | 72 | 5 |

Position3/normal3/UV2 float32 streams use **32 bytes**, with global u32 indices
and **baseVertex 0**. Original groups are retained (three pole side/cap groups,
six overview pedestrian box groups, empty elsewhere). Each mesh uses a single
material as in Source; `Group.material_index` is authoring metadata, not an index
into this bank's material array.

Materials 0/1 are PoleLambert/HeadLambert, with actual linear colors, wear and
required LampLit hook; 2/3 are overview CarBasic/PedestrianBasic without maps;
4/5 are street versions with real atlases. Other material flags are retained.
The Source on/off RGB palettes retain green/amber/red ordering. This bank does
not choose a phase, instance color, or claim a native shader implementation.

Car atlas: **128×128 RGBA8**. Pedestrian: **256×128 RGBA8**, 196,608 bytes total.
NoColorSpace is the empty Source string; data is opaque grayscale, flipY=false,
linear magnification, linear mipmap minification, clamp-to-edge. Pedestrian
Source UV uses `(uv.x + gl_InstanceID % 2) * .5`: even is standing, odd walking.
Texture format/sampler flags and `PedestrianColumns` hook are explicit records.

The new leaf `models/signal_heads.rs` exposes `PreparedSignalHeads::{prepare,
decode,identity,owns,vertices,indices,mesh,atlas,provenance,retained_bytes}`.
`Identity` is a private Arc token with `same_asset`, not an actor/GPU identity.
`mesh(Part)` returns checked spans/bounds/groups and its material index;
`atlas(Atlas::{Car,Pedestrian})` returns texture metadata + borrowed RGBA bytes.
Root adds `pub mod signal_heads` in the shared models module after integration.

Encoded cap 256KiB; decompression stops at canonical decoded size+1; header
metadata cap 64KiB, vertex/index caps 16,384/65,536. Hashes, complete spans,
source pins, material/texture domains, finite unit normals, local mesh indices,
bounds and opaque grayscale pixels are checked. Retained vectors plus an 8KiB
conservative fixed-metadata reservation stay below 300KiB; temporary decompressed
bytes, normalization scratch and outputs overlap during cold preparation. No
per-frame allocation, I/O or resource creation is added by the bank.

## Focused checks and remaining integration

One actual-source Node check and two Rust asset/carrier checks pass; strict
affected Clippy and the wasm32 shared carrier check pass. No optional cache,
window, renderer/device, game instance or performance run was needed:

```powershell
node --test scripts/rust-generate-signal-heads.test.mjs
./scripts/rust.ps1 test -p sop-world --test signal_heads --locked --offline
./scripts/rust.ps1 clippy -p sop-world --test signal_heads --locked --offline -- -D warnings
./scripts/rust.ps1 check -p sop-world --test signal_heads --target wasm32-unknown-unknown --locked --offline
```

The next observable integration is actual Source car/pedestrian heads/poles at
the surveyed Prague signals, readable in TPV/eye and overhead with real timing.
Native glow/flare, mirrors, loose/knocked poles and shader wear/light-map readiness
remain separate; this asset checkpoint makes none of those claims.
