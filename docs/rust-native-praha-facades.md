# One authentic Praha TIN façade tile

This checkpoint prepares tile52_61 around the actual Taxi start
(-4191.708683118932,2248.0276864637276) on Praha's29November prepared data. It
does not export the whole map, change source assets, replace terrain, or admit a
GPU draw. Existing caches and frozen fixtures remain untouched.

```powershell
node scripts/rust-prepare-facade-route.mjs --data public/data/praha_now --out .codex-attachments/cache/praha-facade-start-tin-v2 --tile 52_61 --point=-4191.708683118932,2248.0276864637276 --budget-mib 16 --groups 24
```

The output directory's `v2` distinguishes local preparation attempts; the binary
format remains **SOPFACA1/version1**. The exporter now accepts either `--point X,Y`
or `--point=X,Y`. The first diagnostic invocation used the latter before support
was added, produced zero groups at its default point, and is not the start cache.
That local diagnostic is preserved separately.

For a manifest-listed TIN tile the tool requires the actual encoded TIN payload,
format1 source decoder, installed original Delaunator5.1.0/Constrainautor4.1.0,
and source `buildTin`. It gives the actual `TinMesh` to the unmodified extracted
worker's `groundAt`; source `tinSampler` owns terrain sampling, including its
original labelled-lattice fallback outside the mesh. Missing data, unsupported
format or unavailable implementation fails; it never becomes a flat/lattice TIN
substitute. Source `skyView` itself uses the lattice, which remains unchanged.

The new cold helper checks exact TIN header/layout, tile bounds, side/line counts,
y deltas and vertex references before source decoder allocations. Encoded and
inflated input caps are16MiB; points65536, extra heights262144, lines65536 and
line indices262144. These bound inputs/output structure, not arbitrary-input
Delaunay work, process RSS or every internal JavaScript temporary. This checkpoint
qualifies the actual versioned payload. It records source/dependency hashes,
Node/Three versions and actual mesh counts. Original source constraint losses
are retained and reported, not silently repaired.

The final local cache has20 complete source groups,41 original IPR parents and
77609 primary triangles, including all17 surface kinds. Encoded size16776848B;
SHA256 `2256fa50bbf449c14787353e5d3fa4fc3bf8889aa9b3eafde65f0c9bb8bed047`.
The native decoder accepts the existing geometry/parent identity and builds66
typed family chunks. Retained cache bytes22122484; family stream bytes6430528,
family retained bytes7724928; remaining mesh capacity6900300B. These line items
are not a complete world/renderer peak-memory claim.

The actual source TIN has6683 points,13156 triangles,2879 kept/28 lost constraints
and455936 typed mesh bytes. Encoded32523B, decoded64723B. Its encoded input key is
`tiles/52_61.tin.bin.gz`, SHA256
`52ec65308a2b9a917533e7dce19822bf4b51413e5d7403d8fe9a82a1c3bc0511`.
That key is added to the existing `input_hashes`; decoded/source implementation
details live in `profile.tin`. No cache schema change is required.

Root owns the small runtime check: use TileBytes' actual `self.tin` encoded bytes
with `prepared.check_input("tiles/<i>_<j>.tin.bin.gz",tin)` before family adoption.
Optional cache failure must retain the complete coarse tile. The observer now
permits a non-Újezd cache only after the separate pre-launch consistency check
below; it does not weaken the native geometry or readiness checks.

## Broader-map observer authentication

Pass the cache directory with `--facade-cache=DIR` to the existing owned-car
observer. For a non-Újezd map, it requires a nonempty actual cache for the genuine
seed's initial tile. Before either child launch it checks SOPFACA1/version1,
payload length/reserved/padding/SHA256, selected area/build/size/origin/bounds/ref,
tile JSON, original IPR count/decoded SHA and every recorded input byte hash,
including the actual required encoded TIN. Neighbor JSON inputs are checked too.
The cache and source inputs must remain identical between the two launches.
The old optional Újezd path remains unchanged.

The check is bounded to64MiB cache/individual source inputs,32 input entries,
128MiB aggregate encoded inputs,64KiB metadata and64MiB IPR inflation. It accepts
only the existing index/tile input path shapes. This is data consistency, not a
signed asset or whole-directory certificate; native validation and GPU readiness
remain required. The receipt includes `facade_cache_proof`, its exact file SHA and
the observer helper hash, explicitly marking geometry/GPU readiness false.

Check the actual artifact without launching:

```powershell
node scripts/check-rust-facade-cache-auth.mjs --data=public/data/praha_now --cache=.codex-attachments/cache/praha-facade-start-tin-v2
```

The local source file for Root's copy is:
`C:/Users/janca/projects/streets-of-prague/.claude/worktrees/rust-presentation/.codex-attachments/cache/praha-facade-start-tin-v2/tiles/52_61.facades.bin`.
Copy only that file into a fresh `<cache>/tiles/52_61.facades.bin`; verify its
16776848B length and SHA above. Pointing `--facade-cache` directly at the existing
lane cache directory also avoids any copy. These local generated files remain
ignored working data. Root's next actual captures must judge TPV/foot-eye detail
and normal-overhead readability; no appearance claim follows from this check.

CPU checks (local cache path is explicit; no data is committed):

```powershell
node scripts/check-rust-facade-tin.mjs
$env:SOP_FACADE_TIN_CACHE=Join-Path $PWD '.codex-attachments/cache/praha-facade-start-tin-v2'
./scripts/rust.ps1 test -p sop-world --test facade_tin_route --locked --offline -- --nocapture
./scripts/rust.ps1 clippy -p sop-world --test facade_tin_route --locked --offline -- -D warnings
```

They verify the wrapper against direct source arrays, real start sampling,
off-mesh labelled fallback, malformed inputs, encoded TIN hash rejection and
complete-parent native family preparation. The opt-in Rust test does not qualify
data when its environment variable is absent. Live TPV/eye/overhead views and
all-or-fallback publication remain Root's serialized integration checks. Auxiliary
frontages/clutter and optional road/ramp/kerb inputs remain the existing explicit
presentation gaps; coarse roofs and unselected parents stay available.

## Connected native views, 1 December

Frozen executable `3bef140a…74a2` (source `7241d5a3`) adopts this authenticated
cache on the real Praha map. Receipt
`docs/evidence/rust-praha-facade-views/1796125032545-27848` passes cold TPV,
genuine pedestrian eye, a sideways eye view and normal overhead, Source save
validation and clean exit. All four images were reviewed. Windows, shopfronts,
plinths and wall details are visible at street height; roofs and coarse building
coverage remain intact overhead. The eye camera is 1.45–1.95 m above real support.
All views retain 20 groups / 41 parents without family errors. Street atlas draw
counts are 6, 4 and 12; overhead uses the existing coarse LOD with zero fine draws.

The earlier receipt `1796124954660-40036` remains failed: its observer incorrectly
required fine atlas draws overhead. Only that observer assertion changed; the
native LOD and four reviewed images were preserved.

The same binary and authenticated cache also complete the ordinary Physical
Taxi fare in `rust-taxi-smoke/1796125081930-42948`, including save/reload and GPU
recovery; all 17 images were reviewed. This qualifies one prepared starting tile,
not detailed coverage of the whole route: the Karlovo destination is still coarse.
Cache consistency and these views do not establish full appearance parity,
real-time performance, audio quality or stage completion.
