# Native source FPV gait and footfall producers

Native uses the actual shared WalkingGait, advanced by distance really moved and
the authoritative jump/flight state. Only the source FPV on-foot context admits
it. TPV, boarding, occupied vehicles and down state do not invent steps. Muting
still advances gait; paused/unready steps do not. Leaving the context resets gait.
An ordinary jump's landing contact comes from the gait's air clock, independently
of the separate flight-landing outcome.

Actual contacts consume typed worker footing at the actor's qualified layer,
the source perch override and the real weather owner's cover/clearing state.
The current native fixed-clear profile short-circuits snow exposure exactly;
there is no invented roof/exposure sample. Road wetness now also reaches the
foreground tyre graph from that owner.

Contacts use the previous shelter latch, preserving main.ts order. Render
refreshes update shelter even when muted/held; they do not advance gait or replay
contacts. Known false passage produces actual zero shelter without a roof query.
Positive passage still requires all generated/landmark roof representations, so
the current incomplete roof provider returns Missing(RoofCoverage). Reflection
DSP now has qualified mono returns; per-instance readiness is forwarded from the
actual Sound owner. Stereo channel-collapse behavior remains gated. Unknown preparation, support, footing or shelter
does not become dry hard ground or an unsheltered sound.

Footfalls and door closures share monotonic epoch/sequence delivery. Each domain
retains at most 64 Copy diagnostic records, allocated at owner construction.
Car/scene retirement resets gait, shelter and pending event context. Opaque world
revision changes invalidate passage-cache samples independently of graph success.
Status/capture reads neither advance gait nor emit sound calls.

One native CPU test covers shared stamp ordering, prior-shelter use, missing roof
and preparation inputs, history bounds and reset. The real muted native scene
`node scripts/rust-footfalls-smoke.mjs` compares all 572 ordinary control steps
with the extracted actual source WalkingGait. It passes 16 contacts/10 enabled
calls, one simple jump landing, TPV exclusion, mute advancement, pause holds,
view reset, read-only non-replay and real weather/footing readiness. Native
progression/save checks, strict Clippy and shared Wasm pass.

These runs prove producers and inputs; they do not prove device playback. Actual
context hold/mute tail semantics, covered passage roof/reflection readiness,
weather exposure beyond fixed clear and complete Stage 8 acceptance remain open.
The detailed body and source FPV camera/gait rise/sway are now integrated and
the 572-step native regression passes again; settings/reduced-motion and complete
camera cases remain open. See [avatar admission](rust-avatar-presentation.md).
