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
struct Output { @builtin(position) position:vec4<f32>, @location(0) world:vec3<f32>, @location(1) normal:vec3<f32>, @location(2) color:vec4<f32>, @location(3) uv:vec2<f32>, @location(4) view_normal:vec3<f32> };
// Core's centered perspective VP rows retain view rotation after normalization;
// derive it per vertex without enlarging the retained camera/pose bindings.
fn world_to_view_normal(n:vec3<f32>,vp:mat4x4<f32>)->vec3<f32>{
 let x=normalize(vec3(vp[0][0],vp[1][0],vp[2][0]));
 let y=normalize(vec3(vp[0][1],vp[1][1],vp[2][1]));
 let z=normalize(cross(x,y));return vec3(dot(x,n),dot(y,n),dot(z,n));
}
@vertex fn vs_body(in:Input)->Output {
 var weighted=vec4(0.);var direction=vec3(0.);
 for(var i=0u;i<4u;i++){let bone=pose.body.bones[in.joints[i]];weighted+=(bone*vec4(in.position,1.))*in.weights[i];direction+=(bone*vec4(in.normal,0.)).xyz*in.weights[i];}
 let mesh_translation=vec3(pose.body.normal[0].w,pose.body.normal[1].w,pose.body.normal[2].w);
 let world=pose.body.model*vec4(weighted.xyz+mesh_translation*(1.-weighted.w),1.);
 let normal=mat3x3(pose.body.normal[0].xyz,pose.body.normal[1].xyz,pose.body.normal[2].xyz)*direction;
 return Output(camera.view_projection*world,world.xyz,normal,vec4(in.color,in.alpha),in.uv,world_to_view_normal(normal,camera.view_projection));
}
@vertex fn vs_phone(in:Input)->Output {
 let world=pose.phone_model*vec4(in.position,1.);
 let normal=mat3x3(pose.phone_normal[0].xyz,pose.phone_normal[1].xyz,pose.phone_normal[2].xyz)*in.normal;
 return Output(camera.view_projection*world,world.xyz,normal,vec4(1.),in.uv,world_to_view_normal(normal,camera.view_projection));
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
// Three187 TangentUtils/Tangent/Bitangent/NormalMapNode derivative frame.
fn tangent_normal(normal:vec3<f32>,q0:vec3<f32>,q1:vec3<f32>,du:vec2<f32>,dv:vec2<f32>,map:vec3<f32>,front:bool)->vec3<f32>{
 let face=select(-1.,1.,front);let n=normalize(normal)*face;
 let q1perp=cross(q1,n);let q0perp=cross(n,q0);
 let t=q1perp*du.x+q0perp*dv.x;let b=q1perp*du.y+q0perp*dv.y;let det=max(dot(t,t),dot(b,b));
 let scale=select(0.,face*inverseSqrt(max(det,1e-30)),det>0.);
 return normalize(t*(map.x*scale)+b*(map.y*scale)+n*map.z);
}
fn material_roughness(base:f32,dx:vec3<f32>,dy:vec3<f32>)->f32{
 let dxy=max(abs(dx),abs(dy));return min(max(base,.045)+max(max(dxy.x,dxy.y),dxy.z),1.);
}
fn ggx_brdf(f0:vec3<f32>,rough:f32,n:vec3<f32>,eye:vec3<f32>,sun:vec3<f32>)->vec3<f32>{
 let half_vector=normalize(sun+eye);let nl=clamp(dot(n,sun),0.,1.);let nv=clamp(dot(n,eye),0.,1.);let nh=clamp(dot(n,half_vector),0.,1.);let vh=clamp(dot(eye,half_vector),0.,1.);
 let r=max(rough,.045);let alpha=r*r;let a2=alpha*alpha;let denom=1.-nh*nh*(1.-a2);let d=(a2/(denom*denom))*(1./3.141592654);
 let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);let visibility=.5/max(gv+gl,1e-6);
 let fresnel=exp2((-5.55473*vh-6.98316)*vh);let f=f0*(1.-fresnel)+vec3(fresnel);return (f*visibility)*d;
}
fn standard_light(color:vec3<f32>,n:vec3<f32>,world:vec3<f32>,rough:f32)->vec3<f32>{
 let sun=normalize(vec3(-.4,.8,.3));let eye=normalize(camera.eye.xyz-world);let nl=max(dot(n,sun),0.);let metallic=material.flags.w;let f0=mix(vec3(.04),color,metallic);
 let specular=ggx_brdf(f0,rough,n,eye,sun);let diffuse=(color*(1.-metallic))*(1./3.141592654);
 return color*.48+(.52*3.141592654)*(diffuse+specular)*nl;
}
@fragment fn fs_body(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 // KTX/glTF flipY=false, repeated UV, authored mips, sRGB hardware decode only
 // for color_map. Normal data and vertex colors remain linear.
 let du=dpdx(in.uv);let dv=dpdy(in.uv);let texel=textureSampleGrad(color_map,map_sampler,in.uv,du,dv);
 let sample_normal=textureSampleGrad(normal_map,map_sampler,in.uv,du,dv).xyz*2.-vec3(1.);
 let map=vec3(sample_normal.xy*material.surface.xy,sample_normal.z);
 let mapped=tangent_normal(in.normal,dpdx(in.world),dpdy(in.world),du,dv,map,front);
 let n=select(normalize(in.normal)*select(-1.,1.,front),mapped,material.flags.x>.5);
 let view_geometry=normalize(in.view_normal);let rough=material_roughness(material.surface.w,dpdx(view_geometry),dpdy(view_geometry));
 let vertex=select(vec4(1.),in.color,material.flags.z>.5);var diffuse=material.base*texel*vertex;
 if(material.flags.y>.5 && pose.body.top.w+pose.body.bottom.w>0.){diffuse=vec4(dyed(diffuse.rgb,in.uv),diffuse.a);}
 if(diffuse.a<material.surface.z){discard;}
 return vec4(standard_light(diffuse.rgb,n,in.world,rough),1.);
}
@fragment fn fs_phone(in:Output)->@location(0) vec4<f32>{
 let sun=normalize(vec3(-.4,.8,.3));return vec4(material.base.rgb*(.48+.52*max(dot(normalize(in.normal),sun),0.)),1.);
}
