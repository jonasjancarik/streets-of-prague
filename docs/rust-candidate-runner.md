# Guarded candidate runs

`scripts/rust-candidate.ps1` / `scripts/rust-candidate.mjs` parameterize the existing R165b build/freeze and R161 exact-case recipes. R167 and R168 are the next two timed batches; R166 is a historical baseline, not one of those two. Root retains integration and serialized device ownership. This runner does not implement observers, infer visual correctness, change release options, or launch any scenario automatically after a build.

Run from the canonical repository. A fixed slot can instead supply its source path and slot name; the target directory is read from `.codex-attachments/rust-active-state.json`. Cargo always runs through the **canonical** `scripts/rust.ps1` with an explicit source manifest, `--locked --offline`, portable gnullvm clang/ld.lld, and the slot target. Integration defaults to `-j2` (or explicit `--jobs 1`); workers enforce `-j1`. `CARGO_INCREMENTAL=0` is preserved. No sccache or incremental change is made. `cargo-sweep` was not found on PATH or in the portable Cargo bin during this delivery; no periodic sweep is active or installed.

```powershell
# Read-only: commands, source fingerprint, free space, fixture warnings.
node scripts/rust-candidate.mjs plan --batch R167 --root . --slot integration

# Exclusive output: .codex-attachments/r167-playable-batch.
node scripts/rust-candidate.mjs build --batch R167 --root . --slot integration `
  --cases .codex-attachments/r167-case-names.json `
  --work 'Describe the newly connected behavior and affected contracts'

node scripts/rust-candidate.mjs freeze --batch R167 --root . --slot integration --mode native
node scripts/rust-candidate.mjs freeze --batch R167 --root . --slot integration --mode wasm
node scripts/rust-candidate.mjs prepare-qa --batch R167 --root . --slot integration
```

The default stages are Native feature/default and no-physics strict checks, Wasm strict, the five library test executables and Native binary tests, **one** Native production build, and one Wasm production build. R167 needs both outputs. `--native-only` explicitly omits Wasm gates/production for a future Native-only change; nothing is skipped by guessing affected contracts. With `--cases`, exact CPU cases run immediately after the test executable builds and before production. Every unsuccessful stage stops the run. `--stages native-strict,native-production` explicitly selects a smaller check; its receipt is not a full candidate qualification. `--practical` explicitly uses the previous `rustc -C opt-level=1` correctness build instead of the default unchanged opt3 production; freezing records the distinction. Do not rebuild an already successful production just to freeze it.

For a justified Native binary CPU regression, `--native-test-unoptimized` applies
`profile.release.package.sop-native.opt-level=0` only to `native-test-build`.
Dependencies retain their existing profiles; production and strict-check commands
are unchanged. The exact override and executed positive case remain in receipts.
Use it with an explicit case list; it does not request the whole test suite or
qualify performance. This avoids requiring an optimized Native unit executable
just to exercise a CPU ownership/readiness transition.

Case files have the existing suffix-list shape:

```json
{"common":["existing_unique_case_suffix"],"native":["existing_unique_native_suffix"]}
```

Tests are discovered from the actual successful Cargo JSON artifacts using `--list`; a suffix must match exactly one real test. Each execution requires exit zero **and** `1 passed`. Existing ignored actual-data cases remain opt-in through this explicit list. There is no new reference corpus or default all-tests expansion.

Before each phase and every ten seconds during an owned child, free space must be at least **25 GiB**. A breach is logged and terminates only the child PID/process tree created by that phase. No global Cargo/game enumeration or kill occurs. The child PID/start time and failure remain in the receipt. Source HEAD, tracked binary diff, status and nonignored untracked content are fingerprinted before and after each stage. A change stops further work; it never resets a checkout. Static literal `include_bytes!`/`include_str!` findings are **warnings**, because cfg, comments and raw strings are not interpreted by that lightweight scan; Cargo remains authoritative. Missing fixtures are setup issues, not map-data or gameplay failures.

The environment includes canonical `SOP_NATIVE_PUBLIC`, `SOP_NATIVE_PUBLIC_ROOT`, `SOP_NATIVE_DATA=public/data/praha_now`, `SOP_POLICE_ROUTE_DATA`, and **`SOP_TEST_UJEZD_DATA=public/data/ujezd_now`**. Source fixtures must be genuine checked-out tracked files. Do not use tracked-path junctions during checkout/merge/sparse operations.

`result.json` stores explicit stage scope/subtype, UTC start/end, monotonic seconds, free bytes/GiB before/after, child identity, commands, positive result, artifact SHA, source fingerprint, and a hash plus snapshot of the shared active-state ledger. Optional `--timing <json>` copies the caller's real `workerReturnedAt`, `integratedAt`, or device-queue timestamps; the runner never invents historical times. `--work` records the actual new delta. Root updates the shared R167/R168 ledger from these receipts.

