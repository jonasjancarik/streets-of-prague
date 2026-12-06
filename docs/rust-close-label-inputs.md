# Full-Praha close-label inputs

The close-wall reader and Native close-job `Capped` source both applied a 256 KiB limit to an entire neighbor tile JSON. The label reader then decoded all terrain/building/stair fields into `TileMetadata`, discarded them, and decoded the same roads again. Valid `praha_now` data has 49 of 14,595 indexed tiles above that limit. The largest is `55_41`: 379,794 bytes, of which the original drive/walk lexemes occupy 19,764 bytes (19,630 after JSON normalization; 60 rows, 39 eligible unique named roads). This is an input admission defect, not missing street geometry or artwork.

The reader now uses the existing 512 KiB whole-neighbor envelope also used by parking metadata. A borrowed projection validates complete JSON syntax, exact requested i/j and the same finite box/0.02 tolerance against `MapIndex::tile_bounds`. Drive and walk remain required and each complete `Street` is decoded once; drive precedes walk, the existing eligibility filter and first-ID duplicate rule are unchanged. Only the unrelated geometry DTO allocation is removed. World loading continues to validate and build that geometry separately. Raw manifest/address/neighbor SHA and ordering remain the label input digest; no road field, Source direction/junction rule, map data, graph, RNG or simulation owner changes.

Source `streetPlates.ts::streetCorner` uses named road endpoints, node sharing, width, facing and distance. It does not need terrain triangles, areas, plots or unrelated flights. The existing resolver and real glyph/artwork consumers are unchanged.

`labels::INPUT_PHASE_BYTES` names the existing 24 MiB reservation inside the existing 64 MiB job. Retained inputs still must fit 8 MiB. Before road allocation, an allocation-free borrowed row count prepays typed Vec slots (including growth overlap), numeric/string payload and scratch, together with current addresses/roads, manifest, hashes and the actual raw Vec capacity. Escaping Vec growth is checked before reserve. Address staging is included in the same peak. `Inputs::peak_bytes` flows into `Complete::peak_bytes`; Native retains the same Cache job permit through IO, preparation, cancellation and result publication. The 8192 eligible-edge and 20M work guards remain unchanged.

The existing `frontage_label_preflight` gains an input-only measurement option. It measures full **home** `TileMetadata` heap requests separately from the actual projected **3x3 neighborhood plus addresses** fetch, so these scope differences are explicit. Its single-threaded allocator counter is linked only into this CPU tool, reports actual requested retained storage and conservative old/new realloc peak, and refuses an invalid measurement scope. No game allocator, render/GPU budget or worker is added. Normal tool mode reports the same new input counters before continuing the existing World/cluster/artwork checks.

Run the bounded real case after compiling the example in the gameplay slot:

```powershell
$env:CARGO_TARGET_DIR="$PWD/.codex-attachments/cargo-slots/gameplay"
./scripts/rust.ps1 build --manifest-path .claude/worktrees/rust-browser-scheduled-bus/rust/Cargo.toml `
  -p sop-world --example frontage_label_preflight --features landmark-assets --release -j1 --locked --offline
& ./.codex-attachments/cargo-slots/gameplay/release/examples/frontage_label_preflight.exe `
  "$PWD/public/data/praha_now" `
  "$PWD/.claude/worktrees/rust-browser-scheduled-bus/.codex-attachments/labels-55_41.json" `
  55_41 --label-inputs-only
```

Focused library cases are `building_close::labels::input::tests::road_projection_preserves_authentication_order_filter_and_preallocation_refusal` and the explicitly ignored actual-data case `actual_praha_oversized_neighbors_keep_complete_original_road_projection`. The latter reads the real 49 oversized originals, compares every parsed Street field and order against the original full `TileMetadata` path, and does not construct Worlds or artwork. Use canonical `SOP_NATIVE_DATA=public/data/praha_now` and `--include-ignored --nocapture`.

The visible behavior enabled is valid full-Praha street/address plate preparation without the unrelated whole-file 256 KiB refusal. This does not claim complete full-city artwork generation or device/visual qualification. The original R163 failure and the read-only original-input census remain preserved in Root's ignored records.

## Focused actual receipts

The two focused library cases pass, including all 49 oversized originals (0.88s execution). Largest road-only retained input is 99,809 bytes (`72_45`); largest road-only prepaid phase bound is 2,977,664 bytes (`79_51`). Every parsed road field and original order matches the old full-metadata path.

Actual `55_41 --label-inputs-only` passes against index SHA `72930072310bf5abf64e0d103c6220e07510b0f34168966f73287c5b1153a1be`. Full **home** metadata requests 622,159 retained / 1,002,153 peak bytes. The actual **neighborhood plus addresses** reader requests 242,827 retained / 697,628 peak bytes, with a 1,760,966-byte prepaid bound. Its retained invoice is 242,939 bytes, including the 112-byte `Inputs` value. It preserves 263 eligible neighborhood roads, reads 1,933,012 total neighbor JSON bytes sequentially, and processes 203,681 road JSON bytes. Input digest: `725404799c98d22667ea71f58651120bb14721470ed9d7d1fc897df2c17899d7`. These heap-request scopes are distinct; they are not whole-process RSS or a speed benchmark.

Slot-local ignored logs/receipts are `labels-world-clippy-3`, `labels-world-cases-2`, `labels-55-tool`, `labels-55_41.json`, `labels-native-clippy-2`, and `labels-world-wasm-clippy` under `.codex-attachments`. World/example strict production clippy, actual CPU cases/tool, Native feature strict clippy and affected World Wasm strict clippy all pass, using Root's portable toolchain, own gameplay target, `-j1 --locked --offline`, and the active 25 GiB/10-second guard. The branch was reconciled to `c057ebf3` before Native/Wasm qualification. Earlier sparse-slot setup failures (missing tracked Naga/shader/car fixtures) are preserved separately; no product guard was relaxed to repair them. No game/GPU run is claimed here.
