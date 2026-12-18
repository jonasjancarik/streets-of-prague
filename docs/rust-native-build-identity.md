# Native identity and published web version

In a streamed Native city, F1 → W → U opens the build identity panel. Its pointer
footer uses the same actions. Opening it makes no request. R explicitly checks
the existing `https://play.streetsofprague.com/version.json`; B explicitly opens
the published web game through the existing fixed-link launcher. W returns to
Web services, and F1/Esc/P restores the prior pause state. A failed launch leaves
the fixed URL visible.

This adapts `src/update.ts`'s version document and fifteen-minute interval. It
reports whether the published **web** build differs; it does not announce or
download a Native update. Native keeps manual checks by default.
In an identified interactive streamed city, A in the version panel toggles automatic checks for this session. Enabling checks requests the current published web version subject to the same cooldown. Turning checks off cancels an outstanding automatic request and preserves manual checks. This setting is independent of telemetry, which intentionally defaults off and requires explicit consent.

With `--stream --check-web-version`, an identified interactive build also checks
on city load and return from hidden state. Manual and automatic requests share
one cooldown. Automatic checks survive panel departure. Manual checks cancel
on departure. Both reject stale scene results. A difference appears in Settings
and on the start screen (behind any graphics driver warning). Open F1, W, U in
the game to inspect the versions. Requests have a 16 KiB response bound, a 12-second outer timeout and the existing Graph budget
loans (64 KiB retained UI state, 1 MiB request). Failure leaves offline play
available. Only `game` is required, so older Source documents remain compatible;
optional build/map metadata is typed and bounded. No save schema changes.

Cargo's Native build script records the source actually being compiled. It
embeds a bounded `sop-native-build/1` record, exposed by `--build-identity`,
`--version`, the panel and existing status/capture JSON. Source commit and dirty
state are self-reported build provenance, not reproducible-build verification.
Builds without Git or a stamp explicitly report unknown identity. Runtime never
reads the current checkout to infer an executable's source.

The Windows packager reads the exact supplied executable without running it.
It carries the authenticated canonical embedded record into the manifest,
checks a supplied source-commit claim against that record, and rechecks the
record during package verification. It keeps `sourceCommitVerified: false`.
Unstamped older binaries remain identified by their actual SHA-256; packaging
does not substitute the packager's checkout identity. Multiple, truncated or
noncanonical records refuse packaging. Corresponding-source archive, exact
linked-content review, legal review and release completion remain separate work.

Focused checks: `node --test scripts/rust-package-windows.test.mjs` passed
33 tests with 11 unavailable real-bank cases skipped. Its first sandbox run
could not create three local junction fixtures (EPERM); the same complete suite
then passed with workspace-local junction permission. Parser/type checks and
the affected Native tests are recorded in the return manifest. No live version
request, browser launch, Native executable or device test is claimed here.
The existing `scripts/rust-controls-help-check.mjs` now includes the ordinary
offline identity panel in its current language/pause/capture route. Its device
execution remains for Root's shared candidate; it makes no R/B request.

## Explicit clean Windows release recipe

`scripts/rust.ps1 native-release-plan` inspects a chosen **full, clean** Git
checkout and prints a local JSON plan. It creates no target, invokes no Cargo
build and does not change the checkout. `native-release` repeats that same
preflight and then performs the planned build. Ordinary `rust.ps1` Cargo
passthrough is unchanged. Neither mode deploys, packages assets or runs the game.

Use a separately reviewed clean checkout; do not stage/reset the current working
tree to manufacture a clean stamp. A full checkout is required: sparse,
skip-worktree, assume-unchanged, submodule and tracked build-input links refuse.
The release planner compares the lockfile bytes and mode with the tracked Git
blob before compilation. A fresh checkout keeps `rust/Cargo.lock` at LF even
with automatic CRLF conversion. The source companion checks its SHA-256 again.
The sole instruction-metadata exception is the repository's exact `.claude/skills`
Git mode120000/blob `2b7a412b8fa0fb7e985b0793321bd4e698f2b6cd`: its bytes
`../.agents/skills` must name the real internal tracked instruction directory, with
no linked target ancestors. The alias is authenticated and reported in
`source.metadataAliases`, never traversed as build input. Windows Git
`core.symlinks=false` may represent that same blob as a regular file; its exact
bytes are checked. Other links, changed targets and source-escaping aliases refuse.
Never install tracked-path junctions into another checkout before Git checkout,
sparse or merge operations. The recipe checks real tracked files and ancestors,
actual HEAD/game description/commit time, the current lock SHA-256, native
workspace version and pinned Rust channel. Dirty or untracked inputs refuse.

The following is the complete build invocation. Substitute the absolute paths
for a clean checkout and installed pinned SDK. The target must be an **absent**
child of an existing directory, outside the chosen source checkout, registry,
toolchain and every mutable `rust/target` tree. The first command only plans;
the second command compiles and must be coordinated with other builds/disk use.

```powershell
$releaseCheckout = 'C:/build/streets-of-prague-clean'
$releaseTarget = 'C:/build-output/native-reviewed-commit'
$releaseSdk = 'C:/installed/sop-local-rust'
$releasePublic = 'C:/game-inputs/streets-of-prague/public'

& "$releaseCheckout/scripts/rust.ps1" native-release-plan `
  --checkout $releaseCheckout --target-dir $releaseTarget `
  --toolchain-root $releaseSdk `
  --public $releasePublic --data "$releasePublic/data/praha_now"

