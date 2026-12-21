// Where dirt gathers, half a metre a texel (sop-world ground_relief/cues.rs):
// kerb, house wall, people or trees, lane centre. Plain where no tile is loaded.
@group(2) @binding(23) var ground_cues:texture_2d_array<f32>;
fn ground_cue(p:vec2<f32>)->vec4<f32>{
 let t=source_relief_tile(p);
 if(t<0||ground_relief.atlas.z<=0.){return vec4(0.,1.,.5,1.);}
 let half_texel=ground_relief.atlas.z*.5;
 let at=clamp(fract((p-ground_relief.grid.xy)/ground_relief.grid.z),vec2(half_texel),vec2(1.-half_texel));
 return textureSampleLevel(ground_cues,ground_relief_sampler,at,t,0.);
}
