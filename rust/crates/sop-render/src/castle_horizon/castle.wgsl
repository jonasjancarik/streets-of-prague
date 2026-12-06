// Source survey photographs: Basic/no fog, ordered alpha then additive light.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame{model:mat4x4<f32>,tint:vec4<f32>,day:array<vec4<f32>,2>,lights:array<vec4<f32>,2>};
@group(1) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(1) var photograph:texture_2d<f32>;
@group(1) @binding(2) var picture_sampler:sampler;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) uv:vec2<f32>,@location(1) @interpolate(flat) view:u32};
@vertex fn vs_main(@location(0) q:vec4<i32>,@location(1) uv:vec2<f32>,@location(2) view:u32)->Out{var o:Out;o.clip=camera.view_projection*frame.model*vec4(vec3<f32>(q.xyz),1.);o.uv=uv;o.view=view;return o;}
@fragment fn fs_day(i:Out)->@location(0) vec4<f32>{let rgba=textureSample(photograph,picture_sampler,i.uv);return vec4(rgba.rgb*frame.tint.rgb,rgba.a*frame.day[i.view/4u][i.view%4u]);}
@fragment fn fs_lights(i:Out)->@location(0) vec4<f32>{let rgba=textureSample(photograph,picture_sampler,i.uv);return vec4(rgba.rgb,rgba.a*frame.lights[i.view/4u][i.view%4u]);}
