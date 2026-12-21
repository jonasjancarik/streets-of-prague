// Source signals.ts geometry/colours and webgpu/wear.ts, NativeSunHemi profile.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Pose {relative:mat4x4<f32>,world:vec4<f32>,flags:vec4<u32>};
struct View {projection:mat4x4<f32>,controls:vec4<u32>};
@group(1) @binding(0) var<uniform> view:View;
@group(1) @binding(1) var<storage,read> poses:array<Pose,800>;
struct Materials {base:array<vec4<f32>,2>,on:array<vec4<f32>,3>,off:array<vec4<f32>,3>,wear:array<vec4<f32>,2>,mottle:vec4<f32>};
@group(2) @binding(0) var<uniform> materials:Materials;
@group(2) @binding(1) var car_atlas:texture_2d<f32>;
@group(2) @binding(2) var ped_atlas:texture_2d<f32>;
@group(2) @binding(3) var atlas_sampler:sampler;
struct Output {
 @builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) world:vec3<f32>,
 @location(2) uv:vec2<f32>,@location(3) local_y:f32,@location(4) depth:f32,
 @location(5) @interpolate(flat) color:vec3<f32>,
};
fn vertex(position:vec3<f32>,normal:vec3<f32>,uv:vec2<f32>,head:u32,up:f32,c:vec3<f32>)->Output{
 let pose=poses[head];let local=position+vec3(0.,up,0.);let rotation=mat3x3(pose.relative[0].xyz,pose.relative[1].xyz,pose.relative[2].xyz);
 var out:Output;out.clip=view.projection*pose.relative*vec4(local,1.);out.world=rotation*local+pose.world.xyz;
 out.normal=rotation*normal;out.uv=uv;out.local_y=position.y;out.depth=out.clip.w;out.color=c;return out;
}
@vertex fn vs_pole(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@builtin(instance_index) i:u32)->Output{return vertex(p,n,uv,i,0.,materials.base[0].rgb);}
@vertex fn vs_car_head(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@builtin(instance_index) i:u32)->Output{return vertex(p,n,uv,i,0.,materials.base[1].rgb);}
@vertex fn vs_ped_head(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@builtin(instance_index) i:u32)->Output{return vertex(p,n,uv,view.controls.x+i,0.,materials.base[1].rgb);}
@vertex fn vs_car_lens(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@builtin(instance_index) i:u32)->Output{
 let head=i/3u;let lamp=i%3u;let phase=poses[head].flags.x;let on=poses[head].flags.z==0u&&((lamp==0u&&(phase==2u||phase==3u))||(lamp==1u&&(phase==1u||phase==3u))||(lamp==2u&&phase==0u));
 let c=select(materials.off[2u-lamp].rgb,materials.on[2u-lamp].rgb,on);
 return vertex(p,n,uv,head,2.85-.3*f32(lamp),c);
}
@vertex fn vs_ped_lens(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@builtin(instance_index) i:u32)->Output{
 let head=view.controls.x+i/2u;let lamp=i%2u;let go=poses[head].flags.x==0u;let color_index=select(2u,0u,lamp==1u);
 let c=select(materials.off[color_index].rgb,materials.on[color_index].rgb,poses[head].flags.z==0u&&(go==(lamp==1u)));
 // Source gl_InstanceID parity, reset for the pedestrian lens draw.
 let u=select(uv,vec2((uv.x+f32(lamp))*.5,uv.y),view.controls.z!=0u);
 return vertex(p,n,u,head,2.44-.28*f32(lamp),c);
}
fn signal_fog(c:vec4<f32>,depth:f32)->vec4<f32>{FOG_BODY}
fn wear_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn wear_noise(p:vec2<f32>)->f32{let i=floor(p);let t=p-i;let u=t*t*(t*(-2.)+vec2(3.));return mix(mix(wear_hash(i),wear_hash(i+vec2(1.,0.)),u.x),mix(wear_hash(i+vec2(0.,1.)),wear_hash(i+vec2(1.)),u.x),u.y);}
// World pattern, but source positionGeometry.y for the grime height.
fn worn(c0:vec3<f32>,p:vec3<f32>,h:f32,k:vec4<f32>,mottle:f32)->vec3<f32>{
 let across=cross(dpdx(p),dpdy(p));let size=length(across);let face=select(normalize(camera.eye.xyz-p),across/size,size>1e-18);let n=face*select(1.,-1.,dot(face,camera.eye.xyz-p)<0.);
 let fine=1.-smoothstep(.04,.25,length(fwidth(p)));let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);
 let m=wear_noise(q*1.6+vec2(3.1))*.65+mix(.5,wear_noise(q*4.3+vec2(7.7)),fine)*.35;
 var c=c0*((m-.5)*(2.*mottle)+1.);let s=wear_noise(vec2(along*9.,p.y*.7+along*.3));
 c=mix(c,vec3(.1,.095,.085),k.z*.6*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(m+.5));
 let edge=(wear_noise(vec2(along*3.5,1.7))-.5)*k.x*.6;
 let g=(1.-smoothstep(0.,max(k.x,1e-3),h-edge))*(1.-smoothstep(.6,.95,n.y)*.7);
 c=mix(c,vec3(.15,.125,.09),g*(k.y*.85)*(m*.6+.7));
 let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,wear_noise(p.xz*1.9+vec2(5.3)),fine));
 c=mix(c,vec3(.27,.24,.195),d*(k.w*.5));return mix(c0,(mix(c0,c,bitcast<f32>(view.controls.w))),select(1.,0.,light.sun.w>.5));
}
@fragment fn fs_pole(in:Output)->@location(0) vec4<f32>{let c=worn(in.color,in.world,in.local_y,materials.wear[0],materials.mottle.x);return signal_fog(vec4(source_lambert(c,normalize(in.normal),in.world),1.),in.depth);}
@fragment fn fs_head(in:Output)->@location(0) vec4<f32>{let c=worn(in.color,in.world,in.local_y,materials.wear[1],materials.mottle.y);return signal_fog(vec4(source_lambert(c,normalize(in.normal),in.world),1.),in.depth);}
@fragment fn fs_lens(in:Output)->@location(0) vec4<f32>{return signal_fog(vec4(in.color,1.),in.depth);}
@fragment fn fs_car_lens(in:Output)->@location(0) vec4<f32>{return signal_fog(vec4(in.color*textureSample(car_atlas,atlas_sampler,in.uv).rgb,1.),in.depth);}
@fragment fn fs_ped_lens(in:Output)->@location(0) vec4<f32>{return signal_fog(vec4(in.color*textureSample(ped_atlas,atlas_sampler,in.uv).rgb,1.),in.depth);}