Freezing accepts only the exact successful Cargo artifact, rechecks its build-time hash, copies exclusively, and hashes the copy. Native goes into `.codex-attachments/qualified-binaries/<sha8>`; Wasm bindgen 0.2.130 creates an exclusive `<batch>-browser-pkg`, with hashes of **all** package files. Existing packages and failed evidence are never overwritten. The qualification worktree is the fixed `rust-qualification-r165b`: `prepare-qa` requires committed runtime source, checks clean QA tracked state and absence of known fixture junctions, moves **only** the existing ignored `rust/browser/pkg` atomically into an exclusive same-volume `.codex-attachments/pkg-before-...` archive, checks out the exact committed source without force, then copies/verifies the frozen package. Only canonical Root's exact three protected user documents (`plans/README.md`, `plans/042-rust-engine-port.md`, `docs/rust-engine-architecture.md`) may differ: their hashes remain in the freeze fingerprint and they are never copied, committed or deleted by the runner. Any other dirty/untracked file prevents QA publication. All prior receipts remain in place. A failed checkout/copy leaves the archive intact.

Scenarios are explicit, existing observers; Main supplies a small JSON spec and owns the device lease:

```json
{"backend":"native","script":"scripts/rust-rapier-r2-smoke.mjs","args":["--binary={binary}"]}
```

```json
{"backend":"wasm","script":"scripts/rust-browser-smoke.mjs","args":["--source-world","--materials","--detailed","--rapier","--traffic","--assets={assets}"]}
```

```powershell
node scripts/rust-candidate.mjs scenario --batch R167 --root . --slot integration --spec .codex-attachments/r167-native.json --attempt 1
# Then the separately queued browser spec; append only the actual needed existing flags.
node scripts/rust-candidate.mjs scenario --batch R167 --root . --slot integration --spec .codex-attachments/r167-browser.json --attempt 1
node scripts/rust-candidate.mjs classify --batch R167 --root . --slot integration `
  --phase scenario-native-attempt-1 --category setup-observer --subtype fixture-path `
  --reason 'Actual reviewed cause and receipt; never classify by an error-string regex'
```

`{root}`, `{qa}`, `{binary}`, `{assets}` are exact path substitutions in individual argument strings, never shell commands. Scenario scope is `gpu-visual`, but failure cause initially remains `unclassified`; a setup/observer error is not automatically a GPU failure. Manual review categories are `setup-observer`, `cpu-logic`, `gpu-visual`, with explicit subtype/reason. Successful observer exit still leaves visual review pending and `performanceQualified=false`. Classification can be appended after source advances without altering the frozen failure.

Each scenario writes exclusive `scenario-native-attempt-N` / `scenario-wasm-attempt-N` logs and a separate immutable `.json` phase receipt. Retries require a fresh positive `--attempt` (1..999, default1), preserving prior failed/setup receipts. Scenario completion **never writes `result.json`**, so an already-frozen Native correctness run may overlap the remaining Wasm CPU build without erasing its newer build rows. Build/CPU phases retain their single writer; Root still serializes GPU ownership. Classification resolves either the build row or the separate scenario receipt. The focused self-check simulates a stale scenario snapshot, a newer Wasm build row and two attempts, and proves that the build result and failed first attempt remain unchanged.

## Historical carrier quarantine

Only the following stale include-source assemblies are gated behind the nondefault `legacy-source-carriers` feature; files/tests are preserved. Normal Render library and Native binary/unit targets remain enabled. This is not a claim that the old assemblies now compile when opted in: repairing their outdated host inventory is separate work.

| Package / targets | Concrete preserved failure and current source proof |
| --- | --- |
| Native: `native_cycles`, `native_mission_passenger`, `native_foot_courier`, `native_signals`, `native_person_contacts`, `native_cycle_view` | R144b `native-test-types.log`: included `native_traffic.rs` now requires `crate::native_player_vehicle::OriginalRetired`; these old carrier roots omit that module. |
| Native: `native_cycle_scene` | R181 worker `graph-bus-native-compiler-test-declarations-retry.log`: obsolete source embedding cannot resolve `native_cycle_view`'s `mod natural` (E0583). The canonical Native binary/unit target compiles and executes the current module; this carrier remains selectable with the existing opt-in feature. |
| Native: `native_traffic` | Same log: old two-argument life callbacks versus the actual three-argument callback, plus missing player owner module. |
| Native: `native_police` | Same log: incomplete host has no `native_physics` / `native_physics_main` despite included full Source Police Scene contracts. |
| Native: `native_physics_main` | Same log: included real enabled tests require `crate::native_police`; this tiny former R1 carrier does not declare it. |
| Native: `native_mission_progress`, `native_mission_runtime` | Same log: included mission host/fetch now needs actual `native_parking_registry` and retained `native_fire_sources`; both carrier roots omit them. |
| Render: `building_stone_gpu`, `native_stone`, `tram_wires` | R144 `affected-test-types.log`: old source embeddings omit canonical filtering/texture resolution/antialiasing host modules (and old `mod filtering` placement). Current files retain those pre-integration inventories. |
| Render example: `plaster_mips_gpu` | Presentation `cargo-slots/presentation/r166-render-clippy-3.log`: three actual E0433 failures; included `building_plaster_mips.rs` uses canonical `crate::texture_resolution`, absent from this example. Production Render `--lib` passed separately. |

Explicit archaeology/repair example:

```powershell
./scripts/rust.ps1 test -p sop-native --test native_traffic --features legacy-source-carriers --no-run --locked --offline -j1
```

No `autotests=false`, `autoexamples=false`, workspace exclusion or production feature is removed. `--all-features` deliberately opts the old carriers back in. Dev-only line tables plus dependency opt2/debug0 reduce development debug output; release profile, binary identity and linker remain unchanged. No speedup is claimed without measurement.
