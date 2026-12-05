# Browser Source ambient shading

This connects the existing shared Source GTAO/denoise implementation to the browser materials profile, alongside glow and motion. Native preparation and B1/plain-Source constructors keep their behavior. Whole browser post, mobile and backend acceptance remain separate gates.

## Request and ordinary control

The optional trailing constructor argument is Source's `ao` query, resolved before GPU allocations through canonical Source GraphicsPrefs. Absent follows the stored custom/tier value; off is 0, 1/2/3 are those levels, other present values choose 2. A query override never writes a preference. No new saved key or quality table is introduced.

Settings > Graphics > Ambient uses the existing rows, commands and graphics/graphicsCustom codec. The first nonzero change stages the shared post kit and a complete new same-device HDR/post target. Current kit, target, Scene and gameplay remain accepted during preparation. Both same-Cache transfers validate before the synchronous compatible swap; only then does the preference commit. Failure or Escape cancellation preserves the prior kit and stored value. Once prepared, levels 0..3 use the existing frame uniform; turning it off retains the paid capability for later use and recovery.

The host reuses its graphics hold: cancel only unpublished Source work, acknowledge its actual job/loan, then enter the mutable GPU await. Settings/tab/pointer handlers consume the hold without Rust re-entry. An AbortController is observed through a validated copied boolean; no Rust-memory alias or new scheduler. Context loss cancels publication and uses existing recovery. Resize and recovery rebuild the same accepted capability even when its current level is 0.

## Shared math and resources

The existing shared shaders retain Source's 12 GTAO samples/3 directions, radius/thickness 1.5, exponent 1.6, level power, half-size R8 target and 16-sample inline denoise. The existing deterministic 64x64 red noise is unchanged. The 25-entry magic square now fills a fixed stack array in the frame path using the same Siamese loop; no per-frame heap/RNG was added. Native's public square helper remains compatible.

Extra AO kit: 864B AmbientUniform + 4096B noise = **4960B retained GPU**; **208B** rendered-frame Queue prefix. Cold/recovery pays an additional **3888B** temporary Queue allowance, making the real initial noise Queue overlap 4096B. The existing 560B post uniform/current Queue stay charged.

At 960x640 the new half-size target adds **153600B** to the existing complete target quote. The quote remains HDR/depth 12*w*h + Source bloom + 2560B mapped blur uniforms + AO round(w/2)*round(h/2). Existing Scene128MiB/post32MiB and Cache768MiB CPU/512MiB World-GPU limits remain unchanged. Actual canvas and whole profile admission can still refuse.

Live first preparation pays the entire candidate target while the old target lives, plus **9616B** candidate post/noise Queue (560+4960+4096). After real Queue acknowledgement and swap, the old post/target are dropped, validated loans transfer the added retained target/kit+208B frame allowance, and the same candidate loans release only their actual surplus. No reserve gap, second ledger or cap increase.

A 4MiB same-Cache CPU loan covers actual shared shader strings/noise permutations/uniform and target scratch; a compile-time derived invoice must fit it. Existing retained typed ReadyPost/PostTargets headers already include their optional AO owners; the extra Request is included in the existing post picture invoice. The target scratch invoice also counts its existing bind-entry Vec/arrays. Driver internals are under the established backend contract, not described as an enforced global renderer cap.

Preparation validates actual R8 render/sample/copy/filter support, >=5 textures, >=1 sampler, >=3 uniform buffers and >=864B uniform binding. GLES uses the pinned exact raw-depth texelFetch lowering; comparison shadows remain separate. No fake float view or filtering substitute.

## Focused checks and remaining acceptance

The existing coherent shader validator and actual emitted GLES300 test now include HighAmbient, OutputAmbient and GTAO. The existing browser settings route cycles 0/2/3/1/2 through ordinary controls, checks stored custom values and held Game/clock, captures unobscured Eye/top at 0/2, then reuses its existing reload/paused-GPU-recovery checkpoint with AO enabled before restoring the original value. No new lifecycle/corpus is introduced.

Worker checks: affected Rust source parsing, JavaScript syntax and scoped diff checks only. Root owns coherent Native/Wasm strict, shader execution, linked packages and real WebGPU/GL2/device/fit/image/per-pixel acceptance. This return does not claim those gates passed. Full browser effects/content and full quality presets remain required.
