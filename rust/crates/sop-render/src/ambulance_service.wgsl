struct MedicalPose { model:mat4x4<f32>,paint:vec4<f32>,roll:vec4<f32>,level:vec4<f32>,shift:vec4<f32>,wheels:array<vec4<f32>,4>,control:vec4<f32> };
struct MedicalWheels { centres:array<vec4<f32>,8> };
@group(1) @binding(0) var<storage,read> medical_poses:array<MedicalPose>;
@group(1) @binding(1) var medical_livery:texture_2d<f32>;
@group(1) @binding(2) var medical_sampler:sampler;
@group(1) @binding(3) var<uniform> medical_mounts:MedicalWheels;
struct MedicalOutput { @builtin(position)clip:vec4<f32>,@location(0)n:vec3<f32>,@location(1)c:vec3<f32>,@location(2)world:vec3<f32>,@location(3)depth:f32,@location(4)uv:vec2<f32>,@location(5)lit:f32,@location(6)coat:f32,@location(7)@interpolate(flat)glass:u32 };
fn medical_spin(p:vec3<f32>,r:vec2<f32>,steer:f32)->vec3<f32>{let q=vec3(r.x*p.x-r.y*p.y,r.y*p.x+r.x*p.y,p.z);let c=cos(steer);let s=sin(steer);return vec3(c*q.x+s*q.z,q.y,-s*q.x+c*q.z);}
@vertex fn vs_medical(@location(0)position:vec3<f32>,@location(1)normal:vec3<f32>,@location(2)colour:vec3<f32>,@location(3)hinge:vec3<f32>,@location(4)painted:f32,@location(5)uv:vec2<f32>,@location(6)wheel:f32,@builtin(instance_index)i:u32)->MedicalOutput {
 let pose=medical_poses[i];var p=position;var n=normal;var c=colour;let own=f32(u32(floor(painted))%16u);let lamp=floor(own*.5+.01);c*=mix(vec3(1.),pose.paint.rgb,own-2.*lamp);var lit=0.;
 if lamp>.5 {let flags=u32(pose.paint.w);let tail=f32((flags/32u)%4u);lit=select(select(tail*.45,1.5,tail>1.5),f32((flags/16u)%2u),lamp<2.5);if (flags/u32(exp2(lamp-1.)))%2u>0u {lit=-1.;c=vec3(.05,.05,.055);}}
 let brightness=dot(colour,vec3(.3,.59,.11));var coat=mix(.035,1.,smoothstep(.035,.22,brightness));
 if wheel>=0. {let w=u32(wheel);let mount=medical_mounts.centres[u32(pose.control.x)*4u+w].xyz;let actual=pose.wheels[w];
   var spin=pose.roll.xy;var steering=select(0.,asin(clamp(pose.roll.z-2.*floor((pose.roll.z+1.)*.5),-1.,1.)),w<2u);var travel=0.;
   if actual.w>.5 {spin=vec2(cos(actual.x),sin(actual.x));steering=actual.z;travel=actual.y;}
   p=mount+medical_spin(p-mount,spin,steering);n=medical_spin(n,spin,steering);
   if actual.w>.5 {p.y+=travel;} else {p.y+=sign(-mount.x*mount.z)*.0025*floor((pose.roll.z+1.)*.5);if pose.roll.w<0. {let pivot=vec3(0.,.44,0.);let q=p-pivot;p=pivot+q+2.*cross(pose.level.xyz,cross(pose.level.xyz,q)+pose.level.w*q)+pose.shift.xyz;n=n+2.*cross(pose.level.xyz,cross(pose.level.xyz,n)+pose.level.w*n);}}
   coat=mix(.045,.45,smoothstep(.045,.24,brightness));
 }
 let world=pose.model*vec4(p,1.);var o:MedicalOutput;o.clip=camera.view_projection*world;o.n=(pose.model*vec4(n,0.)).xyz;o.c=c;o.world=world.xyz;o.depth=o.clip.w;o.uv=select(vec2(-1.),uv,pose.control.x>.5);o.lit=lit;o.coat=coat;o.glass=u32(pose.control.y);return o;
}
@fragment fn fs_medical(i:MedicalOutput,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{
 let uv=vec2(i.uv.x,1.-i.uv.y);let tex=textureSample(medical_livery,medical_sampler,uv);let colour=i.c*select(vec3(1.),tex.rgb,i.glass==0u&&i.uv.x>=0.);let n=normalize(select(-i.n,i.n,front));let v=normalize(camera.eye.xyz-i.world);let cloud=source_cloud(i.world);
 var lighted=source_lambert(colour,n,i.world)+base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(select(.07,.22,i.glass==1u)*i.coat),45.,cloud)+colour*max(i.lit,0.)*1.6;
 if i.glass==1u {let grazing=pow(1.-abs(dot(n,v)),2.);lighted+=light.sky_ref.rgb*(.25+.7*grazing);}
 return source_apply_fog(vec4(lighted,select(1.,.48,i.glass==1u)),i.depth);
}
