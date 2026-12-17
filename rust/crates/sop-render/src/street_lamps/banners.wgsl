struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Model {matrix:mat4x4<f32>};
@group(1) @binding(0) var<storage,read> models:array<Model>;
@group(1) @binding(1) var<storage,read> references:array<u32>;
@group(1) @binding(2) var artwork:texture_2d<f32>;
@group(1) @binding(3) var artwork_sampler:sampler;
struct Out{@builtin(position)clip:vec4<f32>,@location(0)world:vec3<f32>,@location(1)normal:vec3<f32>,@location(2)colour:vec3<f32>,@location(3)uv:vec2<f32>,@location(4)depth:f32};
@vertex fn vs_banner(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>,@location(3)uv:vec2<f32>,@builtin(instance_index)i:u32)->Out{
 let m=models[references[i]].matrix;let w=vec4((m*vec4(p,1.)).xyz,1.);var o:Out;o.clip=camera.view_projection*w;o.depth=o.clip.w;o.world=w.xyz;o.normal=mat3x3(m[0].xyz,m[1].xyz,m[2].xyz)*n;o.colour=c;o.uv=vec2(uv.x,1.-uv.y);return o;
}
@fragment fn fs_banner(i:Out)->@location(0)vec4<f32>{let c=textureSample(artwork,artwork_sampler,i.uv).rgb*i.colour;return source_apply_fog(vec4(source_lambert(c,normalize(i.normal),i.world),1.),i.depth);}
