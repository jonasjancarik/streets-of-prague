# Offline Windows dependency notice inventory

`scripts/rust-windows-notices.mjs` prepares a **separate notices-only folder**
from the installed Rust dependency sources. It neither changes nor invokes the
Windows packager. No game executable is read, built, launched or redistributed.
It does not fetch dependencies or contact registry/station services.

From a checkout with the existing portable Rust toolchain/cache, Node and
PowerShell 7 (`pwsh.exe`) available:

```powershell
node scripts/rust-windows-notices.mjs --out .codex-attachments/windows-notices-new
node --test scripts/rust-windows-notices.test.mjs
```

The output parent must already exist and the destination must be new. A
directory name containing spaces or `&` works when quoted. Existing output is
never replaced or deleted. Admission reads and validates all inputs before
creating output; an I/O failure during publication can leave a partial folder,
which is not a successful bundle and is never reused on the next invocation.

## Inventory scope

The script runs the existing `scripts/rust.ps1` wrapper with exactly:

```text
cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-pc-windows-gnullvm
```

The Windows-host profile follows reachable **normal and build** dependencies
from workspace `sop-native`, excluding dev-only edges. Cargo performs platform
filtering; the script does not reinterpret `cfg` expressions. Proc macros and
their dependencies are marked build-time; crates reached in both contexts keep
both labels. Workspace feature resolution makes this a conservative source
inventory, not an assertion that every item is linked into a particular binary.
The script does not inspect compiler, sysroot or PE/system-DLL dependencies.

Each public crates.io package is matched to its locked name/version/checksum.
Other registries, Git sources and nonworkspace local packages refuse rather
than exporting unreviewed URLs or host paths. Workspace crates are listed
separately. Their absent Cargo license declarations are retained as absent;
the existing project `LICENSE` and release obligations are not replaced.

The bounded scan covers each installed crate tree, selecting
LICENSE/LICENCE/UNLICENSE, COPYING, NOTICE, COPYRIGHT and AUTHORS filenames,
legal-directory contents and declared `license_file`. It includes nested vendor
notices when present. Selected bytes are copied verbatim; source code and
README files are not automatically copied. The scan does **not** invent license
text from a declared expression, source comment, README or another crate.
Absent selected text is reported in `missing_licenses` and per-crate diagnostics.

## Output, provenance and limits

- `notices-manifest.json`: schema/target, collection command, Cargo.lock and
  metadata SHA-256, public crate identities/versions, declared license
  expressions, runtime/build roles, locked archive checksums, public source
  archive URLs, copied relative paths/byte counts/SHA-256 and release gaps.
- `INDEX.txt`: human-readable inventory and explicit review items.
- `crates/<name>-<version>/…`: selected original notice files.

Raw metadata, absolute manifest/cache/source paths, registry credentials,
profiles, caches and configuration files are not published. Selected links,
path escapes, Windows path collisions, private-path strings and credential or
configuration filenames refuse; text is never redacted or silently rewritten.
The explicitly selected cache root may be reached through the project's shared
toolchain junction, but links **within** a crate are refused. Output overlapping
source inputs is refused. This is a bounded inventory, not a general secret
scanner for arbitrary untrusted license prose.

Limits: metadata 32 MiB, Cargo.lock 4 MiB, 1,024 packages, 32,768 dependency
edges; 32,768 scanned entries per crate / 262,144 overall and depth 16; 8,192
copied files, 1 MiB per file, 32 MiB copied bytes. Collection has a 60-second
subprocess timeout. Buffers for metadata, lock, selected texts and formatted
inventory coexist; these are admission bounds, **not** a hard bound on Node or
Cargo's internal process heap. No compilation or per-frame work is involved.

The lock checksum identifies the published archive. The generated SHA-256
identifies each copied installed file; it does not prove that the installed
file was authenticated against the archive. This cache does not contain
`.cargo-checksum.json` for the inspected packages. No authenticity or legal
compliance conclusion is inferred from those two hashes.

