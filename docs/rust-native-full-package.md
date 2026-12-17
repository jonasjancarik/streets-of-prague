# Full Native portable input package

This extends the existing Windows portable flow; it does not build, run, install
or publish anything. `--profile preview` remains the default. `full-city` selects
the finite current Native catalogue and admitted service launch flags, rather
than the retired Stage 2 two-model copier. `scripts/rust-package.mjs` delegates
to the same canonical Windows implementation.

The full catalogue has 165 public files (64,976,750 bytes): all 14 selectable
Rocketbox bodies and 28 portraits, real role uniforms/clips/actions, installed
world/facade/vegetation/Charles/ironwork/CastleHorizon inputs, the crowd atlas
and animation data, poster images, the street pigeon and all external
recorded audio. Each file has an exact byte/hash identity. Embedded prepared
models, material banks, the grade/noise tables and generated DSP stay in the
supplied executable; the packager does not substitute public provenance files
for compiled banks. Full authenticated images are packaged unchanged; the
process-captured next-start texture preference still acts in the renderer.

Native R follows Source: it changes the radio station while seated in a
four-wheel vehicle and does nothing on foot. The scripted diagnostic `reset`
command remains a scene-replacement stress check at the historical MVP
coordinates; it is not a Source R action or a new-game spawn contract. Older
receipts labelled “ordinary R reset” retain their results as historical evidence.
Actual Source save, menu load and fresh-process resume remain separate gates.

## Explicit inputs and dry plan

Use the already-built, qualified candidate **by its exact immutable path**.
Supply the real existing prepared inputs; do not generate replacements merely
to package. Example variables below refer to operator-supplied existing paths:

```powershell
node scripts/rust-package-windows.mjs build `
  --profile full-city --dry-run `
  --repo $repo --binary $exe --public "$repo/public" `
  --data "$repo/public/data/ujezd_now" `
  --departures "$repo/public/data/praha_now" `
  --near-traffic-cache $near --formed-sedan-cache $sedan `
  --formed-coupe-cache $coupe --tram-model-cache $trams `
  --bus-model-cache $buses --funicular-model-cache $funicular `
  --ferry-model-cache $ferries --boat-model-cache $boats `
  --dependency-notices $notices --out $freshOutput
```

Dry-run reaches the same complete pre-mkdir plan as a real build, hashes input
files sequentially, and prints its file/byte/identity plan. It creates no output
directory, manifest, archive or asset copy and never executes the input binary.
`--zip` with `--dry-run` refuses. Remove only `--dry-run` for an explicitly
authorized real assembly; `verify <folder>` and `archive <folder>` use the same
existing manifest/identity flow. Real assembly/archive/clean-machine launch
remain separate qualification steps, not results of this source-only change.

The default preview launchers remain available. The full play launcher must
select all 18 production flags, cover the whole public catalogue and use all eight
required near/formed/transit banks. Full-city also requires the complete v2 tram route bank, an embedded
Source build identity and a dependency-notice inventory with no missing texts.
Optional source-facade preparations are checked against the exact copied map;
the actual current Native World builder remains responsible for other pages.
No old one-route tram packet is labelled a complete route catalogue.

The original playable map index and transport index are separate identities.
Bus captions authenticate the original Praha catalogue and every declared
timetable shard. The package does not invent a timetable, relabel Praha as
Újezd, or change Source fallback semantics. Other prepared banks retain their
own original map/river/model checks; incompatible combinations refuse.

The combined v2 bank has 3,102 bus and 620 tram signs. The bus-only bank
remains valid for previews. Full Praha uses `--stop-bank-cache <existing directory>`.
Only its two named metadata/range files are read, never the producer's Chrome
profile or receipts. Packaging checks actual Source provenance, ordered complete
records and every compressed image range; Native rederives descriptors from its
Routes and authenticates/decompresses selected RGBA. The actual reader is
Praha-only: a full Praha package requires the bank, whereas an Újezd package
must not pretend that Praha's bank satisfies its streamed map identity.
Non-Újezd maps require a genuine indexed `--start=EAST,NORTH`.

## Country is a separate explicit input profile

Choose `--profile country` with the same full-city inputs, plus
`--countryside-archive <actual Source PMTiles file>` and
`--countryside-elevation <local z12 Terrarium directory>`. The archive must match
the actual pinned 296,894,324-byte Source archive and SHA. Every supplied local
cell must have the canonical `12_x_y.png` name, 256-square PNG shape, valid chunk
checksums and compressed stream, within the Native encoded limit. The manifest
records the exact local coverage and hashes; it never packages unrelated files.

Offline closure means only that supplied archive and the listed local elevation
cells, including all neighbour cells the real Source sample requires. This is
not offline-anywhere acceptance. The actual Native provider falls back to the
canonical online Terrarium endpoint for missing local cells; missing/unavailable
required data continues to hold/refuse. Country/anywhere, full platform/content
and browser gates remain required independently of this packaging choice.

## Portable layout and identity

`play.cmd` starts from its own directory, uses `public`, the selected original
`public/data/<map>` and `assets/native`, and creates the writable `profile` only
on first launch. Saves/settings/logs stay there; no user profile, credentials,
private cache, source tree, toolchain or arbitrary public glob is copied.
Recovering or changing next-start quality does not rewrite package assets.

PE x64 imports, system-DLL policy, host-path diagnostics, no-link/no-junction
checks, finite count/size limits, original map closure and licences remain in
the canonical flow. Every file and exact executable gets SHA-256 identity.
The embedded executable Source identity is self-reported; packaging checkout
identity is separate and never stands in for it. Corresponding-source provision
and any missing release obligations stay explicit. Notices include the actual
vendored Naga provenance as well as Native dependencies and original credits.

The same finite manifest is used by the implemented macOS/Linux folder and
mode-preserving archive adapters; see [Unix readiness](rust-native-unix-readiness.md).
This Windows PE/launcher implementation makes no cross-build,
clean-machine, device, performance or other-platform acceptance claim.

## Matching project source

Use the same native package CLI on any supported host. Supply an already
verified package folder and a clean checkout at the embedded revision.

```text
node scripts/rust-package.mjs source <package-dir> --repo <checkout> --out <new-file.tar.gz> --dry-run
```

Omit `--dry-run` to write the separate source archive. Use a fresh name
outside both inputs. The command checks the package again and refuses dirty,
unknown or mismatched identities. A dry run checks the inventory and space,
without streaming the files. A write checks each Git blob and records its
SHA-256, Git identifier, length and executable mode in
`streets-of-prague/native-source-manifest.json`. Keep the returned archive
digest alongside the package digest. Discard incomplete outputs on failure.

The companion includes the locked Rust project, vendored code, original
TypeScript, build scripts, tracked assets, pipeline, notices and build guides.
It omits Git history, local saves, working changes, generated maps and
untracked inputs. Fetch external dependencies from the lockfiles and provide
the matching map and bank inputs separately. The source tree can be built
without Git, in which case the executable will have unknown source identity.
For the release identity procedure see [Native build identity](rust-native-build-identity.md).
The recorded commit is self-reported by the executable. Independent rebuild,
third-party source obligations, archive testing and distribution review remain open.

## Checks in this source-only return

The existing packager test target covers the full catalogue, distinct bus/map
launcher paths, exact executable identity, complete dry plan/no output, missing
input refusal, country transport rejection, path safety and map closure. The
actual finite public catalogue is stream-hashed. No real assets/map data were
copied, no archive or executable was produced, and no game/device was run.
