// The player's own figure: the street's model, clothes and bones, in the station's light.
struct OwnBody {model:mat4x4f,normal:array<vec4f,3>,top:vec4f,bottom:vec4f,bones:array<mat4x4f,80>}
// `light` takes the place of the phone, which stays in the pocket down here.
struct OwnPose {body:OwnBody,spare:mat4x4f,light:vec4f,more:array<vec4f,2>}
struct Regions {rects:array<vec4f,16>,keyed:array<vec4f,4>,keep:array<vec4f,2>,reference:vec4f,light:vec4f}
struct Cloth {dye:Regions,base:vec4f,surface:vec4f,flags:vec4f}
@group(1) @binding(0) var<uniform> own:OwnPose;
@group(2) @binding(0) var<uniform> suit:Cloth;
@group(2) @binding(1) var suit_colour:texture_2d<f32>;
@group(2) @binding(2) var suit_normal:texture_2d<f32>;
@group(2) @binding(3) var suit_sampler:sampler;
struct O {
 @builtin(position) clip:vec4f,
 @location(0) pos:vec3f,
 @location(1) n:vec3f,
 @location(2) uv:vec2f,
 @location(3) colour:vec4f,
}
@vertex fn vs_own(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) colour:vec3f,@location(3) joints:vec4u,@location(4) weights:vec4f,@location(5) uv:vec2f,@location(6) alpha:f32)->O{
 var q=vec4f(0.);var d=vec3f(0.);
 for(var i=0u;i<4u;i++){let bone=own.body.bones[joints[i]];q+=(bone*vec4f(p,1.))*weights[i];d+=(bone*vec4f(n,0.)).xyz*weights[i];}
 let shift=vec3f(own.body.normal[0].w,own.body.normal[1].w,own.body.normal[2].w);
 let w=(own.body.model*vec4f(q.xyz+shift*(1.-q.w),1.)).xyz;
 let m=mat3x3f(own.body.normal[0].xyz,own.body.normal[1].xyz,own.body.normal[2].xyz)*d;
 // The street has its height along y.
 let at=vec3f(w.x,-w.z,w.y);
 return O(scene.vp*vec4f(at,1.),at,vec3f(m.x,-m.z,m.y),uv,vec4f(colour,alpha));
}
fn in_rect(r:vec4f,p:vec2f)->f32{return step(r.x,p.x)*step(p.x,r.z)*step(r.y,p.y)*step(p.y,r.w);}
fn region(offset:u32,keep:vec4f,light:f32,p:vec2f,ch:vec3f,l:f32)->f32{
 let d=distance(ch,keep.xyz);var key=1.;
 if(keep.w>0.){key=smoothstep(keep.w,keep.w*1.6,d);}else if(keep.w<0.){key=1.-smoothstep(-keep.w,-keep.w*1.6,d);}
 var w=0.;
 for(var i=0u;i<8u;i++){let k=offset+i;w=max(w,in_rect(suit.dye.rects[k],p)*mix(1.,key,suit.dye.keyed[k/4u][k%4u]));}
 return w*(1.-smoothstep(light,light*1.3,l));
}
fn dyed(c:vec3f,uv:vec2f)->vec3f{
 let s=pow(max(c,vec3f(0.)),vec3f(1./2.2));let ch=s/max(s.x+s.y+s.z,1e-3);let l=dot(c,vec3f(.2126,.7152,.0722));let p=uv*512.;
 let top=own.body.top;let bottom=own.body.bottom;let y=suit.dye;
 let out=mix(c,top.xyz*min(pow(l/y.reference.x,y.reference.z),2.5),region(0u,y.keep[0],y.light.x,p,ch,l)*top.w);
 return mix(out,bottom.xyz*min(pow(l/y.reference.y,y.reference.w),2.5),region(8u,y.keep[1],y.light.y,p,ch,l)*bottom.w);
}
@fragment fn fs_own(in:O,@builtin(front_facing) front:bool)->@location(0) vec4f{
 let du=dpdx(in.uv);let dv=dpdy(in.uv);
 var c=suit.base*textureSampleGrad(suit_colour,suit_sampler,in.uv,du,dv);
 if(suit.flags.z>.5){c*=in.colour;}
 let map=textureSampleGrad(suit_normal,suit_sampler,in.uv,du,dv).xyz*2.-1.;
 if(c.a<suit.surface.z){discard;}
 if(suit.flags.y>.5&&own.body.top.w+own.body.bottom.w>0.){c=vec4f(dyed(c.rgb,in.uv),c.a);}
 let face=select(-1.,1.,front);
 var n=normalize(in.n)*face;
 if(suit.flags.x>.5){
  let q0=dpdx(in.pos);let q1=dpdy(in.pos);
  let a=cross(q1,n);let b=cross(n,q0);
  let t=a*du.x+b*dv.x;let u=a*du.y+b*dv.y;
  let det=max(dot(t,t),dot(u,u));
  let k=select(0.,face*inverseSqrt(max(det,1e-30)),det>0.);
  n=normalize(t*(map.x*suit.surface.x*k)+u*(map.y*suit.surface.y*k)+n*map.z);
 }
 let v=normalize(scene.eye.xyz-in.pos);
 let e=own.light.rgb+scene.sky.rgb*own.light.a+beam(in.pos,n)+sunlight(in.pos,n)*0.8;
 // Lamps above, their bounce from the floor and a little from the sides.
 let shade=0.5+0.42*n.z+0.12*n.x;
 let rough=clamp(suit.surface.w,0.25,1.);
 let h=normalize(v+vec3f(0.12,0.1,1.));
 let gloss=pow(max(dot(n,h),0.),mix(60.,6.,rough))*mix(0.16,0.015,rough);
 let rim=pow(1.-max(dot(n,v),0.),4.)*0.05;
 return vec4f((c.rgb*shade+rim+gloss)*e*1.15,1.);
}
