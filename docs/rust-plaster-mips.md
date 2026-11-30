# Native source plaster texture resources

The canonical source plaster now has a native base-only decode and nine GPU mip
passes. On the recorded RTX 5060 Ti / NVIDIA 621.40 Vulkan target, every byte of
all ten mip levels matches the preserved actual Chrome158/Three187 output.
The same exact comparison passes with Native limits, Portable-shaped native
limits and a recreated device. This qualifies these texture resources on this
device; it does not qualify a browser runtime or a complete material/scene.

The original ten-level CPU candidate is unchanged. Its lower mips differ from
the source GPU path by up to two bytes, so that candidate is not substituted.
Native preparation uploads the authenticated flipped 640×640 base, then uses
the literal source array-view shader, implicit sampling and source mip sampler.
The retained material sampler separately preserves repeat, linear filtering and
anisotropy four. The prepared resource remains opaque and owner checked.

Canonical CPU retention is 1,638,400 pixel bytes plus 24 bytes of metadata. The
measured decode peak is 2,867,200 requested bytes plus the 120,538 encoded input
overlap. GPU retention is 2,184,520 logical pixel bytes; preparation additionally
uses one 4-byte uniform, nine direct passes/binds and eighteen temporary views.
Driver handles/upload staging are separate. Nothing is installed or created on
the frame path by this checkpoint. Complete source stone shading, lighting,
geometry/generation admission and whole-wall readiness remain required.

The first GPU run proved all pixel hashes but failed its final destroyed-device
gate: wgpu30's one-use render-bundle finish panicked on the invalid parent.
DeviceLost deliberately bypasses error scopes. The corrected native path uses
identical direct draws and a device-loss signal installed once at device creation.
Preparation checks exact device/owner identity and actual callback observation
before and after bounded submission. It returns no Ready on observed loss; old
resources also fail owner checks after loss/recreation. There is no CPU fallback,
relaxed comparison or panic-as-success path.

`Renderer::prepare_stone_plaster` and `check_stone_plaster` expose this resource
boundary without material installation or coarse-wall hiding. Renderer construction
also owns the once-created loss signal; hosts observe it through `device_loss`
and `poll_device_loss`, rather than replacing the global callback.

The successful root record is
`docs/evidence/rust-stage8/plaster-mips-native-1796035626401/native-plaster-mips.json`.
It confirms actual Destroyed callback, error return, old Ready rejection and
foreign/stale owner/device rejection. The earlier failed record remains intact
at `plaster-mips-native-1796034615384`. Raw reports retain their conservative
`gpu_qualified:false`; the accepted scope is this reviewed texture/lifetime
subset, not whole-scene qualification. Six CPU tests, strict Clippy, release
compilation and shared Wasm checks pass. No FPS claim is made.

Implementation, source fingerprints, exact standalone commands and caps:
[resource checkpoint](../rust/tests/fixtures/plaster-native-mips.md).
