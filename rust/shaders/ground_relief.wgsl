// Source ground relief + sky view (sop-render ground_relief.rs): group 2
// bindings 20..22 of every Source ground material. Needs road_fbm.
struct GroundReliefTile{relief:vec4<f32>,sky:vec4<f32>,size:vec4<f32>};
struct GroundRelief{grid:vec4<f32>,atlas:vec4<f32>,directory:array<vec4<i32>,256>,tiles:array<GroundReliefTile,64>};
@group(2) @binding(20) var<uniform> ground_relief:GroundRelief;
@group(2) @binding(21) var ground_relief_maps:texture_2d_array<f32>;
@group(2) @binding(22) var ground_relief_sampler:sampler;
fn source_relief_tile(p:vec2<f32>)->i32{
 if(ground_relief.grid.w<.5){return -1;}
 let t=vec2<i32>(floor((p-ground_relief.grid.xy)/ground_relief.grid.z));
 let home=(u32(t.x)&15u)|((u32(t.y)&15u)<<4u);
 for(var i=0u;i<64u;i++){
  let e=ground_relief.directory[(home+i)&255u];
  if(e.w==0){return -1;}
  if(all(e.xy==t)){return e.z;}
 }
 return -1;
}
// A DataTexture's LinearFilter/ClampToEdge read inside this slot's used texels.
fn source_relief_read(b:vec4<f32>,size:vec2<f32>,p:vec2<f32>,layer:i32)->f32{
 let t=clamp((p-b.xy)/(b.zw-b.xy)*size,vec2(.5),size-vec2(.5));
 return textureSampleLevel(ground_relief_maps,ground_relief_sampler,t*ground_relief.atlas.y,layer,0.).r;
}
// webgpu.ts groundColor: c *= relief (hill shading x broad); without one, the broad itself.
fn source_ground_relief(p:vec2<f32>)->f32{let t=source_relief_tile(p);if(t<0){return road_fbm(p*.004)*.14+.93;}let d=ground_relief.tiles[t];return source_relief_read(d.relief,d.size.xy,p,2*t);}
// groundGraph ao = skyAmbient(sky view) = open*(1-SKY_LEAST)+SKY_LEAST, the ambient light only.
fn source_ground_sky(w:vec3<f32>)->f32{let p=vec2(w.x,-w.z);let t=source_relief_tile(p);if(t<0){return 1.;}let d=ground_relief.tiles[t];return source_relief_read(d.sky,d.size.zw,p,2*t+1)*.7+.3;}
