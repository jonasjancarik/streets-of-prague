struct Camera { view_projection:mat4x4<f32> };
struct Actor { model:mat4x4<f32>,bones:array<mat4x4<f32>,64>,sample_rows:vec4<u32>,sample_mix:vec4<f32> };
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<uniform> actor:Actor;
@group(1) @binding(1) var position_frames:texture_2d<f32>;
@group(1) @binding(2) var normal_frames:texture_2d<f32>;
fn vat(table:texture_2d<f32>,vertex:u32)->vec3<f32> {
 let a=mix(textureLoad(table,vec2<i32>(i32(vertex),i32(actor.sample_rows.x)),0).xyz,textureLoad(table,vec2<i32>(i32(vertex),i32(actor.sample_rows.y)),0).xyz,actor.sample_mix.x);
 let b=mix(textureLoad(table,vec2<i32>(i32(vertex),i32(actor.sample_rows.z)),0).xyz,textureLoad(table,vec2<i32>(i32(vertex),i32(actor.sample_rows.w)),0).xyz,actor.sample_mix.y);
 return mix(a,b,actor.sample_mix.z);
}
struct Output {@builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) color:vec3<f32>};
@vertex fn vs_main(@builtin(vertex_index) vertex:u32,@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) joints:vec4<u32>,@location(4) weights:vec4<f32>)->Output {
 var p:vec4<f32>;var n:vec3<f32>;
 if(actor.sample_mix.w>0.5) {
  p=actor.model*vec4(vat(position_frames,vertex),1.);
  n=(actor.model*vec4(normalize(vat(normal_frames,vertex)),0.)).xyz;
 } else {
  let skin=actor.bones[joints.x]*weights.x+actor.bones[joints.y]*weights.y+actor.bones[joints.z]*weights.z+actor.bones[joints.w]*weights.w;
  let model=actor.model*skin;p=model*vec4(position,1.);n=(model*vec4(normal,0.)).xyz;
 }
 var out:Output;out.clip=camera.view_projection*p;out.normal=n;out.color=color;return out;
}
@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{let sun=normalize(vec3(-.4,.8,.3));return vec4(in.color*(.48+.52*max(dot(normalize(in.normal),sun),0.)),1.);}
