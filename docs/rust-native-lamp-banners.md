# Native Source street banners

This family connects the actual `src/lampBanners.ts` artwork and geometry to
the existing qualified lamp placement, matrices, lighting, outage and device
recovery. Source has four fictional Czech designs,120m stretches with36%
participation,0.75×2.2m cloth, a static belly, and two steel brackets. It has
no banner wind animation. Only a standing model0 arm lamp carries one.

`scripts/rust-source-lamp-banners.mjs` executes the real Three187 constructors
and real Source Canvas drawing functions. Canvas runs in software Chrome with
GPU disabled; no game is launched. The atlas preview was inspected for Czech
text and complete designs. The manifest records Source hashes, exact geometry
and pixel hashes, Chrome version and the existing Source font stack/installed
font hashes. The output is whole generated artwork; no font/glyph library is
redistributed. Existing canonical lamp assets are unchanged.

The immutable portable World asset retains the actual raw atlas slice and
validated44B vertices, avoiding a second whole RGBA copy. Preparation checks
complete compressed/raw identity, all four parts/order, opaque pixels, source
dimensions and finite attributes. The combined canonical lamp and banner cold
model assets stay inside the existing8MiB model-asset envelope.

## Runtime and rendering

At the existing Source gather, Native selects banners from actual lamp
coordinates and retains at most4000 eight-byte references into the existing
model matrices. References include the exact coarse/close parent part and are
converted from part-local to actual global matrix indices. No duplicate
matrices, physics actors, clock, RNG stream or frame packet is added.
Exceeding the family bound refuses the complete gather instead of clipping
content. Survey/generated placement and existing truncation accounting remain.

One unworn Lambert pipeline uses the existing camera, atmosphere, Source lamp
maps and current matrices. All four original vertex ranges and source normals
are retained. The whole1024×750 SRGB atlas, Source flipY, linear filtering,
anisotropy8 and eleven mip levels are preserved. Front and back geometry keep
Source's readable UV orientation; no invented double-sided normal policy is
used. The existing cold mip helper has an additive level-count entry; its old
ten-level callers remain unchanged.

Model and reference uploads share the same validated gather/publication. The
same post-down predicate removes that lamp's cloth/brackets alongside its
existing model/glow/pool outage. Recovery reconstructs the complete static
bank and reinstalls current references; it does not reset physics or Source
state. The family shares the established owner/device/context guards and
error scopes pop in reverse order before any await. The Source cast/receive
shadow requirement remains with the separately required dynamic-shadow work;
current Native shadow-level0 is explicit, not relabelled complete shadows.

## Measured bounded resources

| Resource | Bytes |
|---|---:|
| Authentic four-design geometry,1632 vertices |71,808|
| Atlas level0 RGBA |3,072,000|
| Whole eleven-level GPU texture |4,094,732|
| Immutable model assets retained |3,217,153|
| Model decode/construction bound |3,405,864|
| Renderer CPU references/metadata/cold helper allowance |20,344|
| GPU retained geometry/texture/references |4,182,540|
| GPU retained +whole Queue stage +largest reference write +mip uniform |7,270,544|
| Complete Native lighting runtime with banner references |7,970,784|
| Lamp runtime/current/candidate/cold including banner metadata |8,382,576|
| Remaining existing8MiB runtime headroom |6,032|

The exact fixed banner GPU allowance is prepaid by subtracting7,270,544B from
the same512MiB World-tile GPU admission budget, alongside the existing pole
allowance. Old lamp-kit/map caps remain unchanged. This is a separate explicit
family invoice; the tile cache is not claimed to enforce every external
renderer allocation. No global-cap increase or FPS improvement is claimed.

## Focused evidence and ordinary scenario

Raw actual survey offers before the existing Charles transformation are273
Ujezd banners, by design`[80,46,86,61]`, and58,918 Praha
`[14590,14575,15535,14218]`. Runtime always uses the existing qualified Source
rows, not this raw census to invent or suppress offers.

The actual Source1150 producer case verifies its same canonical lamp matrix,
design2, existing descriptor reuse, and exact banner/model/glow/pool removal
while retaining unrelated rows. Together with the existing1085 case it passes
in1.42s. Actual new WGSL passes Naga. Exact compiled structure measurements
verify the preceding CPU/GPU invoice. Ignored working evidence is in the
banner tree's `.codex-attachments/`; frozen prior receipts remain unchanged.

`node scripts/rust-lamp-post-smoke.mjs --banners --binary=<frozen>` extends the
existing ordinary scenario. It starts at the real Zborovská road node
`[-1.91,-155.23]`, walks to the public western footway stance
`[-11.120802837,-99.405359786]`, and views genuine lamp1150/design2. Its67.81m
car approach and stance pass real World/counted-standing/cell/height preflight.
After real car contact and outage it exits with ordinary E controls and walks
back to that footway for unobstructed pedestrian Eye/TPV/top views of the same
fallen body, then checks paused GPU recovery. Existing normal clock-only night
fixture input is reused when needed. No pose/contact is injected.

Root owns serialized Native device/appearance acceptance. Audio output,
dynamic shadows, full city density/performance and all-device qualification
remain explicitly open; no new lane GPU run was made.
