struct Camera { view_projection:mat4x4<f32> };
struct Actor { model:mat4x4<f32>,bones:array<mat4x4<f32>,64> };
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<uniform> actor:Actor;
struct Output {@builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) color:vec3<f32>};
@vertex fn vs_main(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) joints:vec4<u32>,@location(4) weights:vec4<f32>)->Output {
 let skin=actor.bones[joints.x]*weights.x+actor.bones[joints.y]*weights.y+actor.bones[joints.z]*weights.z+actor.bones[joints.w]*weights.w;
 let model=actor.model*skin;
 var out:Output;out.clip=camera.view_projection*model*vec4(position,1.);out.normal=(model*vec4(normal,0.)).xyz;out.color=color;return out;
}
@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{let sun=normalize(vec3(-.4,.8,.3));return vec4(in.color*(.48+.52*max(dot(normalize(in.normal),sun),0.)),1.);}
