// Source Rocketbox skin/UV/alpha/dye/normal semantics. Current native ambient/sun
// environment is approximate; source weather, shadows and eye cutaway are gates.
struct Camera { view_projection:mat4x4<f32>, eye:vec4<f32> };
struct Body { model:mat4x4<f32>, normal:array<vec4<f32>,3>, top:vec4<f32>, bottom:vec4<f32>, bones:array<mat4x4<f32>,80> };
struct Pose { body:Body, phone_model:mat4x4<f32>, phone_normal:array<vec4<f32>,3> };
struct Regions { rects:array<vec4<f32>,16>, keyed:array<vec4<f32>,4>, keep:array<vec4<f32>,2>, reference:vec4<f32>, light:vec4<f32> };
struct Material { dye:Regions, base:vec4<f32>, surface:vec4<f32>, flags:vec4<f32> };
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<uniform> pose:Pose;
@group(2) @binding(0) var<uniform> material:Material;
@group(2) @binding(1) var color_map:texture_2d<f32>;
@group(2) @binding(2) var normal_map:texture_2d<f32>;
@group(2) @binding(3) var map_sampler:sampler;
struct Input { @location(0) position:vec3<f32>, @location(1) normal:vec3<f32>, @location(2) color:vec3<f32>, @location(3) joints:vec4<u32>, @location(4) weights:vec4<f32>, @location(5) uv:vec2<f32>, @location(6) alpha:f32 };
struct Output { @builtin(position) position:vec4<f32>, @location(0) world:vec3<f32>, @location(1) normal:vec3<f32>, @location(2) color:vec4<f32>, @location(3) uv:vec2<f32> };
@vertex fn vs_body(in:Input)->Output {
 var weighted=vec4(0.);var direction=vec3(0.);
 for(var i=0u;i<4u;i++){let bone=pose.body.bones[in.joints[i]];weighted+=(bone*vec4(in.position,1.))*in.weights[i];direction+=(bone*vec4(in.normal,0.)).xyz*in.weights[i];}
 let mesh_translation=vec3(pose.body.normal[0].w,pose.body.normal[1].w,pose.body.normal[2].w);
 let world=pose.body.model*vec4(weighted.xyz+mesh_translation*(1.-weighted.w),1.);
 let normal=mat3x3(pose.body.normal[0].xyz,pose.body.normal[1].xyz,pose.body.normal[2].xyz)*direction;
 return Output(camera.view_projection*world,world.xyz,normal,vec4(in.color,in.alpha),in.uv);
}
@vertex fn vs_phone(in:Input)->Output {
 let world=pose.phone_model*vec4(in.position,1.);
 let normal=mat3x3(pose.phone_normal[0].xyz,pose.phone_normal[1].xyz,pose.phone_normal[2].xyz)*in.normal;
 return Output(camera.view_projection*world,world.xyz,normal,vec4(1.),in.uv);
}
// Source avatarDyes.ts DYE_GLSL/webgpu/avatars.ts, MIT project source.
fn in_rect(r:vec4<f32>,p:vec2<f32>)->f32{return step(r.x,p.x)*step(p.x,r.z)*step(r.y,p.y)*step(p.y,r.w);}
fn region(offset:u32,keep:vec4<f32>,light:f32,p:vec2<f32>,ch:vec3<f32>,l:f32)->f32 {
 let d=distance(ch,keep.xyz);var key=1.;
 if(keep.w>0.){key=smoothstep(keep.w,keep.w*1.6,d);}else if(keep.w<0.){key=1.-smoothstep(-keep.w,-keep.w*1.6,d);}
 var w=0.;for(var i=0u;i<8u;i++){let k=offset+i;w=max(w,in_rect(material.dye.rects[k],p)*mix(1.,key,material.dye.keyed[k/4u][k%4u]));}
 return w*(1.-smoothstep(light,light*1.3,l));
}
fn dyed(c:vec3<f32>,uv:vec2<f32>)->vec3<f32>{
 let s=pow(max(c,vec3(0.)),vec3(1./2.2));let ch=s/max(s.x+s.y+s.z,1e-3);let l=dot(c,vec3(.2126,.7152,.0722));let p=uv*512.;
 let top=pose.body.top;let bottom=pose.body.bottom;
 let out=mix(c,top.xyz*min(pow(l/material.dye.reference.x,material.dye.reference.z),2.5),region(0u,material.dye.keep[0],material.dye.light.x,p,ch,l)*top.w);
 return mix(out,bottom.xyz*min(pow(l/material.dye.reference.y,material.dye.reference.w),2.5),region(8u,material.dye.keep[1],material.dye.light.y,p,ch,l)*bottom.w);
}
// Source perturbNormal2Arb derivative frame, evaluated before alpha discard.
fn mapped_normal(in:Output,front:bool,sample_normal:vec3<f32>,du:vec2<f32>,dv:vec2<f32>)->vec3<f32>{
 let face=select(-1.,1.,front);let n=normalize(in.normal)*face;
 let q0=dpdx(in.world);let q1=dpdy(in.world);let q1perp=cross(q1,n);let q0perp=cross(n,q0);
 let t=q1perp*du.x+q0perp*dv.x;let b=q1perp*du.y+q0perp*dv.y;let det=max(dot(t,t),dot(b,b));
 let scale=select(0.,face*inverseSqrt(max(det,1e-30)),det>0.);let map=vec3(sample_normal.xy*material.surface.xy,sample_normal.z);
 let mapped=normalize(t*(map.x*scale)+b*(map.y*scale)+n*map.z);
 return select(n,mapped,material.flags.x>.5);
}
fn standard_light(color:vec3<f32>,n:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 let sun=normalize(vec3(-.4,.8,.3));let eye=normalize(camera.eye.xyz-world);let half_vector=normalize(sun+eye);
 let nl=max(dot(n,sun),0.);let nv=max(dot(n,eye),0.);let nh=max(dot(n,half_vector),0.);let vh=clamp(dot(eye,half_vector),0.,1.);
 let rough=max(material.surface.w,.0525);let alpha=rough*rough;let a2=alpha*alpha;let denom=nh*nh*(a2-1.)+1.;let d=a2/(3.141592654*denom*denom);
 let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);let visibility=.5/max(gv+gl,1e-6);
 let metallic=material.flags.w;let f0=mix(vec3(.04),color,metallic);let fresnel=exp2((-5.55473*vh-6.98316)*vh);let f=f0*(1.-fresnel)+vec3(fresnel);
 return color*.48+(.52*3.141592654)*(color*(1.-metallic)/3.141592654+f*d*visibility)*nl;
}
@fragment fn fs_body(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 // KTX/glTF flipY=false, repeated UV, authored mips, sRGB hardware decode only
 // for color_map. Normal data and vertex colors remain linear.
 let du=dpdx(in.uv);let dv=dpdy(in.uv);let texel=textureSampleGrad(color_map,map_sampler,in.uv,du,dv);
 let sample_normal=textureSampleGrad(normal_map,map_sampler,in.uv,du,dv).xyz*2.-vec3(1.);
 let n=mapped_normal(in,front,sample_normal,du,dv);
 let vertex=select(vec4(1.),in.color,material.flags.z>.5);var diffuse=material.base*texel*vertex;
 if(material.flags.y>.5 && pose.body.top.w+pose.body.bottom.w>0.){diffuse=vec4(dyed(diffuse.rgb,in.uv),diffuse.a);}
 if(diffuse.a<material.surface.z){discard;}
 return vec4(standard_light(diffuse.rgb,n,in.world),1.);
}
@fragment fn fs_phone(in:Output)->@location(0) vec4<f32>{
 let sun=normalize(vec3(-.4,.8,.3));return vec4(material.base.rgb*(.48+.52*max(dot(normalize(in.normal),sun),0.)),1.);
}
