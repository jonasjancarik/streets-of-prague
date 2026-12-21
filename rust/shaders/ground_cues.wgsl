// Where dirt gathers, half a metre a texel (sop-world ground_relief/cues.rs):
// kerb, house wall, people or trees, lane centre. Plain where no tile is loaded.
@group(2) @binding(23) var<storage,read> ground_cues:array<u32>;
fn ground_cue(p:vec2<f32>)->vec4<f32>{
 let t=source_relief_tile(p);let side=ground_relief.atlas.z;
 if(t<0||side<=0.){return vec4(0.,1.,.5,1.);}
 let at=clamp(fract((p-ground_relief.grid.xy)/ground_relief.grid.z)*side-vec2(.5),vec2(0.),vec2(side-1.));
 let n=u32(side);let a=vec2<u32>(at);let b=min(a+vec2(1u),vec2(n-1u));let f=fract(at);let first=u32(t)*n*n;
 let low=mix(unpack4x8unorm(ground_cues[first+a.y*n+a.x]),unpack4x8unorm(ground_cues[first+a.y*n+b.x]),f.x);
 let high=mix(unpack4x8unorm(ground_cues[first+b.y*n+a.x]),unpack4x8unorm(ground_cues[first+b.y*n+b.x]),f.x);
 return mix(low,high,f.y);
}