# Only after reviewing the printed plan and coordinating this build:
& "$releaseCheckout/scripts/rust.ps1" native-release `
  --checkout $releaseCheckout --target-dir $releaseTarget `
  --toolchain-root $releaseSdk `
  --public $releasePublic --data "$releasePublic/data/praha_now"
```

The public/data paths name the real existing qualified Source inputs. Generated
map data need not be present in a fresh source checkout; this recipe does not
generate, copy or substitute it.

The SDK layout is the existing `.local-rust`: `cargo`, `rustup/toolchains` and
the pinned `llvm-mingw-20261117-ucrt-x86_64` directory. `--llvm-root` can select
the same pinned LLVM installation at another absolute location. The current
recipe checks Rust/Cargo 1.100.1 for `x86_64-pc-windows-gnullvm`, Clang/LLD
23.1.6 commit `5b10d2d74929eae78912771222c9855af97496f4`, actual Rustup
compiler selection and sysroot, and records executable/component SHA-256s.
It also verifies the installed PE `--no-insert-timestamp` help and both C/C++
drivers' mapping support with `-###` dry runs (no object/executable emitted).
Tool DLLs, LLVM configuration and installed Rust manifest hashes are recorded;
this is not an independently authenticated complete SDK/source archive.

Cargo runs `build --locked --offline --release --target
x86_64-pc-windows-gnullvm --package sop-native --bin sop-native --features
sop-native/rapier-physics --target-dir <fresh-target> --jobs 1 -vv`.
It uses the actual selected Cargo/Rustc/linker/CC/CXX/AR paths and a private fresh
output tree, preserving the existing release profile and Source asset feature.
No cache or qualified Root binary is overwritten. Required registry/target
components must already be installed: a missing offline dependency remains an
ordinary failure rather than an implicit download or lock change.

The environment uses `CARGO_ENCODED_RUSTFLAGS`, with unit-separated arguments,
to map both Windows and slash path spellings to fixed `/sop/source`,
`/sop/toolchain`, `/sop/cargo`, `/sop/llvm` and `/sop/target` roots. Specific
roots follow parent roots because Rust's textual remapping uses the last match.
Relative source paths remain relative. `SOURCE_DATE_EPOCH` comes from the actual
commit, not an override. The pinned cc-rs 1.12.0 supports
`CC_SHELL_ESCAPED_FLAGS=1`; quoted C/C++ file/debug/macro prefix maps and fixed
compilation directories preserve spaces in paths. The selected PE linker gets
`--no-insert-timestamp`. These policies are described in the primary
[Rust remapping documentation](https://doc.rust-lang.org/rustc/remap-source-paths.html),
[Cargo configuration](https://doc.rust-lang.org/cargo/reference/config.html) and
[Clang command reference](https://clang.llvm.org/docs/ClangCommandLineReference.html).

Conflicting inherited Rust/C/C++/linker/profile/target/build-stamp variables and
implicit Cargo configuration refuse; the recipe does not silently clear them.
Git worktree/index/object-selection overrides refuse too. Non-source-selecting
Git environment policy remains in effect, with filesystem-monitor/untracked
cache disabled for the clean-source read. The JSON plan contains local paths:
keep it and logs as local build evidence, not public package inputs.
`SOP_NATIVE_PUBLIC`/`SOP_NATIVE_DATA` are explicit, with the selected map index
hash recorded; they are runtime/qualification inputs, not a complete asset or
map closure. Existing full-city package checks still authenticate that closure.

After compilation, the recipe rechecks source HEAD/description/lock/cleanliness,
named map input and tool component hashes. It reads the **actual supplied PE**
without executing it, requiring x64/PE32+, zero PE timestamp, exactly one
canonical build record with the planned source/version and `dirty:false`, the
existing strict private-path audit, and absence of physical remap roots. Rust
remapping is best-effort; raw path literals or prebuilt dependencies can still
make this final audit fail. No stripping/redaction or manufactured identity is
used to turn failure into success. Failure leaves the owned output/logs for
inspection and does not publish a success result.

Successful output is `native-release-result.json`, including exact executable
SHA-256 and `packageInput` (`binary`, actual embedded `sourceCommit`,
`strictSourcePaths:true`). Pass those fields to the existing full-city packager
alongside the genuinely authenticated notices/map/eight preparation banks. The
packager continues to derive identity from the executable and to report
`sourceCommitVerified:false`; it does not trust a clean claim from this plan.
Byte-for-byte reproducibility requires a second independently coordinated build
and comparison, and remains `reproducibleBuildVerified:false` here.
Corresponding Source archive, exact linked-content/legal review, package
assembly and extracted clean-machine acceptance remain separate required work.

Focused Node fixtures exercise real miniature Git checkouts, hidden/dirty-source
refusal, remapping/space encoding, real installed tool probes without compilation,
actual PE/stamp/path bytes, and PowerShell mode dispatch/passthrough with a local
test executable. They do not qualify a game release. No Native/Cargo release
build, asset assembly or device run was performed for this recipe return.
