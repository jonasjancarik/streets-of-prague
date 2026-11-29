struct Camera { view_projection:mat4x4<f32> };
struct Canopy { model:mat4x4<f32>, normal:array<vec4<f32>,3> };
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<uniform> canopy:Canopy;
struct Output {
 @builtin(position) clip:vec4<f32>,
 @location(0) normal:vec3<f32>,
 @location(1) color:vec3<f32>,
};
@vertex fn vs_main(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>)->Output {
 var out:Output;
 out.clip=camera.view_projection*canopy.model*vec4(position,1.);
 out.normal=mat3x3(canopy.normal[0].xyz,canopy.normal[1].xyz,canopy.normal[2].xyz)*normal;
 out.color=color;
 return out;
}
@fragment fn fs_wing(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32> {
 let normal=select(-in.normal,in.normal,front);
 let light=0.48+0.52*max(dot(normalize(normal),normalize(vec3(-.4,.8,.3))),0.);
 return vec4(in.color*light,1.);
}
@fragment fn fs_cords(in:Output)->@location(0) vec4<f32> { return vec4(in.color,1.); }
