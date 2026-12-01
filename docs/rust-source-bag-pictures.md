# Source ground and carried bag pictures

This is CPU geometry availability for the Courier prerequisite. It does not
enable a job, carried state, world placement, actor, rendering or interaction.
Root owns those consumers and their ordinary-control/GPU checks.

The additive API is
`PreparedParts::bag_picture(BagColour, BagPose) -> &BagMesh`, with
`BagPose::{Ground, Foot}` and the actual Core
`driving::cycle::bags::BagColour::{Courier(CourierColour), Parcel}`. The colour
and pose types are also re-exported by `models::cycles`. Existing `.bag(colour)`
and crank APIs remain unchanged. The three ground courier meshes share the exact
same stored `BagMesh` as `.bag()`; only three foot courier pictures and two orange
parcel pictures are newly retained. A cloned `PreparedParts` shares all geometry
through its one immutable Arc owner.

`scripts/rust-reference-bag-pictures.mjs` executes the actual `src/car.ts`
`boxGeometry(kind, colour)` using the installed Three r187 CPU implementation.
It generates all four Source colours (`#d70f64`, `#2fbf71`, `#0a9fdc`, and the
parcel `#f2a51a`) in both `ground` and `foot` poses. The original factory applies
the body/lid dimensions, rotation, local offsets and SCALE 1.35 exactly once.
No handmade box replacement, life-size rescale, floor clamp or new attachment
offset is introduced. The Source ground bag extends slightly below its origin;
the carried geometry already includes its offset behind and above the walker.
Both facts are preserved. Consumer transforms must use the actual Source bag
world/back origin and heading without adding these baked offsets a second time.
The Source material is vertex-coloured Lambert, with no texture and painted=0.

The separate embedded `rust/assets/bag-pictures-v1.bin` is **18,068 bytes**,
SHA-256 `2b9cb3d36a3a65f9d39589d30f69c978f5d430d139ea407560c3d58e7d349a0a`.
SOPBAG01/version 1 contains seven relative source hashes, eight ordered records
of 48 vertices/72 indices at 40-byte stride, and a final SHA-256. The JSON manifest
records actual Source bounds, per-record hashes, raw colour/pose, material and
Three identity. The generated Rust descriptor pins the whole bank and source
hashes. The decoder validates exact bytes/header/provenance, records, finite
attributes, linear colour ranges, painted=0 and index bounds before publication.
It compares duplicate ground records against the legacy prepared meshes, then
retains only the five new records. No runtime JS, network, file read, asset path,
launcher flag or extra renderer resource is required to prepare them.

`cycle-parts-v1.bin` and its JSON/descriptor are unchanged. Its binary remains
SHA-256 `76a24879ddc99b68fd72b831e6a39afbe16b6bc2cc654f50df3c2259dc84d9ed`.
The exporter asserts legacy identity and existing record hashes before writing,
and compares both old files again afterwards. `--check` recomputes Source output
and compares binary bytes and generated text (allowing only CRLF/LF checkout
conversion), without writing. Source project/Three credits
remain the existing ones; there is no newly downloaded model, texture or licence.

Preparation budgets include both immutable encoded banks, all eight unique bags
and the crank (408 vertices/612 indices), conservative simultaneous stack/copy/
Arc overlap and bounded decode work. Existing `Limits`/cancellation return typed
refusal with no partial owner. Accessors allocate nothing and do not advance a
clock, RNG, simulation or visual owner.

The complete shared parts owner reports **18,472 retained bytes**. Its cold
admission charges 25,676 encoded bytes, a conservative 102,028-byte preparation
peak and 86,412 work units. Existing default limits are unchanged.

Focused CPU commands (existing offline toolchain/environment):

```powershell
node scripts/rust-reference-bag-pictures.mjs --check
cargo test --manifest-path rust/Cargo.toml -p sop-world --lib models::cycles:: --locked --offline -- --nocapture
cargo clippy --manifest-path rust/Cargo.toml -p sop-world --all-targets --locked --offline -- -D warnings
```

Checks cover all eight actual Source record hashes/bounds, nondegenerate indexed
triangles and unit normals, unchanged legacy/crank attributes, shared storage,
limits, cancellation and corrupt/truncated refusal. This is not a numeric scene
corpus or a visual Courier qualification. The initial local generator attempts
exposed static-import ordering and ancestor-resolved Node module paths; neither
altered old assets. Their logs remain alongside the successful source check.
All six focused cycle/parts tests pass, as do the actual Source `--check`, strict
World all-target Clippy and formatting/whitespace checks. The first Clippy run's
test-only constant-chunk lint was corrected to array chunks; no geometry changed.