## Actual offline checkpoint

At integration base `06ae2f5d`, the installed Windows graph produced:

| Item | Result |
| --- | ---: |
| Registry crates | 267 |
| Workspace crates | 5 |
| Scanned source entries | 15,679 |
| Copied notice files | 477 |
| Copied notice bytes | 2,306,644 |
| Crates without selected notice text | 15 |

Missing texts: dasp_sample 0.11.0, gl_generator 0.14.0, khronos_api 3.1.0,
meshopt 0.7.0, profiling 1.0.18, spirv 0.4.0+sdk-1.4.341.0 and nine Symphonia
0.5.5 crates (symphonia, bundle-mp3, codec-aac, codec-pcm, core, format-isomp4,
format-riff, metadata, utils-xiph). These are **open findings**, not exemptions.

Five focused CPU tests cover graph roles, dev/unreachable exclusion, verbatim
nested/declared notices, checksums/byte accounting, deterministic sanitized
manifests, missing text, private registry/path/config refusal, output preservation,
input overlap, caps, Windows case collisions and junction refusal. Junction
fixtures need local Windows link permissions. The initial sandbox junction
permission failure is retained in local evidence; the permitted local rerun
passes all five tests. Actual output files were independently rehashed and
checked against the manifest; local evidence remains uncommitted.

## Remaining packaging/release work

The current preview packager is unchanged and does not yet consume this folder.
An integration change must first keep its asset/source/privacy closure checks
and explicitly install/verify a chosen notice bundle. No new preview ZIP was
created by this work.

Keep the existing project credits, asset/audio provenance and manually ported
Chromium/Three/Skia/V8 notices, including `docs/rust-audio-notices.txt`; this
crate inventory cannot discover those code copies. Missing license text,
source obligations (including corresponding source/build/install information),
toolchain/runtime redistribution and final binary dependency qualification
remain release gates. The output records these gaps and makes no compliance or
completed-release claim.

## Pinned GilRs supplement, 1 December

