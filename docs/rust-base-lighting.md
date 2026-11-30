# Base lighting profile qualification

The first checkpoint is pure family math, before coherent scene activation.
`light_models::WGSL` translates actual Three187 PhongLightingModel direct/indirect
with its specular flag off (Lambert) or on (Phong), source HemisphereLightNode,
and source CloudSunNode attenuation. Source helpers remain inactive at this
checkpoint. The authored/default Standard closure is qualified separately in
rust-material-closure.md; no Standard Fresnel energy removal is applied to Lambert.

Lit world base colors, simple figures, canopy wing and phone use Lambert.
The formed hatch's current cars-close path uses Phong with shininess45 and
specularF0=0.22*the source trim/wheel finish BEFORE Schlick. Scaling the complete
BRDF afterward also scales grazing F90 and is a different result. Detailed
Rocketbox uses Standard. Tunnel finishes and canopy LineBasic cords stay unlit;
emissive outputs remain linear contributions. Source cloud shadows multiply
directional light color only, leaving hemisphere/unlit/emissive contributions
unchanged. Current source sky openness/AO, material patterns, carCoat/reflections,
local/geometric shadows, fog/dome, MSAA and postFX remain separate gates.

`scripts/rust-reference-light-models.mjs` executes the actual source methods and
callbacks with explicit CPU numeric nodes, including actual source cloudLit with
an explicit scalar texture sample. It records source hashes and Three/Node/V8
versions. It does not execute hardware cloud sampling or a rendered material.
It also evaluates actual Three normal matrices with nonuniform/mirrored scales.

768 Lambert/Phong/cloud cases and six normal-transform cases match actual WGSL
Naga helper evaluation at3e-5 relative-plus-absolute tolerance. Strict render
Clippy and shared Wasm compilation pass. No device, GPU, scene or performance
execution is claimed by these fixtures.
