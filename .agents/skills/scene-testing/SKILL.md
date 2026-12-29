---
name: scene-testing
description: Verify Streets of Prague gameplay and visual changes, reproduce a reported scene or input sequence, capture screenshots, or run focused regression tests. Covers native Rust, TypeScript browser scenarios, coordinates and “Copy this situation” replays. Use performance for timing.
---

# Testing in the game

Choose the runtime that produced the issue. Run the smallest relevant test
while editing. For integration, run the affected regression suites and verify
the final build in the game. Keep screenshots and local records in
`screenshots/` or `docs/evidence/`.

- **Native Rust** — read [Native tests and screenshots](references/native-scenes.md)
  for focused unit tests, map and model checks, and batched `rust-look.mjs`
  captures. For a player report, follow [live native reproductions](references/native-scenes.md#live-native-reproductions)
  for the game queue, isolated saves, real-time controls and menu recovery.
- **TypeScript browser** — read [Browser scenes](references/browser-scenes.md).
  Reuse the loaded `scripts/scene.mjs` server. Run one named scenario while
  iterating and `run all` before committing gameplay changes. See **Looking at a change**
  for `t.look`, **Scenarios** for regression tests and **What the user sends**
  for coordinates or a copied situation.
- **Rust in the browser** — use the matching `scripts/rust-browser-*.mjs`
  check or `scripts/rust-browser-smoke.mjs` for the built WebAssembly game.
  The TypeScript `window.__test` API belongs to a different runtime.

For visual changes, compare at pedestrian eye height and normal top-down zoom.
Match the camera, time, weather, tier and population. Inspect the transition
as well as the settled scene when checking pop-in. Use the performance skill
for live timings.
