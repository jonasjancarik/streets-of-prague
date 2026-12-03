@group(1)@binding(0)var<storage,read>gear_poses:array<mat4x4<f32>>;
struct GearOutput{@builtin(position)clip:vec4<f32>,@location(0)n:vec3<f32>,@location(1)c:vec3<f32>,@location(2)world:vec3<f32>,@location(3)depth:f32};
@vertex fn vs_gear(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>,@builtin(instance_index)i:u32)->GearOutput{
 let m=gear_poses[i];let world=m*vec4(p,1.);let linear=mat3x3(m[0].xyz,m[1].xyz,m[2].xyz);
 // The attached cm rig's inherited uniform scale cancels in normalisation.
 let normal=mat3x3(cross(linear[1],linear[2]),cross(linear[2],linear[0]),cross(linear[0],linear[1]))*n;
 var o:GearOutput;o.clip=camera.view_projection*world;o.n=normal;o.c=c;o.world=world.xyz;o.depth=o.clip.w;return o;
}
@fragment fn fs_gear(i:GearOutput,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{
 let n=normalize(select(-i.n,i.n,front));return source_apply_fog(vec4(source_lambert(i.c,n,i.world),1.),i.depth);
}
