# Portable Windows preview

The current [full Native input profile](rust-native-full-package.md) reuses this
same PE/manifest/identity flow with the finite full asset catalogue, complete
prepared service inputs, separate original transport data, and an explicit
country coverage boundary. `--dry-run` validates and hashes the complete plan
before any output directory or copy. Existing preview profiles below remain
available; historical artifacts do not imply current full-port qualification.

## Complete bus input support, 4 December

An explicit custom bus launcher can now package the same canonical 13,383,676 B
bus/minibus geometry and 1,523-caption bank used by the accepted native service:
pass `--bus-model-cache <bus-service-v1.bin>` with the actual near-traffic bank.
Its spec row enables `--buses --police` and declares `busService` plus the
existing police/cycle/crowd closure. The generated launcher supplies both
package-relative `--bus-model-cache` and `--departures "public\data\praha"`.
Build and verify authenticate the complete canonical bank, actual commercial
driver donor and exact 602-direction Praha catalogue. Every timetable shard
actually declared by that catalogue must exist, fit the Native read bound and
contain valid JSON; each identity is recorded and rechecked. This source catalogue
declares no external timetable shards, matching the runtime's existing fallback;
the packager does not manufacture schedules or reinterpret their semantics.

The finite preparation list expands from eight to nine known kinds. Existing
preview launchers retain their scope. Native timetable decoding, real bus travel,
all-stop sign-bank packaging, a full extracted distribution and clean-machine
release remain separate recorded gates. This change only makes the already
integrated bus inputs portable; it does not mark those wider gates complete.