The installed `gilrs-core` 0.6.8 archive omits project license text. The installed
`gilrs` 0.11.2 notice scan finds its nested SDL_GameControllerDB notice, which does
not itself supply the GilRs project texts. Original GilRs root
[MIT](https://gitlab.com/gilrs-project/gilrs/-/raw/07e286e24b046cf39e5c367daa2770b805a64692/LICENSE-MIT)
and [Apache](https://gitlab.com/gilrs-project/gilrs/-/raw/07e286e24b046cf39e5c367daa2770b805a64692/LICENSE-APACHE)
files are now retained verbatim under `rust/third_party/gilrs/`, with a separate
`PROVENANCE.json`. Both published `.crate` archives were hashed against their
locked checksums; each archive's own `.cargo_vcs_info.json` identifies the same
exact upstream commit and package subdirectory. File byte counts and SHA-256
are recorded and checked. No text was generated from a license expression.

Future package builds copy both original texts and provenance through the
existing `licenceFiles` closure. SDL and all other original notices remain.
The frozen564d ZIP and its sixteen missing-installed-text findings are unchanged;
this supplement is separate evidence, not a relabeling of that inventory or a
complete compliance/release claim. Packages of feature-enabled Rapier binaries
also need a matching feature-aware dependency inventory; the present playable
564d archive is the default non-Rapier build.

Existing package safety regressions pass 19 checks, with 7 optional cases skipped.
The initial restricted run failed only while creating three Windows junction
fixtures; the permitted rerun passes without weakening path/link guards.

## Feature-aware inventory, 1 December

The authorized Claude Opus high worker returned a bounded, public-schema helper
for Cargo feature selection and metadata confirmation, with synthetic inputs
only. Root integrates its caller into the real offline generator and package
verifier. The original default `/1` inventory format remains readable and its
frozen bundles are unchanged. Explicit selection uses `/2`, recording normalized
root feature arguments and the actual resolved root activation from Cargo.

```powershell
node scripts/rust-windows-notices.mjs --out .codex-attachments/NEW_NOTICES --features=rapier-physics
```

Only bounded named root features, `--no-default-features` and `--all-features`
are accepted. Explicit names are namespaced to sop-native for workspace Cargo
resolution. Missing/ambiguous roots, unactivated requested features and malformed
selection refuse before output. Package import validates the versioned fields,
canonical selection/collection, root version, activated names, actual notice
bytes, captured lock and index. No private metadata paths are exported. This
records collection provenance, not proof of the executable's linked contents;
the packaging owner must still choose the inventory matching its build recipe.

The actual `rapier-physics` graph for immutable a5a20c71 produces296 registry
crates, five workspace packages,18,370 scanned entries and523 selected texts /
2,581,764 bytes. Twenty missing-installed-text findings remain explicit. GilRs
original project texts are separately supplied by the pinned manual supplement;
that does not rewrite the inventory's finding. Original failed junction-fixture
output is retained; the permitted focused run passes33 checks with7 optional
cases skipped, including feature closure, stale selection and package-proof
tampering. Broad licence/source, linked-binary, toolchain and release gates stay
open.

## Pinned Rapier and Parry supplements, 1 December

Original [Rapier LICENSE](https://github.com/dimforge/rapier/blob/475caa3ff4646fd9a796b67d14116256f4962bc7/LICENSE)
and [Parry LICENSE](https://github.com/dimforge/parry/blob/3383f51cbbe9af70565427e7a66c605e1557c1fc/LICENSE)
are now retained verbatim under `rust/third_party/rapier` and `parry`, each with
its own `PROVENANCE.json`. The actual cached published rapier3d-f64 0.36.1 and
parry3d-f64 0.31.1 archives were rehashed against Cargo.lock before extracting
their own VCS metadata. Both original upstream files contain11,347 bytes, SHA256
`ceacfa4d7fa67df64ab09a56fe248c50a3bfc9bc00374d69bd74ad763b14b89c`.

Both archives explicitly report `dirty:true`. Provenance preserves that flag;
the recorded commit identifies the upstream supplement, without claiming the
published archive is pristine source at that commit. These original texts do
not replace corresponding-source or broader release review. All twenty frozen
missing-installed-text findings and existing ZIPs remain unchanged. Future
packages include the four original text/provenance files through the existing
manual licence closure.

The authorized Claude Opus high worker supplied the small public-only pure
`scripts/pinned-notice-record.mjs` helper. Root reviewed it, passed its ten
synthetic checksum/commit/path/dirty/byte-ownership checks, then used it on the
actual authenticated collection inputs. It does no network, archive extraction
or repository discovery; caller-supplied matching checksum strings alone cannot
establish authenticity. Root separately computed those actual archive/file hashes.
The affected package build/verify/tamper scenario passes with the added closure;
no Rust dependencies, game runtime or frozen executable changed.

## Combined original upstream supplements, 1 December

Future native packages now retain 28 additional original-text/provenance files
(151,279 bytes) for eight upstream projects: dasp/sample, gl_generator,
khronos_api, meshopt-rs, profiling, rspirv, Symphonia and rstar. They cover the
other 17 packages in the recorded feature-aware missing-installed-text list;
the existing GilRs, Rapier and Parry supplements remain intact. Each published
archive was rehashed against the current Cargo.lock before its own VCS metadata
was extracted. Original files were downloaded at those exact commits and hashed
verbatim. New files are under `rust/third_party/<project>/`; each project's
`PROVENANCE.json` records its actual archive identities, file URLs and hashes.
Examples include original [Symphonia LICENSE](https://github.com/pdeljanov/Symphonia/blob/6d533f26150953a882a6a111ebd13f0abf7129d5/LICENSE)
and [meshopt-rs licenses](https://github.com/gwihlidal/meshopt-rs/tree/67c589e166a41be6f7e1e41360ecd7cb02f0b9c9).

Three vendor supplements additionally retain original meshoptimizer, ANGLE and
SPIRV-Headers texts, including the latter's referenced MIT and CC-BY files.
Their `VENDORED-PROVENANCE.json` records the exact parent Git tree and verified
submodule path/mode/commit before original vendor bytes were collected. This is
not proof that every published source file equals its upstream submodule.
Original text bytes have explicit Git `-text` attributes; JSON provenance uses LF.

Claude CLI Opus high, resolved `claude-opus-5-5`, researched the public upstream
locations for fifteen releases with WebFetch only. It received public release
metadata, no private repository context or local tools. Root independently
verified/archive-hashed the results, added actual profiling-procmacros and rstar
records and verified the three public Git submodule links. Old Cargo VCS metadata
may omit `path_in_vcs`; the helper now records unknown as null, distinct from an
explicit empty repository-root path. An absent dirty flag also remains null.

The original twenty missing-installed-text findings remain unchanged: manual
upstream supplements do not rewrite those frozen inventories. Other in-file
Khronos registry/generated-source notices, corresponding-source/distribution
requirements, exact linked-binary contents and complete release review remain
open. No full compliance or release claim follows from this collection. The
eleven focused provenance checks and affected package build/verify/tamper scenario
pass; no Rust rebuild, full game lifecycle or replacement ZIP is needed for it.


## Pinned vendored Naga, 5 December

The only admitted nonworkspace local dependency is the canonical
`rust/vendor/naga` package `naga 30.0.2`, declared `MIT OR Apache-2.0`.
The collector checks the actual path and every directory/file against links,
authenticates its156 upstream source records and the one documented GLSL writer
change, and validates the captured path-package Cargo.lock identity. The
upstream archive SHA256 and exact `UPSTREAM_SOURCE.json`,
`LOCAL_CHANGES.md`, `RAW_DEPTH.patch`, Cargo.toml and both license texts are
pinned. Only CRLF-to-LF authentication is normalized; distributed bytes remain
verbatim. Arbitrary local/Git/private-registry packages remain refused.

A collection containing this fork uses notice schema3 and copies both original
licenses plus the four manifest/provenance/patch files. Its inventory includes
the upstream archive identity, authenticated current source-tree fingerprint
and changed-file hash. Portable build, verify and archive rederive that record
from the actual copied evidence and retain it in `dependencyNotices`.
They reject altered/missing/extra evidence and cannot substitute an exported
source URL or provenance claim for authenticated bytes. Existing registry-only
schema1/2 inputs retain their original format and policy.

Using the explicitly captured r103b Windows/Rapier metadata, without invoking
Cargo or changing Root, produced297 registry crates, one vendored crate, six
workspace packages and527 copied files/2,618,389 bytes. The22 missing-installed-
text findings remain explicit. All9 collector fixtures pass, including actual
vendor bytes, path/identity/lock/source mutation and junction refusal. Existing
portable fixtures with this actual inventory pass33 cases, with8 unrelated
optional asset-bank cases skipped; build/verify/archive use small fixture
system binaries, not a game release.

This notice support does not assemble or qualify a full Source archive, decide
license compliance, authenticate every registry source file, establish exact
linked contents, or complete release/distribution review. Those remain open;
existing original upstream supplements and historical inventories are unchanged.

## Automatic exact-pinned upstream supplements, 6 December

The collector now admits the thirteen reviewed `rust/third_party` records,
including the two distinct published Zune versions, through notice schema4.
It remains offline. It authenticates each record against a fixed normalized-JSON
hash, each actual cached `.crate` against the exact captured Cargo.lock checksum,
and the archive's own regular `.cargo_vcs_info.json` against the pinned commit,
package path and dirty/unknown state. Bounded gzip/tar inspection writes no
extracted files. Original notice text bytes must match their pinned size, SHA256
and exact-commit public upstream URL. The existing pure pinned-record helper is
shared with import validation; canonical GitLab raw links support the existing
GilRs record. Arbitrary path/Git/private-registry dependencies remain refused.

The new Zune records cover `zune-core 0.4.12` at
`f8fbb123d5ed04441e8324a555bfcda0cb1bd28f` and `zune-jpeg 0.4.21` at
`fa2c767a01d7d9373911d0bf63e0588553d67e0e`, respectively. Their published archive
SHA256 values are `3f423a2c17029964870cfaabb1f13dfab7d092a62a29a89264f4d36990ca414a`
and `29ce2c8a9384ad323cf564b67da86e21d3cfdff87908bc1223ed5c99bc792713`.
Original upstream `LICENSE.md` and the complete `LICENSE-ZLIB` were fetched at
each exact commit. The former contains the project's MIT/Apache reference;
those referenced texts were not synthesized. The original complete Zlib terms
are included verbatim. Missing archive dirty flags stay unknown.

Schema4 separates `missing_installed_texts` from unresolved `missing_licenses`.
A real installed gap stays in the former and its crate diagnostics even when
an authenticated original supplement satisfies the latter. One shared record,
its original texts and exact archive VCS members are copied once under
`upstream/<record>/`; crates refer to that record. Rapier's actual `dirty:true`
survives. Portable import rechecks copied hashes, pinned records, exact lock,
VCS fields, package references, both gap lists, totals and INDEX. Old schema1–3
preview inputs retain their original format and validation.

The existing runtime asset specifications remain usable for old previews.
The current packager retains the runtime specification's `licenceFiles`
under `licences/` alongside the authenticated bundle under `third-party/rust/`.
Project, audio and asset notices stay separate. No expression is treated as notice
text, no source URL replaces bytes, and no prior bundle is rewritten.

Actual current R121 Windows/Rapier metadata and lock
`50221d2aaedf88cd27f7fe1d7cf7e18eaf11a2bfbf48c734a77513e7986d6419`
produce 297 registry crates, one authenticated vendored Naga, six workspace
packages and 583 copied text/proof files / 2,767,040 bytes. All twenty-two
installed-text gaps remain explicit, with no unresolved notice gap after the
thirteen pinned supplements. This inventory and its portable import were
executed locally without Cargo compilation. The focused pinned-record,
collector and package suite passes 59 cases; twelve existing optional actual
asset-bank cases were skipped. An initial sparse-checkout fixture failure and
sandbox junction-creation refusals are retained separately from the corrected
passing run.

The supplied all-route tram bank authenticates Praha's actual `lines.json`;
using it with Ujezd correctly refuses instead of weakening map identity.
Full-city dry planning therefore uses the matching full Praha map, complete
StopBank and the accepted indexed Source Foot start. Dry planning does not
assemble, copy game assets, launch, archive or qualify a release. Complete
source-archive, exact linked-content, legal/distribution and clean-machine
platform review remain required independent work.

The actual full-Praha no-output plan passed with the supplied executable SHA256
`a67813869865cc81a5664531bc95ceaa2739221e510750872e8bd5d4c8ad06d2`,
all eight complete prepared families and the complete accepted StopBank. It
validated 54,928 planned files / 1,536,645,251 bytes, including all 54,177 map
files. The accepted Foot start
`[-4191.708683119387, 2248.0276864637276]` is validated against actual indexed
tile `[52,61]`. `outputCreated` is false and the requested output path remains
absent. No full map/assets were copied. The exact options, full planned hashes
and earlier refused inputs are local evidence, not committed game artifacts.

This input closure does not make the executable a clean distributable build:
its embedded identity reports source `2d858c48d812b56fa3a1074a4608762f7d6c8182`
with `dirty:true`, and the existing binary audit finds 1,591 Windows-user and
1,589 local-toolchain path-string matches. Matched private paths are never
exported into the notice inventory. Clean build/path hygiene, complete Source
archive and exact linked-content/distribution review are the concrete next
packaging work; existing signing/clean-machine/other-platform and runtime
acceptance gates remain separate. Earlier frozen bundles and failed Ujezd
line-identity evidence remain unchanged.

## Reviewed EGL source-header supplement

For the resolved `khronos_api@3.1.0`, collection also authenticates the exact
published `api_egl/api/egl.xml` (167,957 bytes and pinned SHA256), then copies
bytes 0–1219 unchanged into `upstream/khronos-api/source-headers/egl.xml.header.txt`.
The accompanying provenance records the source/archive hashes, exact byte range
and header hash. This retains the Khronos 2013–2017 Materials permission and
disclaimer separately from the Apache root; no complete XML registry is copied.
Package import verifies both pinned header bytes and provenance. Frozen older
notice outputs remain verifiable with their existing explicit source-file gap;
they are not relabelled as containing the supplement. Other generated-source
notices, exact linkage and release review
remain open.

The existing focused test can use an installed public source/cache without a
network request: set `SOP_KHRONOS_SOURCE` to the canonical registry
`khronos_api-3.1.0/api_egl/api/egl.xml`, then run
`node --test --test-name-pattern "reviewed EGL header" scripts/rust-windows-notices.test.mjs`.
It checks actual extraction, collector output, Windows/Linux/macOS package import
and modified/truncated source/header/provenance refusal.

## Reviewed Ash / Vulkan-Headers source notices

For `ash@0.38.0+1.3.281`, the offline collector also retains a small
`upstream/ash-vulkan` supplement. It binds the actual published archive checksum
and Cargo VCS commit `b724b78dac8d83879ed7a1aad2b91bb9f2beb5cf` to the reviewed
`generator/Vulkan-Headers` Gitlink at
`38899bf60605f0a2c50f7968e5c4c9826a824683`. The tracked exact fragments are the
458-byte upstream `LICENSE.md`, the first 165 bytes of `registry/vk.xml` and
the first 339 bytes of `include/vulkan/vulkan_core.h`. They preserve the distinct
Khronos copyright and each file's SPDX expression: the XML says Apache-2.0 OR MIT;
the C header says Apache-2.0. Ash's installed root notices remain included.

Only these reviewed short texts and fixed provenance are needed at package time;
there is no network fetch, ignored audit-file dependency, full registry or new
licence reconstruction. Collection and package import verify their pinned bytes
and provenance; the public full-file hashes and half-open byte ranges remain
recorded as review evidence. Existing frozen packages retain their original
explicit gaps. The observed generator origin does not establish exact linked
contents, which native headers were selected, generated-output obligations, a
complete notice inventory or legal release completeness. Those limits stay open.

To exercise the existing actual archive/output/import case, set
`SOP_ASH_MANIFEST` to the canonical installed public crate
`ash-0.38.0+1.3.281/Cargo.toml` and run the existing notices test suite. No Rust
code generation or game launch is needed.

## Native registry and vendor notices, 12 December

The collector verifies the complete GL, GLX, WGL and two ANGLE extension
XML inputs named in `khronos_api@3.1.0/src/lib.rs`. Each source hash and
byte range was checked against the Cargo.lock-pinned archive. It copies
the opening comment through its closing line break with per-file provenance.
The five headers total 3,872 bytes. Package import checks these bytes against
independent pins even if someone changes the manifest alongside the file.
Earlier EGL-only and pre-EGL layouts remain readable with their original gaps.

The dependency bundle also carries the existing ANGLE, meshoptimizer and
SPIRV-Headers vendor records and five original texts. Import checks the
record hash, parent repository and commit, Gitlink mode and each text digest.
With the same installed source path as the EGL check, run
`node --test --test-name-pattern "reviewed EGL header|reviewed vendor" scripts/rust-windows-notices.test.mjs`.
The vendor test also needs the locked meshopt and spirv registry sources.

Windows offline metadata for sop-native with rapier-physics and the same
lock as R121 produced 611 copied files totaling 2,841,041 bytes across the
297 registry crates, vendored Naga and six workspace packages. Portable
import verified 14 supplement groups. All 22 installed-text gaps remain
visible and covered by supplements. The inventory does not establish exact
release linkage, all generated-output obligations or corresponding-source
delivery. Other hosts still require their own metadata and package checks.
