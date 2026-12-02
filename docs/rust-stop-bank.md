# Complete native stop pictures

Frozen `e96cd5d8` (native `a6d39d61`) passes route176 receipt
`1796231301469-25220`: actual key1627 placement/label/print ownership, Eye/top
pictures, retirement during the same ride, pause/GPU and Source save/menu/fresh.
Both new sign views are reviewed; two children exit cleanly. Complete-bank
descriptor/codec evidence covers all3102 signs; this device route does not.

`--stop-bank-cache=DIR` connects the complete Praha Source stop catalogue to the
existing `native_stop_placement` and StopSign renderer. It requires `--departures`
and `--source-atmosphere`, and excludes the legacy `--stop-sign-cache` flag. The
SOPSTOP1 decoder, eight-sign admission and its earlier evidence remain unchanged.

The v2 directory contains `stop-bank-v2.json` and `stop-images-v2.bin`. Its 3,102
ordered signs preserve all 7,205 source halts in 602 route directions, including
the busiest sign's 23 printed routes. The metadata authenticates the real feed,
every source descriptor, source painter, qualified geometry and compressed image
range. Images are the actual Source Canvas output, generated four signs at a time
with GPU rendering disabled. The bank has 4,657 deduplicated images and occupies
168,768,496 compressed bytes; its complete RGBA contents are never resident.

There are 32 linear label slots and 16 close print slots. Exact box-density
preflight on the real constructor's positions found at most 12 signs in any
200 m half-width box, or 15 at 232 m (32 m placement padding). Print demand uses
80 m with 100 m retention; even the conservative 150 m box contains at most nine signs.
These measured ordinary-view bounds justify the chosen capacity. Runtime still
counts every demand: excess capacity, pending placement/support, missing visible
labels or close prints explicitly reports unready/degraded status. Overflow is
never successful parity. Standing placements remain owned by the actual ground
and graph; no flat or carriageway fallback is installed.

The renderer retains 31,828,272 texture bytes, complete mip chains, geometry/pose
buffers and a single 2 MiB upload credit, all below 64 MiB. Another upload waits
for the prior submitted upload's completion. The native cache retains one 64 MiB
CPU reservation for metadata, shared images and bounded decoded slots. At most
two 2 MiB image jobs may overlap, including cancelled/retired jobs until completion
acknowledgement. Map retirement retains their credit; scene replacement cancels
the old cohort. A slot cannot be reassigned while an old worker or published draw
still owns it. Device recovery retains CPU data and reuploads pictures into the
new renderer without changing world, gameplay, RNG or physics authority.

From the repository root, prepare in a fresh output directory to preserve receipts:

```powershell
node scripts/rust-prepare-stop-bank.mjs .codex-attachments/stop-preflight-new
node scripts/rust-generate-stop-bank.mjs .codex-attachments/stop-preflight-new/stop-signs-input-v2.json .codex-attachments/cache/stop-bank-new
```

`scripts/rust-stop-bank-check.mjs` supplies an ordinary Core-route approach and
`observeStopBankAt176` for the shared bus observer's already-required platform
walk. It checks actual Švandovo divadlo key1627 placement, same-key label/print
ownership, readiness and byte bounds, and requests normal Eye/top pictures.
The existing `rust-bus-passenger-smoke.mjs` accepts optional
`--stop-bank-cache=DIR` and invokes both hooks within its same ordinary bus walk
and ride. `assertStopBankRetired` reuses a subsequent real bus journey or ordinary change of
place to verify retirement. It needs no separate bus replay. Root owns the
combined game/GPU run and captures; `--self-test` launches no game/device.

Standing signs do not qualify ambient stop queues, falling-post physics, audible
output, complete bus appearance, or device/performance acceptance. Preserve the
earlier v1 receipts and failed checks as historical evidence.
