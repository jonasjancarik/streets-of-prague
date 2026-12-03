# Browser XR adapter

The browser host offers **Enter VR** when WebXR reports immersive support.
The gesture requests a session, prepares a disposable WebGL2 wgpu owner from
the same prepared CPU assets, and renders each real headset projection through
the existing retained renderer. GPU blits transfer each completed eye to the
compositor framebuffer inside its XR callback. There is one Rust Game, fixed
clock, save owner and set of pose evaluators. Session exit restores the previous
camera and ordinary renderer; losing the disposable GL context preserves the
paused shared game. Native OpenXR is not a substitute for this browser path.

Initial tracking orientation is aligned to the game heading. Reference resets
recenter the tracking origin; headset motion never teleports the player body.
Current controls are keyboard fallback and xr-standard left-stick movement /
driving, squeeze handbrake, right select interaction and left select jump.
The remaining Source phone/standard-controller turning, hands-free look-down
walking, experimental Daydream adapter, haptics, headset UX and eye/head collision
still need implementation/acceptance. Full browser city/Rapier/audio remain
separate required B1 work. This adapter does not close those gates.

## Checked integration, 3 December

Strict locked Wasm Clippy and release pass (`browser-xr-20261203`). Actual Chrome
GL2 check `1796275860492-25260` passes the existing walking/driving, Source saves,
trusted door audio, normal device/context recovery and synthetic XR stereo.
WebGPU host `1796276674620-11168` also passes XR walking, pause, reference reset,
visibility, session exit and actual loss of the disposable GL context, returning
to the retained ordinary renderer without changing authoritative paused state.
The upright stereo picture was reviewed: both eye projections contain real
shared MVP ground/buildings and the nearby authored car.

`scripts/rust-browser-smoke.mjs --xr` injects only synthetic tracking/session
and compositor interfaces. It allocates a real Chrome GL framebuffer, executes
the real wgpu shaders/blits, reads diagnostic pixels and drives ordinary inputs.
These are adapter checks, **not actual WebXR runtime or headset evidence**.
The failed follow-up `1796276656772-18872` remains failed: its final comparison
incorrectly expected the in-session Eye view after intentional restoration to
Third person. The expectation is corrected explicitly, not relabeled as passing.

The product adapter has no CPU framebuffer readback, alternative renderer or
second gameplay clock. The diagnostic picture alone flips GL's bottom-up pixel
rows for viewing. No physical headset, mobile, haptics or performance claim is
made by these receipts.
