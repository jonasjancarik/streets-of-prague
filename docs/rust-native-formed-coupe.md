# Authentic formed Coupe

This additive family uses the actual `coupe-street.glb` shell **and trim** through
the original `car.ts::bodyGeometry('coupe', undefined, true, {shell, trim})`.
It does not substitute Sedan coachwork, change physics or manufacture plate text.
The original Hatch, Coupe cabin/SELF fitting and live wheel/door/registration
history remain independently owned by the existing native paths.

Generate the bounded local CPU cache without a browser/GPU:

```powershell
node scripts/rust-generate-formed-coupe.mjs
$env:SOP_FORMED_COUPE_CACHE="$PWD/.codex-attachments/cache/formed-coupe-v1.bin"
./scripts/rust.ps1 test -p sop-world --test formed_coupe --locked --offline '--' --include-ignored --nocapture
```

`models::formed_coupe::PreparedFormedCoupe::decode(cache, cars_glb, coupe_glb)`
authenticates the cache/header/payload and actual source assets, passes all142
compressed views through the existing bounded meshopt decoder, and validates
canonical door pivots, cabin, mounts, lamp fitting, authored materials and all
attribute/index counts before describing the CPU geometry as complete.
`identity/owns`, `retained_bytes` and `readiness` expose explicit resource ownership.
The source CPU object is retained across GPU recreation; input buffers are borrowed.

The actual source-derived payload is33,578 vertices×52 B plus142,824 indices×4 B,
**2,317,352 B**, inside the unchanged16 MiB cache/CPU bounds. Source groups remain
explicit: opaque `[0,140508)`, passenger glass `[140508,141624)`, lamp covers
`[141624,142824)`. Both transparent groups must be supported; feeding this body
to the old single-glazing-group loader would drop the covers. All56 registration
glyph vertices (tags5–11, eight each) come from original `registrationFaces` in
the formed trim, fixing the missing geometry responsible for blank preformed
plates. Existing actual registration numbers and the existing atlas must supply
their content; this cache does not invent a registration.

Canonical source Coupe asset:195,744 B,
SHA256 `6a29aa769b7fea7c302947a6150f52ce84db6b9608943c1d6d4f5556e280ae26`.
All142 decoded aligned views total379,500 B,
SHA256 `63e570585c396195b81c967f93dff45830da229be6deee4748791c790f2fab02`.
Complete geometry SHA256
`eb7e283161d5595742b08c2c16d80ff53e6d118b7a8ba0f4efc8865b790a5b79`.
The cache pins actual code/data/generator/Three187 provenance. Public assets and
the existing Sedan cache/loader remain unchanged; generated caches are ignored
working data. Runtime code does not execute JS or depend on local TS files.

The complete source material contract differs from Sedan:

- Opaque `cars-close` is Phong, specular `.065`, shininess68, DoubleSide.
- Passenger glass is Phong `.22`/45, alpha`.7`, DoubleSide, depth writes off.
- Lamp covers share Phong `.22`/45 but use the actual coach-glass grazing/finish8
  alpha. They are the only fractional finish8 vertices; no fabricated material
  stream is required to distinguish the transparent roles.
- Original close-wheel rotation, wheelcoat/specular-strength, CAR_WEAR, snow/wet
  and lamp emissive inputs apply. The Sedan's normalized wheel phase, tyre
  flattening, Physical finishes, gauges and upholstery do not apply.

There are no authored image or instrument dependencies for this Coupe path.
The cache preserves the actual procedural passenger cabin, two source doors,
touring wheels, tapered authored belly pan and genuine trim/lens geometry.
It is **not GPU readiness**. The preformed live bank stays active until the new
complete material family is prepared and ownership checked.

The approved next renderer leaf will share the actual near bank's144 B pose
storage/class range and registration resources, not copy a second cohort or
advance another wheel clock. Camera80 and shared lighting/atmosphere group3 stay
unchanged. One opaque and one transparent NativeSunHemi pipeline can preserve all
three CPU groups by selecting the actual cover alpha from finish8 while retaining
the original contiguous transparent index order. New owned GPU payload is
2,317,352 B geometry plus16 B actual wet/snow/wear, with shared pose/atlas charged
once. Root owns installation, class4-only suppression, Main/loading and actual
TPV/pedestrian-eye/overhead/E/save/GPU-recreation checks. Other classes and far LOD
remain untouched. NativeCockpit Coupe remains unsupported.

Source environment/probe/carCoat reflections, local lamps, shadows and dent/crack
deformation remain explicit NativeSunHemi gaps. No blank textures or fabricated
radiance are supplied. CPU source integrity checks and compilation do not qualify
visible appearance, performance, browser admission or full source parity.
