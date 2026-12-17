# Native macOS and Linux build/package readiness

The host adapters admit `x86_64-unknown-linux-gnu`, `x86_64-apple-darwin` and
`aarch64-apple-darwin`. They share the Windows clean-source/remap policy, Native
identity record, runtime asset specification, complete map/bank checks, Source
save/profile semantics and notice provenance. No game rules, renderer, audio
policy, physics solver, SDK installation or permissions are changed here.

This return was checked on Windows using byte/package fixtures. No macOS/Linux
compiler, SDK, CI job, game, audio/GPU device or extracted game package was run.
Only Windows gnullvm and Wasm targets are installed in the current local SDK.
These are runnable **readiness tools**, not a platform release/compatibility or
reproducible-build certificate. The existing [Windows recipe](rust-native-build-identity.md)
and `scripts/rust.ps1` behavior remain separate and unchanged by the host CLI.

## Actual host preparation and explicit build boundary

Use a full, clean chosen checkout; keep the user's working checkout intact.
Plan refuses sparse/dirty/hidden/linked build inputs, an existing target, implicit
Cargo configuration and conflicting inherited build/compiler/linker flags.
The exact tracked instruction-only `.claude/skills` alias is authenticated and
reported under the shared [source policy](rust-native-build-identity.md); other
links and submodules remain refused. Do not silently clear flags in a wrapper. The fresh target must be outside
the checkout, tool homes and any mutable `rust/target`.

Prepare (outside this recipe) the exact Rust version in `rust/rust-toolchain.toml`,
currently 1.100.1, for the matching real host; a complete existing LLVM installation
with `clang`, `clang++`, `llvm-ar` and (Linux) `ld.lld`; and the actual generated
Source map/assets. Tool/SDK versions, resolved paths and selected SHA256s are
recorded locally. LLVM driver invocation names (notably `ld.lld` and `clang++`)
are preserved separately from their resolved executable hashes, and the mapping
is rechecked after compilation. LLVM/SDK distribution/source/licence review remains required;
selected component records do not hash every SDK header/runtime or authenticate
an installed distribution archive. No installer is run by plan/build.