Latest checked local artifact: [564d streets preview](#564d-streets-preview-1-december),
including the current masonry and metalwork materials. Earlier artifacts and
failed receipts below remain historical evidence.

This packages an explicitly supplied native executable, local map and the runtime
assets used by the two offered launch profiles. The player extracts the whole
folder and opens `play.cmd`; no Cargo, Node, Python or server is needed to play.
`play-city-life.cmd` additionally enables the current traffic, civilian and cycle
preview. Physical is the only handling mode. This is an internal preview packaging
checkpoint, not a platform release or a claim that the full port is complete.
Optional [prepared inputs](#optional-prepared-inputs) add source facades and the
near-car bank; without them the package is an explicit base preview.

Both launchers use relative packaged paths and create a writable `profile` beside
the executable. Saves, settings and `last-run.log` stay there. Existing profiles
are neither read during packaging nor included in the archive. Keep the whole
extracted folder together; use the game's pause/Saved Games menu or
`play.cmd --resume auto` to load a save. Esc opens the pause menu and F10 opens audio
settings. Sound starts normally; `play.cmd --mute` uses the existing silent mode.
The world is local. Optional internet radio requires its ordinary station access.

## Build and verify

Packaging requires Node on the developer's Windows machine and an already-built
x64 executable. It never builds, downloads or runs the game. Use a fresh output
under an existing real directory; an existing output or archive is refused.

```powershell
node scripts/rust-package-windows.mjs build `
  --binary 'C:/path/to/already-built/sop-native.exe' `
  --public 'C:/path/to/streets-of-prague/public' `
  --data 'C:/path/to/streets-of-prague/public/data/ujezd_now' `
  --out 'C:/preview/Streets of Prague (preview) & 1' --zip
# optional, before --out:
#   --facade-cache 'C:/path/to/facade-route-cache' --near-traffic-cache 'C:/path/to/near-traffic-v1.bin'

node scripts/rust-package-windows.mjs verify 'C:/preview/Streets of Prague (preview) & 1'
node scripts/rust-package-windows.mjs imports 'C:/path/to/already-built/sop-native.exe'
node --test scripts/rust-package-windows.test.mjs
```

`--zip` uses the existing Windows `tar.exe`; it is optional. The folder itself is
the runnable artifact. Verification is a developer CPU operation and does not
launch the game. Mutable contents of a real local `profile` directory are ignored;
a junction/symlink profile is refused. Hashes detect ordinary corruption, not an
attacker replacing both files and their unsigned manifest.

`package-manifest.json` records per-file SHA-256, byte counts/roles, executable
identity, actual PE imports, declared launchers and map index/build identity.
It also records the exact packager/script-spec hashes. The payload list excludes
the manifest itself and the later mutable profile; the separately reported ZIP
hash covers the complete archive, including the manifest.
Source locations in the developer binary are reported as counts without copying
the matched paths into the manifest. `--strict-source-paths` additionally refuses
such a binary before creating output. The supplied developer executable still
contains Rust diagnostic source locations; remapping belongs to a later release
build. No executable bytes are patched. An optional full 40-digit
`--source-commit` is a caller claim, explicitly unverified against the executable;
its SHA-256 is the actual binary identity. There is no native `--version` command.

## Runtime inputs and bounds

[Runtime asset groups](../scripts/rust-windows-runtime-assets.json) were audited
against `sop-app::mvp`, native startup/audio/ambience/tram/crash/crowd readers and
the world tile readers at `3c94eff2`, and re-audited at `abe08591` (no new
unconditional reads; the five facade material textures are read only with
`--facade-cache` and `--source-atmosphere`). The package contains source models and their
embedded textures, the foreground/NPC Rocketbox model/clip/action banks, tunnel
textures, cloud bank and the actual recording banks. Procedural cycle parts and
shader/lookup programs are compiled into the executable. Jiff's Prague timezone
database is bundled by its existing `tzdb-bundle-always` feature.

The selected public map directory is copied byte for byte, including its optional
map-wide evidence. Its format 2 index must have 1–16,384 distinct tile IDs. Closure
checks require every tile's metadata/height payload, declared IPR, TIN and level
payloads, plus the real footfall density files and map-side `lines.json`. The
streamed city-life mission worker reads that last file through `--data`, then
adds Source named destinations compiled into the executable; it is not read
from the public asset root. The check verifies presence and
identity; it does not replace the game's GLB/audio/terrain decoding or readiness.
The launchers do not offer stop-sign caches, external departures data, services
or other unqualified command profiles. Extra manually supplied command-line flags
are outside the packaged profile's closure contract.

## Optional prepared inputs

Two runtime preparations generated from public inputs may be supplied explicitly.
Nothing is discovered from a developer cache; omit both for a base preview, which
the package README, manifest gaps and launcher text state plainly.

| Packager option | Packaged as | Native option | Launchers |
| --- | --- | --- | --- |
| `--facade-cache <dir>` | `assets/native/facades/tiles/<i>_<j>.facades.bin` | `--facade-cache` | both |
| `--near-traffic-cache <file>` | `assets/native/near-traffic-v1.bin` | `--near-traffic-cache` | `play-city-life.cmd` |

Launchers pass them as package-relative quoted paths after `pushd`, only when
packaged; `--near-traffic-cache` needs `--traffic`, so `play.cmd` never gets it.
Prepared facades also ship `street-plaster`, `shop-displays`, `reflections`,
`facades` and `facades-mask` WebPs, read by the native stone/display/window path.

Before any output exists, each input is read whole and checked the way the
native readers check it, against the map and `public/cars.glb` being packaged:

- Facade directory: only `tiles/<i>_<j>.facades.bin` for tiles in the index; any
  other entry, link or forbidden name refuses. Each file needs `SOPFACA1` v1,
  length/reserved fields, payload SHA-256, map area/build/size/origin/bbox/IPR
  reference, tile and box, IPR triangle count and decoded IPR SHA-256, and every
  recorded `input_hashes` file (index, own tile and its neighbours) must be the
  packaged byte. Group records must close exactly at end of file.
- Near-car bank: `SOPNEAR1` v1 with 8 classes, whole and payload SHA-256,
  `sop-near-traffic-v1` source stage, the five source pins, the eight classes in
  source order with bounded ordered spans, and `cars_sha256` equal to the
  packaged `cars.glb`.

Metadata with host paths refuses. The manifest records each preparation's
identity; `verify` re-derives it from the packaged files. These are CPU format and
identity checks; the game still decodes the geometry, and GPU presentation is
qualified separately. Prepared facades cover only the tiles supplied; other tiles
keep coarse buildings. A fresh profile is created by the game on first run; a
user's own compatible save uses the game's ordinary admission.

Enumeration streams directory entries and admits at most65,536 entries per input
tree, depth8,65,536 output files,512MiB per file and4GiB total packaged payload.
Runtime-spec lists and manifest input are separately bounded. Whole-file reads,
JSON parsing and PE/string diagnostics have transient memory overhead; these are
CPU tooling limits, not an allocator/RSS bound or a runtime performance result.
Input/output overlap, traversal, reserved Windows device names, input links and
parent junctions are rejected. Missing inputs and complete output-name/size
conflicts refuse before output creation. A later source mutation/copy failure
leaves its failed fresh folder for inspection; there is no delete/merge/retry.
Shared inputs must remain immutable during packaging.

Required static and delay imports must be in the explicit Windows system/API-set
classification. Unknown, VC/MinGW-runtime or driver imports refuse rather than
copying arbitrary DLLs. No system DLL or GPU driver is redistributed. String DLL
references are diagnostic and cannot prove the complete dynamic LoadLibrary
closure. Windows 10/11 x64 and a working supported GPU driver remain device gates.

The package includes the existing AGPL, asset/audio/Rocketbox credits, and local
Three/Chromium/Skia/V8 derivative notices. It is not a public release: complete
Rust dependency licence aggregation, corresponding-source/reproducible-build
delivery, source-remapped binaries, signing/SmartScreen and clean-machine platform
validation remain release work. Nothing is published or installed by this script.

## CPU receipt and provenance

The initial three-file draft was authored in this isolated worktree by Claude
CLI 2.1.332 using `--model opus --effort high` (resolved `claude-opus-5-5`), then
stopped at its account quota. It was not retried. The original draft snapshot,
CLI transcript, original 171-file package and failed checks remain under local
`.codex-attachments`; subsequent completion reviewed the source readers, tightened
containment/enumeration/verification and corrected launcher instructions/tests.

The completed CPU build and ZIP extraction each verify 171 payload files plus the
manifest, 51,728,551 payload
bytes, Ujezd's 25 tiles and index SHA-256
`d908d74d9ab9bdc0ca6be5816a6d41bd8235d0b3992f0fb0087ff4ce7edf7052`.
The supplied executable is
`7258b5f20c8040285c9bedf53db0b8deac1d70cd0cd2afcd04bfc92a5f9ac039`;
its 33 static imports match an independent existing LLVM `--coff-imports` inspection,
and it has no delay imports. Original Claude artifact SHA48d090… remains separate.
Focused tests exercise missing/corrupt assets, malformed manifests/PEs, source-path
diagnostics, Windows junctions, fresh-output refusal and success/error launcher
paths containing spaces, parentheses and `&`, using Windows utility stubs only.
Junction tests need the host permission to create owned temporary junctions.
Actual extracted-game launch, save/reload and GPU/audio validation are performed
separately by the integration owner under the device lock.

The extracted-preview receipt `1796079990628-12696` passes real `play.cmd`
walking, ordinary E/timed hatch entry, short Physical drive/braking, timestamped
local save, clean quit and the same launcher's `--resume` flow. This artifact's
native resume starts its entry animation;57 ordinary fixed steps finish it,
advancing its clock by0.95s. `play-city-life.cmd` also shows genuine moving traffic,
cycle draws and a real civilian. All three owned launcher processes exit0 with
observed cleanup. Five TPV/overhead captures were reviewed. Manifest and all171
payload files verify unchanged before/after, with only the local profile mutable.
The observer uses only package/System32/Windows on the game's PATH. This is a
local preview check, not clean-machine, signing, release-license or whole-product
acceptance, and the silent run does not qualify audio output.

This immutable artifact still contains binary7258b5f2… above; it predates the
later controlled Bike/Moto, Czech HUD and minimap integration. Failed launcher
observer receipts are preserved separately: the first did not recognize JSON
tracing port proof, and the second incorrectly expected an instant occupied
resume instead of that artifact's native timed boarding. Neither changed gameplay
or save data. A later source audit confirms TypeScript cold resume quick-seats
(`enterOrExit(quick=true)`); the old native Hatch timing is a remaining parity gap,
not evidence that TypeScript requires an animated resume.

Current source now uses the shared `Game::interact_quick` path for Hatch cold
restore, without advancing simulation time or starting GetIn. All 19 native save
checks and strict native all-target Clippy pass. Rebuilt native receipt
`1796083382135-31900`, binary
`4fa6d5b09be9e85fd1e6a6d232dea47909ef132df4a993364229862b2296bb59`,
passes immediate menu and fresh-process seating at the exact saved clock with
zero hidden simulation steps, then ordinary timed E exit and pedestrian Eye.
TPV/overhead/Eye captures are recorded; the eye view was reviewed. This muted
correctness run completes347 fixed steps with no readiness retries. The immutable
portable artifact above is unchanged and still needs rebuilding for this fix.

## Current preview (binary 59cb…)

Packager `e6e59267` built a schema `/2` package from the frozen executable
`59cb7f01f4f73bf5030f7316454cb3a9c8576505fc66eebaff2d11ded44d7a0a`
(33,004,032 bytes; claimed source `abe08591`, unverified), the public Ujezd map
(25 tiles, index `d908d74d…7052`) and both prepared inputs: facades for tiles
`2_1` and `2_2`, and the near-car bank `c9288e58…21fd9` tied to `cars.glb`
`516f7d0a…b6d7`. It holds 179 payload files, 130,292,227 bytes, plus the manifest
(`39250458…da59`). The ZIP is `e5272ada3530ce33fc9cc6257dbf71175221400c250e307994a59befba8e7df5`
(35,608,072 bytes). A fresh `Expand-Archive` extraction to a folder containing
spaces, parentheses and `&` verifies with identical files and manifest. The
executable has 33 system imports, no delay imports, and the same developer
source-location limitation as before. The packager performed CPU checks only;
the integration owner's separate device receipt is recorded below. The earlier
7258 artifact and its receipts above are unchanged.

Receipt `1796088507428-12152` passes the actual extracted `play.cmd` and
`play-city-life.cmd` launchers from a path containing spaces, parentheses and `&`.
The immutable 59cb executable walks, completes ordinary E boarding, drives and
brakes with Physical handling, saves through F5, quits cleanly and quick-resumes
the occupied car from the same package-local profile. The city-life launcher
connects real traffic, civilian and cycle presentation. Prepared facade draws
are present with zero fallback draws on the observed route. The packaged near-car
bank is ready; this short route's NPCs remain outside near range, so it does not
prove near-car drawing. All 179 payload files and the manifest verify unchanged
before and after. All three owned launcher processes exit 0.

Five TPV/overhead captures were reviewed: the avatar, car, building details, HUD
and minimap are visible. This muted correctness run batches 744 unchanged
1/60-second simulation steps (12.4 simulated seconds), with no readiness retry.
Its 206.7 ms of command time is test throughput, not frame-rate evidence. It does
not qualify audio output, a clean machine or release distribution. Source work
after `abe08591`, including saved-game summaries and tram wires, is not in this
versioned preview.

## Local launcher smoke

### Verified formed preview, 1 December

The new immutable `ffc07bc8…fb055` preview contains 182 payload files,
138,059,405 bytes and the three explicit preparations: two façade tiles,
near traffic and the exact formed-Sedan sibling. Its manifest SHA-256 is
`0fb2d5f2dba19e4e8e4493bc88f0e283ff530a63a55b03bd5836699d0c8d7eb7`.
The 37,932,588-byte ZIP is
`00a7afe608b4f40830d59c11be917b4384a62cd48c8827da5ab7e620d0f8d645`.
The executable was frozen after the actual route/Sedan checks recorded in the
port ledger; its source checkpoint is `cdfe0b46`. Earlier artifacts are unchanged.

Fresh ZIP extraction verifies the same closure. Actual launcher receipt
`1796092302148-47708` passes walking, ordinary entry/Physical driving, F5 save,
clean quit and occupied quick resume through the real quoted `play.cmd`, plus
moving traffic/civilian/cycles through `play-city-life.cmd`. The latter admits
the packaged formed family with matching CPU source and 8,103,016 GPU bytes;
its near-Sedan count is zero on this short route, so the separate repository
Sedan receipt remains the actual formed-draw evidence. All three owned launchers
exit 0; payload/manifest verify unchanged before and after. The test mutates
only its fresh extracted profile. It is muted correctness QA, not audio/FPS,
clean-machine or release qualification. Rust licence aggregation, signing,
source remapping and the other release gaps above remain open.

The integration owner can run the real extracted package, including paths with
spaces, parentheses and `&`, with:

```powershell
node scripts/rust-portable-smoke.mjs --package="C:/path/Streets of Prague (preview) & 3"
```

The package must have no `profile` directory. The script never deletes or replaces
an existing profile or payload. It verifies the complete package before and after,
launches its actual `play.cmd` through Windows `cmd.exe` with a narrow PATH,
confirms a dynamic control port from the package-local `profile/last-run.log`,
then walks, enters the original hatch using E, drives a short northbound section,
brakes, saves through the real F5 action, quits, and invokes the launcher again
with the resulting `--resume hand:timestamp`. It uses fixed 1/60-second simulation
steps with mute/5 Hz preview; it is not a timing or audio test. Optional
`--city-life` starts the packaged city-life launcher after the resume check and
checks genuine traffic movement/civilian readiness.

The exclusive game lock, owned cmd child/tree cleanup, bounded logs/deadlines and
fresh `docs/evidence/rust-portable-smoke/` receipts cover failures as well as
success. Captures check actual draw records separately from full status. Package
binary/manifest/claimed-source identity and observer script hashes are recorded;
the shipped executable is not rebuilt or replaced with the current source binary.
The observer supplies no external assets, caches, Place or spawn commands;
packaged prepared inputs reach the game only through the launcher text. This is local
preview QA, not release, signing or clean-machine qualification.

`node scripts/rust-portable-smoke.mjs --self-test` only checks CPU quoting/port
contracts and never starts a launcher or game.

## Optional complete formed Sedan input

The packager now accepts `--formed-sedan-cache=PATH` **only together with**
`--near-traffic-cache=PATH`. This is a packager option, not a native game flag.
It copies the exact prepared files to sibling paths
`assets/native/near-traffic-v1.bin` and `assets/native/formed-sedan-v1.bin`.
The city-life launcher passes only its existing near-traffic argument; the native
loader discovers the formed sibling automatically. `play.cmd` does not enable
traffic or claim this preparation. Omitting the option preserves the existing
base/pre-formed preview and does not add the Sedan-specific public assets.

This narrow profile admits the audited complete SOPFORM1 v1 cache SHA-256
`8ec245533c008218feb122498ddd08b701fd53c34d8c50cd335ee193f7186304`
(5,850,966 bytes; 84,006 vertices, 368,424 indices, 52-byte vertex layout).
The 16 MiB cache/256 KiB metadata caps, complete lengths, checksums, canonical
geometry hash, source-stage/provenance and decoded-view identity are checked.
A SOPNEAR1 ordinary pre-formed Phong bank cannot masquerade as this input.
Other complete-cache revisions need explicit requalification, rather than silently
widening this admitted profile.

The optional runtime-asset group includes the actual matching `cars.glb`,
`sedan-street.glb` and `sedan-upholstery.webp`. It checks their canonical hashes
and source caps (4 MiB per GLB, 512 KiB upholstery). Genuine instrument pixels
are embedded in the qualified executable; the packager does not substitute a
texture, inspect runtime instrument attachment or assert GPU readiness. Binary
and licence qualification remain separate gates. The manifest records relative
targets, exact cache/source hashes, counts and closure; verification re-derives
them from packaged files. It refuses a missing near dependency, missing/changed
source asset, wrong cache or mismatched manifest before accepting the folder.
Explicit invalid inputs refuse before any output folder is created. Existing
link/profile/credential/path checks and fresh-output policy remain in force.

After the integration owner supplies a **frozen, device-qualified binary**, use
the existing build command with these optional additions and a fresh output:

```powershell
node scripts/rust-package-windows.mjs build --binary="C:/qualified/sop-native.exe" --public="C:/source/public" --data="C:/source/public/data/ujezd_now" --near-traffic-cache="C:/prepared/near-traffic-v1.bin" --formed-sedan-cache="C:/prepared/formed-sedan-v1.bin" --out="C:/output/Streets of Prague (formed preview) & 1"
node scripts/rust-package-windows.mjs verify "C:/output/Streets of Prague (formed preview) & 1"
```

CPU validation uses the real cache and public sources with the existing harmless
Windows-system-PE fixture, not the changing developer game executable:

```powershell
$env:SOP_FORMED_SEDAN_CACHE='C:/prepared/formed-sedan-v1.bin'
$env:SOP_NEAR_TRAFFIC_CACHE='C:/prepared/near-traffic-v1.bin'
node --test scripts/rust-package-windows.test.mjs
```

All 20 packager tests pass with both actual caches supplied, including exact
formed closure, dependency/refusal/tamper cases, privacy, PE imports, junction
refusal and launcher path quoting. Windows junction fixtures require the same
local permissions as the existing suite. No new game package, ZIP, game/device
launch, browser, GPU run, build, download or release claim accompanies this slice.
At that component handoff the 59cb ZIP and its receipts were unchanged and no
new binary was used. The integration owner subsequently completed the separate
ffc0 artifact and launcher check recorded above; the earlier ZIP remains intact.

## Van, cockpit and sound-settings preview, 1 December

The next local preview freezes executable
`44d8edd9e344af443b2d86e1013471ff950738aeeae977193fcfb04c8eb07292`
from `5f3e0597fe3e315b50e482905e6c8200127a146d`. It includes the genuine owned
base Van, Hatch/Sedan native cockpit adaptation, ordinary language selection and
English/Czech sound settings with the source 0–200% range and visible percent
glyph. Van remains on the existing chase camera. The separate Van/Sedan lifecycle
and full streamed-route receipts are linked in their feature documents; this
launcher check does not claim that every class is naturally available in traffic.

Local ZIP: `.codex-attachments/portable-native-20261201-44d8/Streets of Prague (native 44d8) & Van.zip`.
It is 37,960,305 bytes, SHA-256
`184645e86e751ff27c4940aa363d645a80ac1efb64c00a4502404b2160d313f1`.
The 182 payload files total 138,147,469 bytes; manifest SHA-256 is
`eeb4a3b2e1da018877feb29a2cbe4122c02e989c323b0798bcaa1de637bde453`.
The same facade, near-traffic and complete formed-Sedan inputs are included.

Actual extracted-folder receipt
`docs/evidence/rust-portable-smoke/1796097861415-26096` passes real quoted
`play.cmd`/`play-city-life.cmd` launches from a fresh path containing spaces,
parentheses and an ampersand, with only packaged assets/profile and a narrow PATH.
Walking, ordinary timed E, Physical driving/braking, local manual save and the same
launcher's quick resume pass. All three owned launcher processes exit0 cleanly;
five TPV/overhead captures were reviewed. Manifest and payload verify unchanged
after play. This muted accelerated run is not audible/FPS, clean-machine or public
release qualification. Existing licence/source/signing/platform gaps remain;
older ZIPs and failed receipts are preserved.

## Optional offline Rust dependency notices

`--dependency-notices DIR` (also `--dependency-notices=DIR`) opts into the
[offline generator inventory](rust-windows-notices.md). It is a **packager**
option, never an invented game/launcher flag. Omission retains the existing base
preview behavior and its explicit missing-aggregation gap. Existing project
AGPL/credits, asset/audio provenance and Chromium/Three/Skia/V8 notice inputs
remain required and are copied independently; the optional inventory replaces
none of them.

Only after the integration owner supplies a new frozen, qualified executable:

```powershell
node scripts/rust-package-windows.mjs build `
  --binary 'C:/qualified/sop-native.exe' `
  --public 'C:/source/public' --data 'C:/source/public/data/ujezd_now' `
  --dependency-notices 'C:/prepared/windows-notices-integration-20261201' `
  --out 'C:/preview/Streets of Prague (notices preview) & 1'
node scripts/rust-package-windows.mjs verify 'C:/preview/Streets of Prague (notices preview) & 1'
```

The explicitly selected directory must be the complete generated bundle: its
`notices-manifest.json`, exact `INDEX.txt` and every listed text under `crates/`.
It must not supply a separate `Cargo.lock`. Before output creation, the packager
checks the closed inventory schema, Windows gnullvm/native target and collection
command, crate identities/public source URLs and checksum association with the
checkout lock, relative paths, copied byte counts/SHA-256, totals, missing-text
diagnostics and the index rendered from those records. It refuses extra files,
extra empty directories, linked roots/intermediate links/junctions, traversal,
Windows path collisions, private host paths or credential/config/profile/cache
names. No license prose is rewritten to make it pass.

The inventory lock hash must match the checkout's exact `rust/Cargo.lock` bytes
or the **same file with LF/CRLF conversion only**. This handles Git's Root versus
worktree line endings without regenerating or silently accepting a different
lock. The exact candidate whose hash matches is captured into the package.
Other whitespace/field changes or an unknown lock hash refuse. This comparison
does not prove that the supplied executable was built from that lock or graph;
the existing supplied-binary/source-commit qualification gap stays explicit.

Files are placed at `third-party/rust/` using only package-relative paths. This
contains the unchanged inventory, index and texts plus captured `Cargo.lock`.
The optional `dependencyNotices` object records their identity in
`package-manifest.json`, with file role `dependency-notice`; README-PREVIEW points
to the index. Every missing installed text is a separate **package.gaps** entry,
alongside the inventory's release gaps and an explicit no-compliance/no-binary-
proof statement. Normal `verify` re-reads the packaged bundle and captured lock,
reconstructs that identity and requires those gaps; changing only the outer
file hashes cannot conceal a changed notice or stripped review finding.

Limits add no runtime work: at most 8,192 text files / 32 MiB copied text, 1 MiB
per text, 4 MiB each for manifest/index/lock, 1,024 registry and 1,024 workspace
records, 8,195 packaged inventory files / 44 MiB total. The existing 20,000
directory-entry/depth-8/260-character path limits also apply. Source sizes are
admitted before notice-buffer reads, and original normal package count/byte
limits still apply. These are bounded payload admission limits, not a hard
bound on the developer Node process heap.

The read-only actual Root bundle used for CPU checks has inventory SHA-256
`d07a6b52735c4873ab2550ae11b0439cbe4b5bf54f4113c8fe74ce30de6d6332`:
267 registry crates + 5 workspace crates, **477 original notice texts /
2,306,644 bytes**, and **15 missing installed texts**. The packaged inventory is
480 files including index/manifest/captured lock. All 15 findings remain open,
including the Symphonia family and meshopt; public archive checksums/URLs do not
replace missing license text or authenticate the extracted files. Corresponding
source/build instructions, manual code/asset licenses, toolchain redistribution,
signing and release/platform qualification are still separate work.

Focused CPU checks reuse that bundle unchanged, with the established harmless
Windows-system PE/launcher fixtures:

```powershell
$env:SOP_DEPENDENCY_NOTICES='C:/prepared/windows-notices-integration-20261201'
node --test scripts/rust-package-windows.test.mjs
```

At this checkpoint: **21 pass, 2 skip, 0 fail** out of 23 checks. The two existing
formed-cache cases require their separately supplied real cache environment and
were not part of this notices run. The three new groups cover complete optional
inventory/legacy omission, tamper/oversize/path/private/extra/link refusals before
output, and independent verification despite altered outer hashes or removed
gaps. Windows junction fixtures require actual local link permissions; the
initial sandbox permission denial is retained, and the permitted CPU rerun
passes. The Root bundle was never modified or regenerated.

That component check did not build or package a game. The existing **44d8 preview**
and its qualified launch receipt remain unchanged; notices are not retroactively
claimed for it.

## Updated frozen 3bef preview, 1 December

The newer frozen executable is SHA-256
`3bef140afec7035039881f247b6083c46a9406ad6313d1e82a6355c698c874a2`,
from supplied source `7241d5a3f1c404f5a0e5e49ce30d800bff263336`.
It includes metadata-only route loading beyond render residency and the mission
reset ownership fix. Root's completed checkpoint records ordinary idle reset
`1796124803275-1532`, four reviewed Praha facade views `1796125032545-27848`,
and the repeated full Taxi fare `1796125081930-42948` with all 17 views reviewed.
That fare pays the actual 135 Kč and passes money, progress, reputation,
save/fresh reload and GPU recovery checks. These are separate native evidence;
the packager never runs the executable or independently proves its source commit.

This ZIP deliberately keeps the bounded **25-tile Újezd map**. Some genuine
Source offers lead outside that area and may not be completable in this archive.
The broader Praha fare and one-tile detailed TIN/facade evidence do **not**
qualify this included data; destination/whole-route detailed terrain and facades
are not claimed. Physical remains the only handling mode, and Taxi Eye remains
a chase view. Close dropoff-person eye appearance, audio output, FPS and platform
release qualification remain open. The artifact README and manifest gaps state
these limitations before the ordinary launch instructions.

`Streets of Prague (native 3bef) & Taxi preview.zip` is **40,466,370 bytes**,
SHA-256 `b4d01fa524c18591eb4d69d792b3f505ab1bb503d5e8fd04aa0a0e31b29e9c91`.
Its 665 payload files contain 145,149,047 bytes; package-manifest SHA-256 is
`3cc8e9138b85fbb5226ab519a6e764945ec62bed7cd7e74c14e41ec31ee37173`.
The archive and CPU extraction are in this lane's ignored
`.codex-attachments/portable-native-20261201-3bef` and
`portable-native-extracted-20261201-3bef` directories. Open `play.cmd` or
`play-city-life.cmd` from the whole extracted folder; neither requires Node or
Cargo. The extracted artifact has **not yet been launched** by this packaging
lane; Root owns the serialized device check.

Root subsequently passes the actual extracted launchers in
`docs/evidence/rust-portable-smoke/1796125580005-40368`: ordinary walking,
entry/Physical driving, F5, fresh occupied resume and the city-life profile.
All three owned processes exit cleanly and all five captures were reviewed.
The ZIP was copied unchanged to the main workspace's
`.codex-attachments/portable-native-20261201-3bef/` directory and its SHA-256
rechecked. This muted accelerated check verifies the preview lifecycle; it
does not qualify audio, FPS, clean-machine release support or the broader map.

All data, public asset, prepared-cache and dependency-notice rows match the prior
db256 artifact byte for byte. The map index is still
`d908d74d9ab9bdc0ca6be5816a6d41bd8235d0b3992f0fb0087ff4ce7edf7052`,
and its map-side `lines.json` is still
`f3b31e6f0ffe60fe3ba0bbbcbac9e48b1227f0149169662c329272c672b31340`.
The genuine directed-route facade tiles, near-car bank, complete formed Sedan
and Coupe siblings are retained. The same 477 copied Rust notice texts and all
15 missing-text findings stay explicit; no licence/compliance completion is
claimed. No protected plans, profiles, credentials or developer cache directories
are included. The PE has 34 classified system/API-set imports and zero delay
imports; no system DLL is redistributed. Developer diagnostic source strings
remain a recorded release-remapping gap; matched private paths are not copied
into the manifest.

CPU results: **26/26 pass**, no skips, with all real optional inputs. The first
sandbox run's four junction-fixture EPERM refusals and the first checkpoint
assertion refusal (before output creation, as Root completed review) are retained.
The permitted rerun passes. Build and fresh extraction both pass normal
verification, with the frozen executable SHA unchanged and no profile directory.
Local `package-3bef-{build,extract}.mjs` recipes and `package-3bef-*.log` receipts
record this bounded preparation. Only fresh artifact qualification text and its
README manifest row/gaps were finalized before normal verification and ZIP creation.
No Rust build, game/browser/audio/GPU/performance run or network request occurred.
Prior db256 and 7e41 archives remain byte-identical and are not overwritten.

## Earlier frozen db256 Taxi-offer preview, 1 December

This new CPU package uses Root's frozen executable
`db256cc9c17e5b4ad5f9d71126f9ad7e58790b9e3fb54ea83bde9b22e697b4d5`
(35,533,824 bytes), checkpoint source
`2bf0f886f94ff2a3130fd1ce505b68311ed66565`. The checkpoint and exact file hash
were checked without executing it. The packager continues to mark the supplied
source commit as unverified against the binary; this is not a reproducible-build
or signing claim.

Root's actual executable receipt
`docs/evidence/rust-taxi-smoke/1796118956202-18152` qualifies the exact Avanta
Taxi's ordinary lifecycle plus offers/K replacement, both briefing advances,
approach to a genuine waiting fare and giving the job up. **Full pickup/dropoff
and payment, close passenger appearance, audio output and FPS are unqualified.**
Some offered Source locations lie outside this bundled small Ujezd map. The
catalogue is not filtered or clipped to hide that boundary. Physical is the only
handling mode and Taxi Eye uses the existing chase fallback.

`Streets of Prague (native db256) & Taxi preview.zip` is 40,394,671 bytes,
SHA-256 `4996156163eefe1cfe106c0f2e063284960e54f89a18d062d077170d97d12121`.
It contains 665 payload files / 144,974,363 bytes, manifest SHA-256
`9f38a8f9a57da5d511490034c6a5abbdb8f1213345360456dbd6bf7814e79dc6`.
The output and fresh CPU extraction are retained in the save/UI lane's local
`.codex-attachments/portable-native-20261201-db256` and
`portable-native-extracted-20261201-db256` directories. Open `play.cmd` or
`play-city-life.cmd` from the extracted complete folder; Node/Cargo are not
needed to play. No profile, credential, protected plan or developer cache tree
is included. The caches present are only the explicitly authenticated runtime
preparations under `assets/native`.

The 465-place actual-runtime capture used the same inputs now packaged:
map index SHA-256
`d908d74d9ab9bdc0ca6be5816a6d41bd8235d0b3992f0fb0087ff4ce7edf7052`
and `public/data/ujezd_now/lines.json` SHA-256
`f3b31e6f0ffe60fe3ba0bbbcbac9e48b1227f0149169662c329272c672b31340`
(451,319 bytes). The named inputs are in the frozen executable. The line file
was already in the earlier whole-map payload; the updated runtime specification
now explicitly requires it and a focused test proves missing input refuses
before output creation. Every data/asset/prepared/notices payload hash matches
the prior 7e archive; no map or source destination was changed for packaging.

Clean packager revision `63a76cd8` ran 26/26 CPU checks with the actual near,
formed Sedan/Coupe and offline notices inputs. Fresh folder and ZIP extraction
both pass the normal independent verifier. The PE contains 34 classified static
system/API-set imports and zero delay imports; system/driver DLLs are not copied.
All 15 missing Rust notice texts and other release/source/signing/platform gaps
remain explicit. Developer diagnostic source-path counts remain a release gap;
matched paths are not copied into the manifest.

The fresh artifact README has a bounded, artifact-specific qualification section
and the same honest limitations in manifest gaps. This was finalized only in
the new folder: README byte/hash metadata was updated, then normal verification
passed before ZIP creation. Frozen executable bytes and all other payloads were
unchanged. Local scripts/receipts are `package-db256-{build,extract}.mjs` and
`package-db256-*.log`; these tooling records are not included in the archive.

The packaging lane did not launch this artifact. No Rust build, game/browser/audio/GPU/performance
run, network download or deployment occurred in this packaging lane. The old
7e ZIP remains byte-identical at SHA-256
`6c6cedeabb15ad013e8276c77d79ca12fa22af9b8badcf6519321973ebd62f72`.

Root subsequently copied and authenticated that exact archive under the main
checkout's `.codex-attachments/portable-native-20261201-db256`, then checked a
fresh extraction through both actual launchers. Receipt
`docs/evidence/rust-portable-smoke/1796120103290-41556` passes ordinary walking,
entry/Physical driving, local save/fresh resume and city-life startup. All three
owned processes exit 0; all five captures were reviewed. This muted accelerated
check qualifies local launcher correctness and appearance, not completed fares,
audio, FPS or release acceptance. The archive remains unchanged.

## Connected 7e41 preview, 1 December

The newer frozen executable
`7e41986cf007d3822590f73fd19bb76d1fd11a7f68d2380a49233228df699c1c`
comes from source `31fe3c84adc7dcd690f98cfd1f48891c4fe984f2` and connects the
authentic formed Coupe with actual front/rear registration glyphs. Coupe receipt
`1796111608423-16188` and affected Sedan/cockpit receipt `1796111066236-23532`
pass on that executable, including ordinary Physical controls, Source saves,
menu/fresh reload and GPU recovery. All 27 captures were reviewed.

`Streets of Prague (native 7e41) & Coupe.zip` is 40,224,355 bytes, SHA-256
`6c6cedeabb15ad013e8276c77d79ca12fa22af9b8badcf6519321973ebd62f72`.
Its 665 payload files contain 144,545,476 bytes, package-manifest SHA-256
`d226eb7239b3f9123245304a3b4010c56d5a22d72c2925a2de9326249a8e9a5f`.
The exact optional Coupe cache and actual `coupe-street.glb` are included beside
the unchanged Sedan and near-car banks. The previous offline notices inventory
and all 15 missing-text findings remain explicit.

Fresh extraction passes `docs/evidence/rust-portable-smoke/1796111803601-7892`:
three clean processes, actual launchers, walking/entry/Physical driving, local
save and fresh resume, plus the city-life launcher. All five views were reviewed.
The city-life capture independently confirms the packaged Coupe source is GPU
ready and owned, with no error and 2,317,368 owned GPU bytes; it has no near Coupe
instance, so that capture is readiness evidence. The separate Coupe lifecycle
above establishes the detailed draw. The packager itself still certifies CPU
authentication only. This preview excludes the subsequent Taxi job-place and
passenger/UI development; audio, FPS and platform/release gates remain open.

## Earlier connected 0ba5 preview, 1 December

The newer frozen executable
`0ba5ac2b32d101b271c26bc1dc0e1dc7c74cae6352823b5413aac6f965511d51`
comes from native source `747d3b9b82751d8dcc4feac9cd085df4891c2e58`.
It adds the qualified Estate, flat-six Coupe, V8 Pickup and mapped signal heads
to the earlier SUV/bins/save-transfer checkpoint. Formed-Coupe detail and Taxi
mission development are not included.

`Streets of Prague (native 0ba5) & signals.zip` is 39,555,600 bytes, SHA-256
`ddff2ef91f138b976984f7ba7140c6148ae3cd686d2a8212cb8dc35aa5fbb023`.
Its 663 payload files contain 141,853,054 bytes, with package-manifest SHA-256
`d1b404ff121457746430c27684394062ea93738041ead2d5cd8d16f71e9e997c`.
The same offline notices inventory and all 15 missing-text findings are retained.
Fresh extraction passes actual launcher receipt
`docs/evidence/rust-portable-smoke/1796110182174-13520`: three clean owned
processes, walking/entry/Physical driving, local save and fresh resume, plus the
city-life launcher. All five captures were reviewed. This remains a preview,
with no audio, FPS, compliance or complete platform-release claim.

### Earlier 42f4 artifact

Root subsequently froze executable
`42f4bcff1f10c66a16ffc5b87073d2f2997f507a04c0e30d62e8cc106a14aaf2`
from native source `bed330a798d9d441574d83786379d4e2ec9774a7`. It includes the
qualified SUV, mapped bins and save-transfer integration. The new
`Streets of Prague (native 42f4) & saves.zip` is 39,368,671 bytes, SHA-256
`40c1fe7f969010658757c9a857c55518cc5eb574984dc72977673fdf6e31f073`.
It contains 663 payload files / 141,305,214 bytes, including the unchanged optional
notices bundle and all 15 missing-text findings. Its package-manifest SHA-256 is
`54e2c7127778388dde253cf20a1c0c87acf3a190bf27425cefa02e3a69c660c1`.

Fresh extraction into a path with spaces, parentheses and `&` passes the actual
launcher check `docs/evidence/rust-portable-smoke/1796103754045-30068`: three clean
owned processes, ordinary walking/entry/Physical driving, local manual save,
same-launcher fresh resume and the city-life launcher. All five captures were
reviewed. This muted check does not qualify audio, FPS, complete population or a
release. The packager records the supplied source commit without independently
proving executable provenance; signing and other platform gates remain open.

## Optional complete formed Coupe input

`--formed-coupe-cache PATH` (also `--formed-coupe-cache=PATH`) is an additive
**packager** option requiring `--near-traffic-cache`. It packages exactly
`assets/native/formed-coupe-v1.bin` beside `assets/native/near-traffic-v1.bin`,
plus the canonical public `cars.glb` and `coupe-street.glb`. There is no native
`--formed-coupe-cache` flag: the city-life launcher's existing near-traffic flag
lets a supporting native loader discover the exact sibling. No arbitrary cache
directory is copied. Omitting this option preserves the base/Sedan behavior;
the Coupe-specific source GLB/cache is not included. Sedan admission stays
separate and unchanged; both genuine families may be supplied together.

Example for a **subsequently qualified executable that supports the sibling**:

```powershell
node scripts/rust-package-windows.mjs build `
  --binary 'C:/qualified/sop-native.exe' `
  --public 'C:/source/public' --data 'C:/source/public/data/ujezd_now' `
  --near-traffic-cache 'C:/prepared/near-traffic-v1.bin' `
  --formed-coupe-cache 'C:/prepared/formed-coupe-v1.bin' `
  --out 'C:/preview/Streets of Prague (formed Coupe) & 1'
node scripts/rust-package-windows.mjs verify 'C:/preview/Streets of Prague (formed Coupe) & 1'
```

The current audited complete cache is **2,326,882 bytes**, SHA-256
`013a9c6316303f94e7029db0338832dc2c88b38d96084b9b5e8b5471daa5f9e6`:
SOPCOUP1/version1,33,578 vertices,142,824 indices,52-byte stride and2,317,352
geometry bytes. Metadata is capped256KiB, total cache16MiB; both raw GLBs are
capped4MiB before their Coupe input reads. Checked source groups are
`[0,140508,0]`, `[140508,1116,1]`, `[141624,1200,2]`, preserving the opaque,
passenger-glass and coach-glass domains. Finish/hinge/wheel inventories, exact
payload/decoded-view identities, source-stage/Three version, eight relative
source fingerprints and generator provenance are retained. The whole canonical
cache hash authenticates the remaining material/cabin/lamp/registration records;
this does not reimplement or replace the bounded Rust Meshopt/runtime decoder.

The raw `cars.glb` identity is `516f7d0a…b6d7`, `coupe-street.glb` is
`6a29aa76…ae26`; the cache's declared hashes must match the actual selected public
files. Wrong family/header/counts/groups, truncated/trailing data, checksum or
payload changes, private metadata paths, mismatched source assets, missing near
dependency or missing shell refuse **before output creation**. Existing output
folders are never overwritten. Normal `verify` re-derives Coupe identity from
the packaged files and checks the package-relative sibling/asset closure; merely
updating outer file hashes cannot conceal tampered cache bytes or provenance.
The manifest includes no absolute input cache/source paths.

The required `package.gaps` finding says the formed Coupe is authenticated on
CPU only and requires a supporting, device-qualified executable/source material
family. Verification refuses removal of that finding. Existing project/asset/
audio/Chromium/Three/Skia/V8 notices and all optional dependency-inventory findings
remain; this feature does not complete licence/corresponding-source, signing,
clean-machine or release qualification. The qualified0ba5 executable **predates
the Coupe sibling loader**. Its separately built preview without Coupe detail
stays unchanged; no new game package/ZIP or launch is claimed here.

Focused CPU checks use the real read-only prepared caches/public GLBs and harmless
Windows-system PE fixtures, including optional-family coexistence, spaces/`&`,
CLI parsing, closure/refusal/privacy and independent tamper verification:

```powershell
$env:SOP_FORMED_COUPE_CACHE='C:/prepared/formed-coupe-v1.bin'
$env:SOP_FORMED_SEDAN_CACHE='C:/prepared/formed-sedan-v1.bin'
$env:SOP_NEAR_TRAFFIC_CACHE='C:/prepared/near-traffic-v1.bin'
node --test scripts/rust-package-windows.test.mjs
```

Result: **22 pass,3 skip,0 fail** out of25. The three optional dependency-notice
cases were not requested in this run. Initial sandbox junction-fixture refusals
are preserved; the permitted rerun passes. No actual game binary was read or
packaged, no archive/native build/download/game/browser/audio/GPU run was performed,
and the real caches/public data and prior preview artifacts were not modified.

## 564d streets preview, 1 December

The new local ZIP is
`.codex-attachments/portable-native-20261201-564d/Streets of Prague (native 564d) & streets.zip`.
It contains the immutable `564d2475` executable, source
`7726a4b28b88095f290e6bba5ffd24723f0a5c48`, with current native controller,
mission, masonry and brass/iron/frame code. The running handling mode remains
Physical, with the interim legacy solver; live Rapier is not compiled/enabled.

The archive is 42,121,808 bytes, SHA-256
`527025cde23d3e9fe0e8bc9a0525465b421a83929e2a3fac2943a781498cb8aa`.
The unpacked manifest covers 673 files / 148,110,329 bytes; executable SHA-256
is `564d2475afc5fb100e1275521c4de9c655cea3e7553de2c710a36a8199118d7a`.
Both original folder and a fresh ZIP extraction verify. Package manifest SHA-256
is `2437afa48b2eec621b35a75eae8aac8bef654e3ea98413bdf79bdb834623715f`.
Prepared facades cover the same two of 25 Újezd tiles, with genuine near traffic
and formed Sedan/Coupe siblings. The new raw masonry mask is included through
the authenticated optional-facade asset closure.

Actual extracted-launcher receipt `1796146700573-33032` passes with a restricted
PATH containing only the package and Windows system directories: `play.cmd`
cold launch, ordinary walking/entry/Physical driving/braking, local manual save
and a fresh launcher resume, then `play-city-life.cmd` population startup. All
three launcher processes exit0. All five cold/occupied/overhead/resumed/city-life
captures were reviewed. Existing dark evening lighting and incomplete local
lamps remain visible limits. Commands cover 12.4 simulated seconds in 0.319
command-wall seconds (about39×); startup/captures are excluded. This muted
correctness check does not qualify audio, hardware controllers or frame times.

The package keeps the small Újezd map and prior bounded feature scope. Complete
Tour and metro-marker receipts use their separate Praha/Centrum inputs and are
not established by this archive. Full Praha currently has 54,061 files /
1,128,270,149 bytes, exceeding the packager's existing 20,000-entry tree bound;
full-city delivery and suitable starting-place launchers remain explicit work.
No dataset is truncated or relabeled to bypass that limit.

The refreshed offline notices inventory contains 272 registry crates, five
workspace packages and 484 copied notice texts / 2,343,356 bytes. Its16 missing
text findings (now also gilrs-core) remain in the manifest and package gaps;
no text was invented or missing result removed. Corresponding source, diagnostic
source-path remapping, notice review, signing, clean-machine/platform acceptance
and release gates remain open. Earlier ZIPs/inventories are unchanged.

## a5 streets preview, 1 December

The current local ZIP is
`.codex-attachments/portable-native-20261201-a5/Streets of Prague (native a5) & streets.zip`:
43,946,592 bytes, SHA-256
`bd196972785e37862424658fe873b0caf74fd7f6775cb272c7ca48d5755afe0b`.
It carries immutable `a5a20c71`, source
`fec4db824d94e379a7fb350c2509934d931b9d37`, with the real Czech shop signs,
seasonal paint and remaining facade-finish material in addition to the previous
controller/mission/masonry/metalwork and formed-vehicle code. Rapier is compiled
but unrequested by these launchers; driving remains interim custom Physical.
The bounded R1 receipt is separate from this default launcher qualification.

The715-file manifest covers152,470,193 bytes, SHA-256
`12ac03f1c55366b0f974d6a40db91c36a78f242d7f73927703c34b90529aafd8`.
Original folder and fresh ZIP extraction verify. Extracted-launcher receipt
`rust-portable-smoke/1796151729089-40136` passes real `play.cmd` cold walking/
entry/Physical driving/braking, manual save/fresh resume and `play-city-life.cmd`.
All three owned processes exit cleanly; all five selected views were reviewed.
Dark evening presentation and unfinished local lighting remain visible limits.
The silent check advances12.4 simulated seconds in0.370 command seconds, about
33.5×; startup/captures are excluded and this is not frame-time/audio acceptance.

The matching feature-aware `/2` notice bundle includes296 registry crates,
five workspace packages and523 selected texts/2,581,764 bytes, with20 explicit
missing-installed-text findings. Original GilRs MIT/Apache texts and provenance
are additionally included through the manual closure. No finding is rewritten
as resolved or complete compliance. The same small25-tile Újezd/two-facade scope,
full-city packaging/start-position work and source/signing/clean-machine/platform
release gaps remain. Complete shared-bike return qualification is pending on
separate genuine Praha inputs; this archive does not establish that lifecycle.

## Full-city packaging bounds and initial position

New packages use schema3, with65,536 directory entries/output files and16,384
distinct map tiles. The measured complete Praha directory has54,061 files and
14,595 tiles; its14,586 declared TINs exceed the older optional-manifest bound
too. These are explicit finite offline-tool bounds, with unchanged512MiB/file,
4GiB total,32MiB manifest, depth8, complete-data closure and link/privacy guards.
No input map is filtered and no native streaming/render/physics budget changes.
Existing schema1/2 previews still verify; the older failed bound remains history.

Non-Újezd packages require `--start=EAST,NORTH`, in the actual map's local units.
The pair must be finite, inside the real half-open map extent and in an indexed
tile, using the same origin/tile convention as native `Coverage::at`. The
manifest records both coordinates and tile; verify derives them again from the
copied index and compares the generated launchers. The launcher emits one safe
numeric `--at=...` argument before user overrides. Native owns actual support,
collision/placement and save-resume admission; indexed coverage alone proves none
of those runtime gates. The README names the selected map rather than Újezd.

Focused checks cover a5,000-tile closure, the16,384 tile frontier, finite/map/tile
refusal, explicit-start launcher/manifest disagreement and existing safety cases.
The affected package suite passes21 checks with7 optional cases skipped. Its first
run failed only an old expected schema2 string, corrected to the intentional new
schema3. Actual frozen564d/a5 schema2 preview folders independently still verify.
Full-city package assembly and ordinary launch qualification are separate work.

After exercising a package, `archive <package-directory>` first verifies its
immutable payload, then creates a fresh sibling ZIP while explicitly excluding
the writable `profile` directory. Existing ZIPs are never replaced and the local
profile is never deleted. This avoids recopying the complete city just to obtain
a clean archive. The archive fixture checks the actual tar entry list excludes
the private test save;22 affected package checks pass,7 optional cases skipped.

The first full-Praha folder assembles/verifies54,662 packaged files /
1,263,660,276 bytes, including all54,061 map files and four authentic prepared
facade tiles. Initial optional-input admission refuses the cache's development
`route-manifest.json`; separate staging copies only the four authenticated tile
files without modifying source cache or weakening its guard. The first launcher
receipt `rust-portable-smoke/1796152899813-30344` then fails the observer's old
hardcoded Újezd spawn assertion after reaching the declared Praha start. It is
not a completed launcher result. The observer now derives expected walker and
constructor-Hatch positions from the already verified manifest; ordinary motion,
collision, saves and other predicates remain unchanged. Archive extraction and
the same ordinary lifecycle are still pending.

The resulting full-Praha ZIP is553,347,843 bytes, SHA-256
`fabf46d0fc7da66f57686ba399daaca690f4a7998ffbb033010e1d5b0b062fa1`.
It is a preserved development artifact, **not the current qualified download**.
Fresh-extraction receipt `rust-portable-smoke/1796153656997-43304` passes cold
walking, timed entry, Physical driving/braking and manual save with zero
collisions, then fails fresh resume: the native CLI rejects the launcher's
default `--at` together with `--resume`. The old executable and ZIP remain
unchanged; no passing full-city lifecycle is claimed.

The native correction admits that combination only in streamed play. Foundation,
benchmark and non-streamed diagnostic exclusions remain. One shared save-first
position selector is used by loading and live installation, so an accepted save
chooses its genuine saved target instead of the launcher's new-game default.
Actual CLI/startup checks and a new immutable executable/package repeat are
required before full-city launcher acceptance.

## Qualified complete-Praha preview, 1 December

The current full-city development ZIP is
`.codex-attachments/portable-praha-20261201-27f3/Streets of Prague (native 27f3) & Praha.zip`:
553,598,824 bytes, SHA-256
`f87cfe4c159a394701aef25dd28b2e7692805cb7c2b9ed5d875f9a76906e0191`.
It carries immutable `27f37168`, source
`167b34e75047a845251e45cce0b467b7d2ce919a`, with the streamed save-first start
correction. Two actual startup/CLI checks and strict native all-target feature
Clippy pass; the release build passes. Shared App/Render Wasm is reused from
unchanged shared code. Cargo manifests/lock and selected features are unchanged,
so the matching a5 feature-aware notice bundle remains valid collection input.

All54,061 original map files /14,595 tiles are included, without filtering. Four
authentic fine-facade tiles, near traffic and formed Sedan/Coupe inputs are
retained; all other facades remain coarse. The complete54,662-file payload is
1,263,789,300 bytes; manifest SHA-256 is
`57e2c525eddbb27ab72742dd176a6b4c505b3fa43521e44d88c1a8336caddbf9`.
The chosen real Zborovská start is map-local
`[-4191.708683119387,2248.0276864637276]`; verified launchers pass it as the
new-game default, while a genuine save takes precedence on resume.

Fresh ZIP-extraction receipt `rust-portable-smoke/1796155532526-47864` passes
the actual launchers with package/Windows-only PATH: cold walking, timed Hatch
entry, Physical drive/brake, manual save, fresh launcher resume with saved
position/clock/money/health/season, then city-life traffic/civilian startup.
All three owned processes exit0 with zero collisions; all five selected TPV/
normal-overhead/lifecycle views were reviewed. Dark evening/local-lighting and
broader presentation limits remain. The silent check advances11.617 simulated
seconds in0.303 command seconds, about38.4×; startup/captures/full package
verification are excluded, and this is not FPS/audio acceptance.

This qualifies complete-data delivery and that ordinary local launcher lifecycle,
not every city's geometry, a long cross-district drive or whole-port parity.
Driving is interim custom Physical; Rapier is compiled but not requested by the
launchers. Fetch and the shade renderer are later integration work and are not
qualified by this ZIP. Twenty missing-installed-text findings, corresponding
source, signing, clean-machine/platform and full release gates stay open. The
earlier smaller qualified ZIPs and both failed full-city attempts remain intact.

The mapped paved-ground bundle adds the existing genuine `street-setts.webp`
to the normal world-assets whitelist. Its canonical decoder and shared GRIT bank
need no new launcher option. Existing frozen ZIPs remain unchanged; a future
qualified executable/package and extracted-launcher check must qualify this
bundle separately. See [mapped paved surfaces](rust-native-paved-ground.md).

## Mapped-water atlas closure

The optional Source water presentation uses the genuine `vltava-banks.webp`
through the ordinary `--assets` world group. It is included and hashed by the
existing runtime inventory; no new native or launcher flag is needed. The
canonical decoder, shared 8 MiB atlas and complete non-weir river/pool/shore scope
are described in [rust-native-water.md](rust-native-water.md). Weir-bearing tiles
and model/lamp reflections remain explicitly unavailable. Adding this closure
does not retroactively qualify any earlier frozen executable or preview ZIP.

## Current police and passage asset closure, 4 December

Police-enabled package specifications must include both actual Source role donors
(male10/female05), both generated police uniform KTX2 files, shared motion/actions
and cars. The packager rejects a one-role specification before assembling output.
The streamed world also includes passage-finishes.webp. Generate uniform assets
before packaging; the packager does not generate or download them. This closes
these asset omissions, not whole-port Windows release acceptance. Bus catalogue/shard and prepared-bank packaging remains separate required work.

Affected CPU packaging checks:25 pass,7 optional-input cases skipped,0 fail
(3.71s). The earlier restricted run could not create three existing junction
fixtures; its failed log is preserved separately. No game/device run was needed.

### Funicular and ferry package profiles

The packager accepts --funicular-model-cache and --ferry-model-cache. Each
complete bank is checked against the exact canonical native reader digest and
its actual map index or river.json before output; verify repeats those checks.
Use a copy of the runtime asset specification with a transit launcher based on
play-city-life.cmd: add --police, --funiculars and/or --ferries, the police group,
and funicularService and/or ferryService preparations. Supply the actual near
traffic bank too. R2 profiles add --rapier-r1 and --rapier-r2 and require a
qualified executable compiled with Rapier. All paths in emitted launchers stay
package-relative. Missing mandatory banks are refused before output, including
existing police/tram profiles. Default preview launchers remain bounded.

The banks contain their complete authentic geometry; they need no new public
model group. The whole declared map is still packaged without filtering. This
adds packaging support, not device, audio, density or portable-release acceptance.

### Complete boat package inputs

The packager now accepts --boat-model-cache for the complete SOPBOAT1 packet.
An explicit boat launcher based on play-city-life.cmd adds --police, --ferries,
--boats, the police/boats groups and ferryService/boatService preparations.
Supply the existing near-traffic and ferry banks alongside river-boats-v1.bin.
The shared river dependency is mandatory; the packet alone does not enable boats.
The boats group includes the actual cruiser-occupants.glb, not car-drivers.glb.

Build and verify authenticate the complete canonical bank, actual index.json,
river.json and cruise-crew GLB. Wrong data/crew, corrupt or missing banks are
refused before output. Launch paths remain relative and all declared map files
are retained. Existing default previews keep their recorded bounded scope.

Affected CPU packaging checks:31 pass,7 optional-input cases skipped,0 fail in
3.70s. The restricted junction-fixture failure is retained separately; the normal
Windows-permission run passes. This is packaging support, not an assembled full
Praha distribution or portable/device/audio/global release qualification.


### Authenticated vendored shader compiler notices

The dependency-notice importer accepts schema3 for the one authenticated
`rust/vendor/naga` version30.0.2 fork. It preserves both actual licenses and its
Cargo/upstream/local-change/patch evidence in the existing third-party folder,
then rechecks the exact provenance through build, verify and archive. Arbitrary
local paths remain refused. Use the existing notice collector and
`--dependency-notices`; no new packaging or launcher option is needed. See
[rust-windows-notices.md](rust-windows-notices.md#pinned-vendored-naga-5-december).
Full corresponding-source archive, exact linked-content and release review
remain required; this adapter makes no legal or full-package completion claim.
