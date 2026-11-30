# Rust parallel implementation

The user authorized parallel worktrees on 2026-11-29 after updating plan 042.
Stages 5–9 are completion milestones. Stage 4 and all unverified release gates
remain open; starting a lane does not mark its stage complete.

The integration branch is `codex/rust-engine-completion`. The integration owner
maintains native wiring, application update order, shared contracts/exports,
Cargo dependencies/lockfile and the combined acceptance ledger. Each feature
starts from a named tested commit and returns small runnable commits.

First-wave base: `6ad4c105` (core/reference tests, Clippy, release build and live
native bridge seam/underside check). Active worktrees are under
`.claude/worktrees/rust-player-vehicles`, `rust-presentation` and `rust-save-ui`.
They have separate `rust/target` outputs and local lane metadata under ignored
`.codex-attachments/lane.json`. Node packages resolve from the main checkout;
the existing portable toolchain and map data are deliberate junctions. No installs
or map builds were needed. The camera-only refactor was integrated separately as
`a6ec3982` after verifying the moved method's source was unchanged.

| Initial lane | Owned first slice | Boundary / integration |
| --- | --- | --- |
| `codex/rust-player-vehicles` | Source player footing/jump/fall and camera/player module separation; Physical only | `Ground`, `Support`, `Game`; presentation changes coordinated through extraction |
| `codex/rust-presentation` | Foreground animation/model evaluation and retained renderer inputs, followed by materials/avatars | `presentation::ForegroundFrame`, model assets, renderer GPU ownership |
| `codex/rust-save-ui` | Source v1/v2 save decode/migration/validation and lossless compatibility; UI later | Source `SaveData` v2 is the external schema; integration owner adds native commands/storage wiring |

Audio follows once its first recorded-event fields/order have real producers.

On 30 November the user also explicitly requested an additional Claude CLI
worker. The installed CLI 2.1.332 supports `--model opus --effort high`; the
running session resolved to `claude-opus-5-5`, without changing Codex's model.
Its separate `codex/rust-windows-portable` worktree starts at `3c94eff2` under
`.claude/worktrees/rust-claude-packaging`. It owns a bounded Windows preview
folder/launcher/asset-manifest packaging slice, with independent outputs and
CPU-only integrity checks. Main, runtime contracts and device acceptance remain
integration-owned. No installer, publishing or Windows release qualification is
implied by preparing this tool. Other feature lanes remain active.

The first Claude run authored the asset manifest, packager and focused tests,
and built a local171-file preview folder before reaching its account's five-hour
usage limit (reported reset01:10 Prague time). Its files and failed/partial
records are preserved. The save/UI lane takes over review and completion in that
same feature worktree while the quota is unavailable; this does not change the
Codex model or count as a finished package/device qualification.

Traffic, transit and responders must consume the established movement/interaction
contracts; they may not create competing boarding or player transition logic.

## First shared contracts

`sop-core::presentation::try_extract` is called by native refresh. It returns a fixed
owned foreground frame, with map-space double transforms, horizontal velocity,
support level, model identity, visibility and animation inputs. It retains no tile
references and creates no GPU resources. The renderer owns upload buffers,
skeleton palettes and bindings. The current IDs identify the player and foreground
car within one `Game` lifetime. Dynamic city actors now use one host-wide
`CityIds` allocator with generation-bearing identities and non-Clone leases.
Traffic owns admitted vehicles; a shunt transfers the same vehicle and lease to
the loose owner. GPU recovery preserves these CPU owners. City lifetime references
are not added to the source player-save schema; a fresh process creates a fresh
population. Full all-actor world and saved ownership transitions remain open.

World meshes now retain independent `MaterialRange` entries (`FlatLit`,
`TunnelWall`, `TunnelSoffit`). Spatial chunks and GPU pages retain the family;
append and tunnel clipping preserve it independently of visibility/sidedness.
The vertex stride stays 44 bytes. Tunnel shell builders tag wall/soffit families,
and native prepares their retained textures and pipelines before installing pages.
The other current builders use `FlatLit`.

The formed-car lane uses a bounded native meshopt decoder. The installed portable
C++ compiler has no wasm32 target; the first unconditional dependency check failed
before code generation. `meshopt` is therefore a native target dependency, while
the ordinary shared Wasm world/app/render checks remain usable. The old native
codec spike reports explicit unavailability on Wasm. Browser compressed-model
decoding and qualification remain an independent required gate; this is not a
claim of formed-car browser readiness.

`Ground` exposes collision/support, point readiness and revision without references
into retired tiles. `Support` preserves actor-local level selection. Native holds
movement where required ground is not playable. Player work must preserve the
source fixture tests and checked bridge/tunnel routes.

Simulation currently advances synchronously in `Game::tick`: car velocity, car
position/collision, walker movement/support, then host render extraction. UI and
audio are not authorized to mutate that order. There is no asynchronous event bus.
The first sound/interaction outcome events need explicit timestamp, ordering,
delivery and reset semantics before an audio/response lane consumes them.

Save migration begins at the existing TypeScript v1/v2 schema, geographic player
location and validator semantics. Do not serialize `Game` as a replacement format,
discard unsupported progression/vehicle fields, or treat fixture readers as a
complete live save flow. Native geography, storage and restore are integrated by
the main branch after the reader contract is verified.

## Workspace and validation discipline

Every lane uses its own branch/worktree, Cargo target directory, generated fixtures,
save/cache sandbox and capture directory. The installed portable Rust toolchain and
map data can be reused through deliberate read-only paths/links. No concurrent
toolchain installs, shared executable overwrites or map rebuilds.

CPU fixture/unit checks may overlap. GPU scene checks take the project game lock.
Performance captures additionally require all other builds and rendering processes
on the device to stop; the integration owner schedules those explicitly. Never
infer combined performance from separate feature fixtures or the older Stage 3
baseline. Merges require affected-unit checks and a live cross-system check.

Local evidence stays under ignored `docs/evidence/` / `screenshots/`. Worktree-only
component evidence and integrated/native/browser/device acceptance are distinct.