On Linux, CPAL0.18.2 needs ALSA development files; Gilrs0.11.2 needs pkg-config
and libudev metadata. The plan probes `alsa`, `libudev`, `wayland-client`,
`wayland-cursor` and `xkbcommon` through the actual pkg-config. Ubuntu CI declares
`pkg-config clang lld libwayland-dev libxkbcommon-dev libasound2-dev libudev-dev`.
Actual runtime display/driver/ALSA device/controller availability is a later gate.
No group, realtime or device permissions are changed. See the exact locked
[CPAL primary documentation](https://docs.rs/crate/cpal/0.18.2) and
[Gilrs primary documentation](https://docs.rs/crate/gilrs/0.11.2).

On macOS, provide a real installed macOS SDK/Xcode command-line-tool selection.
Plan resolves it using `xcrun`, records its version/build and SDKSettings hash,
and records the selected linker. CPAL0.18.2's documented CoreAudio minimum is
macOS14.2; the explicit deployment target cannot be older. SDK availability,
Metal/window frameworks and audio behavior still require the real platform.
No Apple SDK files are redistributed. Windows-only APIs remain cfg-gated:
Windows hosted build CI uses its existing SDK setup, while the separate shipping
Windows recipe retains pinned LLVM-MinGW/UCRT rather than pretending that a Unix
SDK can substitute for either Windows toolchain.

Ordinary commands on a matching host (all paths are explicit existing inputs):

```sh
node scripts/rust-native-host-release.mjs native-release-plan \
  --target x86_64-unknown-linux-gnu \
  --checkout "$clean_checkout" --target-dir "$fresh_target" \
  --cargo-home "$cargo_home" --rustup-home "$rustup_home" --llvm-root "$llvm" \
  --public "$source_public" --data "$source_public/data/praha_now"
```

For Apple Silicon choose `--target aarch64-apple-darwin`; for Intel choose
`--target x86_64-apple-darwin`; both also require `--deployment-target 14.2` (or a
reviewed newer value). The installed Rust/Cargo/compiler host must match: these
commands do not claim cross-compilation or universal/fat output.

Plan creates no target and invokes no Cargo. After reviewing it and coordinating
disk/build ownership, use the same arguments with `native-release`. That mode
alone creates its fresh target and invokes locked/offline single-job Rapier
release compilation. It rechecks source HEAD/lock, recipe, selected tools/SDK
records and named map index after Cargo finishes. Missing Cargo cache inputs
remain an error. The recipe adds no network/download step; Cargo's offline flag
is not an operating-system network sandbox for arbitrary third-party build scripts.

Both hosts use shared encoded Rust and C/C++ path remaps plus SOURCE_DATE_EPOCH
from the actual commit. Linux plans suppress build IDs; macOS plans suppress UUIDs.
The actual ELF/Mach-O bytes must match that policy, native architecture, clean
embedded identity and strict physical-source/tool path audit. macOS minimum OS
is read from the executable, not inferred from a requested flag. Dirty or
unstamped output cannot become a clean-source claim. `sourceCommitVerified` and
`reproducibleBuildVerified` remain false until their independent gates are done.

## Same finite package and target-specific notices

On the matching host, after the correct locked dependencies are installed:

```sh
RUSTUP_TOOLCHAIN="1.100.1-$target" RUSTUP_NO_UPDATE_CHECK=1 \
node scripts/rust-windows-notices.mjs --out "$fresh_notices" \
  --target "$target" --features=rapier-physics
node scripts/rust-package.mjs build --target "$target" \
  --binary "$fresh_target/$target/release/sop-native" \
  --public "$source_public" --data "$source_public/data/praha_now" \
  --dependency-notices "$fresh_notices" --profile full-city \
  --start=-4191.708683119387,2248.0276864637276 --out "$fresh_package" \
  --dry-run
```

Use the exact installed host toolchain verified by the release plan. This explicit
selection avoids rustup attempting to install the separate browser/Wasm target
while collecting native-only offline metadata. The collector accepts the bare
Native feature name and qualifies it for Cargo itself.

Also supply all eight genuine prepared banks and complete StopBank/departure
inputs using the existing [full-city command](rust-native-full-package.md).
They are not optional or synthesized by this example. Dry plan writes nothing;
remove `--dry-run` only when actual inputs are accepted and assembly is coordinated.

The existing collector's Windows default and notice schemas1–4 remain preview
compatible. Unix schema5 binds the exact target, lock, feature proof and collection
command; the importer rejects Windows inventory used as Unix proof. Existing
exact pinned upstream supplements and canonical vendored Naga evidence are
retained. A missing Unix-only text stays missing and prevents a full profile;
licence expressions/URLs do not stand in for texts. No current real Unix notice
inventory, corresponding Source archive or legal compliance claim is made here.

The shared finite packager inspects ELF64 little-endian x86_64 or thin Mach-O64
for the selected architecture; fat/universal, foreign/private dependencies,
embedded runtime search paths and unsupported targets refuse. System dependency
records are byte inspection, not proof of dlopen/transitive/runtime closure.
It copies the same complete assets, map, banks and notices once. Unix folder
schema records its target, actual binary identity and `play.sh`/`play.command`;
executable modes are set and rechecked on Unix. Launchers resolve their own folder,
quote each fixed argument, forward `"$@"`, and use the same first-run `profile`
and `profile/last-run.log`. No existing user profile is included.

`node scripts/rust-package.mjs verify "$fresh_package"` rederives byte identities,
dependencies, launcher content, maps and notices. Windows ZIP/archive behavior is
unchanged; Unix `--zip` remains refused. For an already verified Unix folder:

```sh
node scripts/rust-package.mjs archive "$fresh_package"
node scripts/rust-package.mjs extract "$fresh_package.tar.gz" --out "$fresh_extraction"
```

Archive writes a fresh sibling `.tar.gz`, streaming the exact manifest catalogue
with canonical USTAR headers, directories/binary/launchers 0755 and other files
0644. The writable profile is excluded. It checks every input's size/hash while
streaming; it never invokes host tar or the game. Existing archive/output paths
refuse. Extraction requires a fresh directory under an existing real parent,
checks bounded headers and gzip/content hashes, exact declared entries, modes,
end blocks and complete package integrity. It refuses traversal, links, special
entries, duplicate/case-colliding paths, undeclared files and malformed/oversized
payloads. Only this canonical archive format is accepted, not arbitrary tar.
A failed operation retains its partial output for diagnosis and never reports it
as a verified package; use another fresh output after correcting the input.

Windows fixtures inspect actual encoded modes and CLI round trips; they do not
prove Unix filesystem permissions. Unix extraction sets and verifies actual
executable modes. Real host archive/extraction and clean-machine gameplay remain
required, as do target-specific notices and full data/asset closure.
macOS signing/notarization/quarantine handling remains required; no security
bypass command is supplied. Native desktop helpers still need real-device checks.

- Linux uses Zenity or KDialog for file selection, wl-paste on Wayland or
  xclip on X11 for explicit address paste, and espeak-ng for opt-in narration.
- macOS uses osascript for file selection, pbpaste for explicit address paste
  and say for opt-in narration.
- Set `SOP_NARRATION=1` before launch to request speech. Check cancellation,
  missing helpers, Unicode paths, focus and permission denial on each desktop.
  No clipboard or speech permission is needed to generate the separate
  [project source archive](rust-native-full-package.md#matching-project-source).

## CI and remaining acceptance

The existing Windows job keeps its previous Cargo gates. New Unix jobs name
Ubuntu24.04 x64, macOS15 Intel and macOS15 arm64 explicitly and verify the actual
Rust/Node architecture. Runner labels follow GitHub's
[primary runner inventory](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
Hosted images/action tags remain moving build environments, not pinned release
tool distributions. No remote CI was invoked by this return.

Unix jobs check format, all-target declarations, all test compilation, existing
source-independent Core route tests, finite package/notice fixtures, and Native
default/Rapier release builds. The actual generated `public/data` is deliberately
untracked, so those jobs do **not** call map-backed test executables or claim they
passed. Complete data-backed runtime tests, physical control/collision/save and
device/audio/GPU acceptance on each real host remain required.

Local checks: `node --test scripts/rust-native-platforms.test.mjs` (12 pass),
existing notices (12 pass), existing Windows packaging (42 pass,13 actual-input/
toolchain skips). Earlier sparse-fixture and Windows junction-permission setup
failures were preserved; the complete existing fixtures passed after their real
tracked inputs and normal junction-capable execution were available.

Ordered next gates: matching host plan/build and exact binary/notice/full-city dry
plan; coordinated mode-preserving archive/extraction plus clean-machine launch;
then full real-map gameplay/save/audio/GPU/controls and Apple distribution review.
