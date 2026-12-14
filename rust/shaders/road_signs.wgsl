struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var atlas:texture_2d<f32>;
@group(1) @binding(1) var atlas_sampler:sampler;
struct Material {control:vec4<f32>};
@group(1) @binding(2) var<uniform> material:Material;
@group(1) @binding(3) var emissive:texture_2d<f32>;
struct Models {matrices:array<mat4x4<f32>,SIGN_MODEL_SLOTS>};
@group(2) @binding(0) var<uniform> models:Models;
struct Output {@builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) color:vec3<f32>,@location(2) world:vec3<f32>,@location(3) uv:vec2<f32>,@location(4) depth:f32};
@vertex fn vs_sign(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) color:vec3<f32>,@location(3) uv:vec2<f32>,@builtin(instance_index) index:u32)->Output{
 let m=models.matrices[index];let w=(m*vec4(p,1.)).xyz;var o:Output;o.clip=camera.view_projection*vec4(w,1.);o.normal=(m*vec4(n,0.)).xyz;o.color=color;o.world=w;o.uv=uv;o.depth=o.clip.w;return o;
}
GGX_BODY
fn sign_standard(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>)->vec3<f32>{STANDARD_BODY}
@fragment fn fs_sign(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 var n=normalize(i.normal);if(!front){n=-n;}let c=textureSample(atlas,atlas_sampler,vec2(i.uv.x,1.-i.uv.y)).rgb*i.color;
 let e=textureSample(emissive,atlas_sampler,vec2(i.uv.x,1.-i.uv.y)).rgb*min(1.,light.control.y*2.)*1.6;
 return source_apply_fog(vec4(sign_standard(c,n,i.world)+e,1.),i.depth);
}
