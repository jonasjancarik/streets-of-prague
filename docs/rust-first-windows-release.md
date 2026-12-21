# First Rust Windows prerelease

The immediate deliverable is a playable, versioned Windows package with known issues. Keep [Plan 042](../plans/042-rust-engine-port.md) and the [evidence ledger](rust-port-status.md) open until their requirements are met. Release locally for review. Public distribution is a separate decision.

Use the [Windows packaging guide](rust-native-full-package.md) and the local [115-capability tracker](evidence/rust-port-tracker/index.html). Record the candidate revision, binary and package hashes, map identity, checks run, results and unresolved issues beside the build. Carry forward existing evidence only where its scope and inputs match.

## 1. Quick checks for this build

### Source review and focused tests

- [ ] Inspect the handoff and working tree. Identify unrelated or unfinished changes, including landmarks, street assets and package inventory. Freeze a coherent source snapshot. Preserve other work, previews, saves and original test runners.
- [ ] Check the optimized Windows build, native diagnostics and focused regressions for changed code. Review startup defaults, keyboard and controller mappings, pause, save paths, wallet updates and opt-in telemetry against TypeScript `ce295e034`. Record what still needs player input to verify.
- [ ] Use the full-city packaging profile with deployed Prague `beta-1fc762a18d6a`. Check map and timetable identities, all required banks, assets, fonts, audio, dependency notices and redistribution restrictions. Review launcher paths, normal graphics, sound and Rapier settings. Exclude scripted mode, test ports, fixed clocks, private saves and developer paths.
- [ ] Dry-run the packaging plan, assemble in a new directory, verify the manifest and check the extracted archive. Confirm no dependency on the development checkout. Record missing inputs explicitly. Keep any local-only preview clearly labelled.

### Short live check on the packaged executable

- [ ] From a fresh profile, launch using the supplied launcher, reach Start, begin ordinary play, walk, enter and drive a car across a tile boundary, exit, pause and resume. Check readable controls and audible output. Save, quit, reopen and Continue. Check location, wallet and ability to move.
- [ ] Fix reproducible launch failures, save corruption, hard locks or blockers to basic play before calling it playable. Preserve failed receipts. Document other bugs, workarounds and unverified areas in the release notes. Include launch, save location, recovery and rollback instructions.

Static inspection cannot establish runtime stability. A short playthrough establishes only what it exercised. Keep candidate-specific failures visible even when the original game behaves similarly.

## 2. Longer testing and open qualification work

Carry these forward separately. Promote any finding that blocks ordinary play or threatens user data to the immediate list. Keep the original thresholds, failed runs and full-world tests.

- [ ] Repeat cold starts, long city crossings and save/reload across locations. Check crashes, stalls, memory, tile handoffs, device recovery and the observed Continue position offset against TypeScript.
- [ ] Walk the blocked routes around Anděl and other recorded pins. Compare human steering and route guidance, collisions and recovery. Retest Arkalycká and long vehicles in traffic.
- [ ] Repeat rail transfers under isolated load, measuring time waiting for missing tiles. Complete ordinary T15 takeover, five distinct stops, payout and reload. Exercise bus, ferry and service traffic under load.
- [ ] Repeat original taxi pickup queues, dispatch, successful rides, accidental cancellation, deferred exit and exact charging. Verify courier, other jobs, faction outcomes and persistence.
- [ ] Compare overhead and pedestrian views, English and Czech layouts, narrow windows, touch, real controllers, Windows accessibility and screen readers. Check audible mixing, weather, shadows and performance across hardware.
- [ ] Validate replay boundaries and independent continuations for taxi, tram and walking. Keep failed attempts and retry costs. Compare timings only for matched successful journeys. Multi-seed stress, uninterrupted full-city runs and the wider platform matrix remain outstanding where evidence is incomplete.
- [ ] Test installation and launch on a clean Windows machine. Review notices, distribution rights, signing and delivery before public release. Reconcile all remaining tracker entries before claiming full qualification.
