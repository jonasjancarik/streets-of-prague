// Authenticated opaque, double-sided sandstone; original texture and vertex colors.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var atlas:texture_2d<f32>;
@group(1) @binding(3) var metal_rough:texture_2d<f32>;
@group(1) @binding(1) var atlas_sampler:sampler;
struct Material {control:vec4<f32>,cut:vec4<f32>};
@group(1) @binding(2) var<uniform> material:Material;
struct Output {@builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) color:vec4<f32>,@location(2) world:vec3<f32>,@location(3) uv:vec2<f32>,@location(4) depth:f32};
@vertex fn vs_arch(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) color:vec4<f32>)->Output{
 var o:Output;o.clip=camera.view_projection*vec4(p,1.);o.normal=n;o.color=color;o.world=p;o.uv=uv;o.depth=o.clip.w;return o;
}
GGX_BODY
fn arch_standard(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>,roughness:f32,metalness:f32)->vec3<f32>{STANDARD_BODY}
@fragment fn fs_arch(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 if(material.control.z<.5 && i.world.y>material.cut.y && distance(i.world.xz,material.cut.xz)<material.cut.w){discard;}
 var n=normalize(i.normal);if(!front){n=-n;}let sampled=textureSample(atlas,atlas_sampler,i.uv);let mr=textureSample(metal_rough,atlas_sampler,i.uv);let c=mix(i.color,sampled,material.control.z);let rough=material.control.x*mix(1.,mr.g,material.control.z);let metal=material.control.y*mix(1.,mr.b,material.control.z);
 return source_apply_fog(vec4(arch_standard(c.rgb,n,i.world,rough,metal),1.),i.depth);
}
