struct FirePose { model:mat4x4<f32>,paint:vec4<f32>,roll:vec4<f32>,level:vec4<f32>,shift:vec4<f32>,wheels:array<vec4<f32>,4>,control:vec4<f32>,blows:DentRows };
struct FireWheels { centres:array<vec4<f32>,8> };
@group(1) @binding(0) var<storage,read> fire_poses:array<FirePose>;
@group(1) @binding(1) var fire_livery:texture_2d<f32>;
@group(1) @binding(2) var fire_sampler:sampler;
@group(1) @binding(3) var<uniform> fire_mounts:FireWheels;
struct FireOutput { @builtin(position)clip:vec4<f32>,@location(0)n:vec3<f32>,@location(1)c:vec3<f32>,@location(2)world:vec3<f32>,@location(3)depth:f32,@location(4)uv:vec2<f32>,@location(5)lit:f32,@location(6)coat:f32,@location(7)@interpolate(flat)glass:u32,@location(8)@interpolate(flat)area:u32,@location(9)@interpolate(flat)service:u32 ,@location(10)wear_local:vec3<f32>,@location(11)wear_original:vec3<f32>,@location(12)impact:vec4<f32>};
fn fire_spin(p:vec3<f32>,r:vec2<f32>,steer:f32)->vec3<f32>{let q=vec3(r.x*p.x-r.y*p.y,r.y*p.x+r.x*p.y,p.z);let c=cos(steer);let s=sin(steer);return vec3(c*q.x+s*q.z,q.y,-s*q.x+c*q.z);}
@vertex fn vs_fire(@location(0)position:vec3<f32>,@location(1)normal:vec3<f32>,@location(2)colour:vec3<f32>,@location(3)hinge:vec3<f32>,@location(4)painted:f32,@location(5)uv:vec2<f32>,@location(6)wheel:f32,@builtin(instance_index)i:u32)->FireOutput {
 let pose=fire_poses[i];var p=position;var n=normal;var c=colour;let own=f32(u32(floor(painted))%16u);let burnt=pose.control.x>=2.;let lamp=floor(own*.5+.01);c*=mix(vec3(1.),pose.paint.rgb,own-2.*lamp);var lit=0.;if burnt{let grey=.02+.05*(c.x+c.y+c.z)/3.;c=vec3(grey,grey,grey*1.05);}
 if lamp>.5 && !burnt {let flags=u32(pose.paint.w);let tail=f32((flags/32u)%4u);lit=select(select(tail*.45,1.5,tail>1.5),f32((flags/16u)%2u),lamp<2.5);if (flags/u32(exp2(lamp-1.)))%2u>0u {lit=-1.;c=vec3(.05,.05,.055);}}
 let brightness=dot(colour,vec3(.3,.59,.11));var coat=select(1.,mix(.035,1.,smoothstep(.035,.22,brightness)),(u32(pose.control.x)%2u)>0u);
 var impact=vec4(0.);
 if wheel<0. {n=dent_normal(p,n,i);p+=dent_move(p,i);
  if !burnt {impact=impact_vertex(position,normal,colour,painted,p-position,false,i);}
 }
 if wheel>=0. {let w=u32(wheel);let mount=fire_mounts.centres[(u32(pose.control.x)%2u)*4u+w].xyz;let actual=pose.wheels[w];
   var spin=pose.roll.xy;var steering=select(0.,asin(clamp(pose.roll.z-2.*floor((pose.roll.z+1.)*.5),-1.,1.)),w<2u);var travel=0.;
   if actual.w>.5 {spin=vec2(cos(actual.x),sin(actual.x));steering=actual.z;travel=actual.y;}
   p=mount+dent_wheel(mount,i)+fire_spin(p-mount,spin,steering);n=fire_spin(n,spin,steering);
   if actual.w>.5 {p.y+=travel;} else {p.y+=sign(-mount.x*mount.z)*.0025*floor((pose.roll.z+1.)*.5);if pose.roll.w<0. {let pivot=vec3(0.,.44,0.);let q=p-pivot;p=pivot+q+2.*cross(pose.level.xyz,cross(pose.level.xyz,q)+pose.level.w*q)+pose.shift.xyz;n=n+2.*cross(pose.level.xyz,cross(pose.level.xyz,n)+pose.level.w*n);}}
 }
 let world=pose.model*vec4(p,1.);var o:FireOutput;o.clip=camera.view_projection*world;o.n=(pose.model*vec4(n,0.)).xyz;o.c=c;o.impact=impact;o.wear_local=position;o.wear_original=colour;o.world=world.xyz;o.depth=o.clip.w;o.uv=select(vec2(-1.),uv,(u32(pose.control.x)%2u)>0u);o.lit=lit;o.coat=coat;o.glass=u32(pose.control.y);o.area=(u32(pose.paint.w)/256u)%7u;o.service=u32((u32(pose.control.x)%2u)>0u);return o;
}
@fragment fn fs_fire(i:FireOutput,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{
 let uv=vec2(i.uv.x,1.-i.uv.y);let tex=textureSample(fire_livery,fire_sampler,uv);let n=normalize(select(-i.n,i.n,front));let base=i.c*select(vec3(1.),tex.rgb,i.glass==0u&&i.uv.x>=0.);
 let hit=impact_finish(base,i.wear_local,i.impact,true);
 let colour=source_car_wear(car_weather(select(hit.rgb,base,i.lit< -.5),n),i.wear_local,i.world,i.wear_original,n,1.);let v=normalize(camera.eye.xyz-i.world);let illumination=vehicle_light(colour,n,i.world,true,true);
 let finish=select(i.coat,1.,i.glass==1u);let mirrored=finish*car_coat(colour,n,v,illumination.lamps,f32(i.area));
 var lighted=illumination.diffuse+base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(select(.22,.07,i.service==1u&&i.glass==0u)),45.,illumination.direct)+i.c*max(i.lit,0.)*1.6+mirrored;
 return source_apply_fog(vec4(lighted,select(1.,impact_alpha(.48,hit.a),i.glass==1u)),i.depth);
}
// Actual beacons.ts ambulance recipe and original six real LED centres.
const FIRE_BARS:array<vec3<f32>,6>=array<vec3<f32>,6>(vec3(3.7,-.62,.158),vec3(3.7,-.38,.158),vec3(3.7,.38,.158),vec3(3.7,.62,.158),vec3(-3.8,-.8,.16),vec3(-3.8,.8,.16));
struct FireLampOutput{@builtin(position)clip:vec4<f32>,@location(0)uv:vec2<f32>,@location(1)colour:vec3<f32>,@location(2)depth:f32,@location(3)@interpolate(flat)on:f32};
fn fire_lamp(i:u32)->vec4<f32>{let bar=FIRE_BARS[i%6u];let pose=fire_poses[i/6u];return pose.model*vec4(bar.x,3.2+bar.z,-bar.y*1.25,1.);}
fn fire_lamp_output(i:u32,p:vec4<f32>,uv:vec2<f32>,halo:bool)->FireLampOutput{
 let bar=FIRE_BARS[i%6u];let pose=fire_poses[i/6u];let red=false;let core=select(vec3(1.1,2.8,8.),vec3(8.,1.3,.78),red);
 // #2176ff / #ff2331 converted from sRGB, matching Source Three.Color.
 let corona=select(vec3(.015208514,.181164244,1.),vec3(1.,.016807376,.030713444),red);
 var o:FireLampOutput;o.clip=camera.view_projection*p;o.depth=o.clip.w;o.uv=uv;o.colour=select(core,corona,halo);o.on=select(pose.control.w,pose.control.z,bar.y>0.);return o;
}
@vertex fn vs_fire_led(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->FireLampOutput{
 let corners=array<vec3<f32>,8>(vec3(-1.,-1.,-1.),vec3(1.,-1.,-1.),vec3(1.,1.,-1.),vec3(-1.,1.,-1.),vec3(-1.,-1.,1.),vec3(1.,-1.,1.),vec3(1.,1.,1.),vec3(-1.,1.,1.));
 let indices=array<u32,36>(0u,2u,1u,0u,3u,2u,4u,5u,6u,4u,6u,7u,0u,1u,5u,0u,5u,4u,3u,7u,6u,3u,6u,2u,0u,4u,7u,0u,7u,3u,1u,2u,6u,1u,6u,5u);
 let bar=FIRE_BARS[i%6u];let scale=select(vec3(1.34,.58,.69),vec3(.09,.29,.45),bar.z< -1.);let offset=corners[indices[v]]*vec3(.13,.07,.15)*scale;
 let local=vec3(bar.x,3.2+bar.z,-bar.y*1.25)+offset;return fire_lamp_output(i,fire_poses[i/6u].model*vec4(local,1.),vec2(0.),false);
}
@fragment fn fs_fire_led(i:FireLampOutput)->@location(0)vec4<f32>{if i.on<.5{discard;}return source_apply_fog(vec4(i.colour,1.),i.depth);}
@vertex fn vs_fire_halo(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->FireLampOutput{
 let corners=array<vec2<f32>,6>(vec2(-.5,-.5),vec2(.5,-.5),vec2(.5,.5),vec2(-.5,-.5),vec2(.5,.5),vec2(-.5,.5));let q=corners[v];let bar=FIRE_BARS[i%6u];let size=select(1.05,.58,bar.z< -1.);
 // Normalised projection rows are exactly the shared camera's view right/up,
 // including overhead roll: no approximate world-up or extra camera owner.
 let m=camera.view_projection;let right=normalize(vec3(m[0][0],m[1][0],m[2][0]));let up=normalize(vec3(m[0][1],m[1][1],m[2][1]));let centre=fire_lamp(i);let p=vec4(centre.xyz+(right*q.x+up*q.y)*size,1.);return fire_lamp_output(i,p,q*2.,true);
}
@fragment fn fs_fire_halo(i:FireLampOutput)->@location(0)vec4<f32>{
 if i.on<.5{discard;}let r=length(i.uv);if r>=1.{discard;}var a=0.;
 if r<.15{a=mix(.98,.87,r/.15);}else if r<.30{a=mix(.87,.49,(r-.15)/.15);}else if r<.54{a=mix(.49,.18,(r-.30)/.24);}else if r<.78{a=mix(.18,.045,(r-.54)/.24);}else{a=mix(.045,0.,(r-.78)/.22);}
 return source_apply_fog(vec4(i.colour,a),i.depth);
}
