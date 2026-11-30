# Avatar wardrobe math parity audit

The production API currently requires an explicit source-resolved outfit index.
It does not expose a native approximation of the source color hash. This is an
incremental boundary; dynamic wardrobe selection remains required.

## Executed reference engines

CPU references ran on Windows x64:

- Node 24.22.3, V8 `13.6.233.17-node.63`.
- Chrome 158.0.8127.89, V8 `15.8.62.31`, revision
  `1de57fa19722fa6d6841d4f596c394d015580656`.

Chrome ran a blank headless page with `--disable-gpu` and
`--disable-software-rasterizer`. The page executes actual source `Figures.look`,
private `wardrobe` and `outfit` functions with the actual Three Color code. No
game, graphics context, GPU scene or timing measurement runs. Browser resources
close in `finally`; the profile/temp path belongs to the presentation worktree.

The corpus includes 43 real Float32 looks and 4,096 deterministically generated
Float32 color arrays, all 14 avatar choices, their 12-step source hashes, plus a
bounded sine sweep and values near multiples of pi/2: 70,334 sine input/result
pairs, 4,139 hashes and 57,946 outfit choices. This is a corpus qualification,
not exhaustive proof over all Float32 wardrobes.

| Compared with executed Node reference | Sine bit differences | Final hash differences | Outfit differences |
| --- | ---: | ---: | ---: |
| Native Rust `f64::sin` | 1,616 | 860 | 6,738 |
| Cached pure-Rust `libm::sin` 0.2.16 | 684 | 340 | 2,631 |
| Experimental bounded old-V8/fdlibm port | 0 | 0 | 0 |
| Executed Chrome 158 source | 2,372 | 1,181 | 9,389 |

All 43 actual Chrome `Figures.look` Float32 arrays equal Node. The selected
catalogue-0/default Walker look resolves to outfit **0** in both engines, keeping
the authored pink top and jeans. Other wardrobe hashes/choices differ, so the
old-V8 port cannot be treated as the current reference-browser resolver.

## Reproduction and versioned evidence

`node scripts/rust-reference-avatar-browser-dyes.mjs` prepares the deterministic
CPU input corpus through `rust-reference-avatar-math-inputs.mjs`, then executes
the pinned browser page. It fails explicitly if Chrome/V8 changes instead of
overwriting a differently versioned baseline.

- `rust/tests/fixtures/avatar-dyes.json.gz` retains the historical Node source
  wardrobe evidence.
- `rust/tests/fixtures/avatar-dyes-chrome158.json.gz` separately records browser,
  V8, platform, source/Three hashes, 43 actual looks/choices, differences from
  Node and the binary digest.
- `rust/tests/fixtures/avatar-math-chrome158.bin.gz` contains `AVM1`, three u32
  little-endian payload byte lengths, then the sine, hash and choice payloads.
  `SINA`/u32 count records are input f64 + browser-result f64; `HASA`/u32 count
  records are 12 Float32 colors + browser final hash f64; each choice record is
  12 Float32 colors + 14 signed i8 outfit indices. Raw IEEE bits avoid decimal
  parsing changes in a future canonical resolver test.

The cached-libm and bounded-fdlibm programs remain experiments in this lane's
`.codex-attachments/cache/sin-audit`; no project Cargo or production resolver
was changed. Cached libm 0.2.16 is already in the lockfile through other crates,
has no normal runtime dependencies, and preserves MIT/Sun permission notices.
Its optimized kernel evaluation differs from old V8, so adding a direct
dependency would not solve this boundary.

## Canonical reference-browser resolver gate

For validated Float32 colors in [0,1], the source hash uses `abs(h)<1` before
each iteration and i in [0,11]. Thus its sine input is bounded by
`-12.9898 < x < 102.2228`, safely inside the experiment's [-104,104] domain.
Validation must occur before hashing. A wardrobe-only port does not need an
unbounded libm API or floating-point environment support beyond the chosen
reference's operation/rounding semantics.

The old executed Node implementation is available with its Sun permission and
V8 attribution in [Node's pinned V8 source](https://github.com/nodejs/node/blob/v24.22.3/deps/v8/src/base/ieee754.cc).
Current [V8 source](https://github.com/v8/v8/blob/main/src/base/ieee754.cc)
delegates sine to LLVM libc. Its [implementation header](https://github.com/llvm/llvm-project/blob/main/libc/src/__support/math/sin.h)
uses table reduction and double-double evaluation with an accurate 128-bit
fallback, under Apache-2.0 with LLVM exception. These current-main sources guide
the investigation; they are not evidence of Chrome 158's exact dependency pin.

Upstream version metadata identifies V8 `15.8.62.31` at
`b601a2347f005e8bfadd32f285df97ffba5cf1bd`. Fetching that pinned DEPS/source
through the available web tool returned inaccessible/cache-miss responses;
direct shell DNS could not resolve raw.githubusercontent.com. Chrome's exact
LLVM-libc pin and configuration therefore remain unverified. Do not substitute
current-main code and label it pinned Chrome 158.

Admission requires the actual pinned LLVM-libc source/license/configuration,
bounded reduction plus all necessary accurate fallback paths, bitwise sine/hash
and end-to-end all-identity choice checks against the separate Chrome corpus,
native/shared-Wasm agreement, zero frame allocations, and explicit persisted
appearance policy. A finite corpus alone does not prove the entire appearance
domain; source bounds/rounding analysis must accompany the tests. Source TypeScript
behavior remains unchanged. None of these CPU checks completes visual, GPU,
performance or browser release acceptance.
