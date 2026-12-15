// src/webgpu/glows.ts setSpriteShade. World-space fragments and flat
// ground marks share the same 64-byte stream as camera-facing plumes.
@group(1) @binding(0) var<storage,read> puffs:array<mat4x4<f32>>;
struct PuffOut {
 @builtin(position) clip:vec4<f32>,
 @location(0) q:vec2<f32>,
 @location(1) tint:vec4<f32>,
 @location(2) depth:f32,
 @location(3) @interpolate(flat) kind:u32,
 @location(4) data:vec4<f32>,
 @location(5) world:vec3<f32>,
 @location(6) normal:vec3<f32>,
 @location(7) turned:vec2<f32>,
};
fn puff_turn(v:vec3<f32>,axis:vec3<f32>,c:f32,s:f32)->vec3<f32>{
 return v*c+cross(axis,v)*s+axis*dot(axis,v)*(1.-c);
}
@vertex fn vs_puff(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->PuffOut{
 let quad=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
 let p=puffs[i];let q=quad[v];let kind=u32(p[2].w);let at=p[0].xyz;let radius=abs(p[0].w);
 let vp=camera.view_projection;
 let x=vec3(vp[0].x,vp[1].x,vp[2].x);let y=vec3(vp[0].y,vp[1].y,vp[2].y);
 let p11=length(y);
 var out:PuffOut;out.q=q;out.kind=kind;out.tint=p[1];
 if kind==2u {
  let screen=vec2(p11/length(x),1.)*p[3].w;
  let head=vp*vec4(at,1.);
  let tail0=vp*vec4(at-p[3].xyz*.045,1.);
  let tail=select(tail0,head,tail0.w<.05);
  let d=(head.xy/max(head.w,1e-6)-tail.xy/max(tail.w,1e-6))*screen;
  let dl=length(d);let dir=select(d/max(dl,.001),vec2(1.,0.),dl<.001);
  let wide=max(radius*p11*screen.y/max(head.w,1e-6),1.3);
  let end=mix(tail,head,q.x*.5+.5);
  let pad=(vec2(-dir.y,dir.x)*q.y+dir*q.x)*wide/screen*end.w*2.;
  out.clip=vec4(end.xy+pad,end.zw);
  if head.w<=0.{out.clip=vec4(0.,0.,-1.,1.);}
 } else if kind==3u {
  let c=cos(p[2].x);let s=sin(p[2].x);let seed=p[2].y;
  let axis=normalize(fract(vec3(91.7,47.3,13.1)*seed)-.5+vec3(0.,.001,0.));
  let flake=vec3(q.x*p[3].x,q.y,0.);
  let lying=vec3(flake.x*c-flake.y*s,0.,flake.x*s+flake.y*c);
  let tilt=normalize(vec3((fract(seed*7.13)-.5)*.5,1.,(fract(seed*3.71)-.5)*.5));
  let size=max(radius,1.2*distance(camera.eye.xyz,at)/(p11*p[3].y));
  let ratio=radius/max(size,1e-8);
  out.world=at+select(puff_turn(flake,axis,c,s),lying,p[0].w<0.)*size;
  out.normal=select(puff_turn(vec3(0.,0.,1.),axis,c,s),tilt,p[0].w<0.);
  out.data=vec4(seed,p[2].z,p[3].x,ratio*ratio);
  out.clip=vp*vec4(out.world,1.);
 } else if kind==4u {
  // Water shares WebGPU sprayDrawing with tyre spray, but never touches
  // a road plane. Its launch point and velocity stay fixed as it ages.
  let t=p[2].x;let k=p[3].w;
  let centre=at+p[3].xyz*t+vec3(0.,-4.9*t*t,0.);
  let clip=vp*vec4(centre,1.);
  let across=1.4*radius*(.6+k);
  out.clip=vec4(clip.xy+q*across*vec2(length(x)/p11,1.),clip.zw);
  out.data=vec4(0.,k,p[2].y,0.);
 } else {
  let r=vec2(p[2].x*q.x-p[2].y*q.y,p[2].y*q.x+p[2].x*q.y);
  let offset=select(normalize(x)*r.x+normalize(y)*r.y,vec3(r.x,0.,r.y),p[0].w<0.);
  out.turned=r;out.data=vec4(p[2].z,p[3].w,p[3].x,0.);
  out.clip=vp*vec4(at+offset*radius,1.);
 }
 out.depth=out.clip.w;return out;
}
fn puff_vnoise(p:vec2<f32>)->f32{let i=floor(p);let f=fract(p);return textureSampleLevel(source_noise,cloud_sampler,((i-256.*floor(i/256.))+f*f*(f*(-2.)+vec2(3.))+vec2(.5))/256.,0.).r;}
fn puff_noise(p:vec2<f32>)->f32{return (puff_vnoise(p)*2.+puff_vnoise(p*2.03+vec2(11.7)))/3.;}
fn puff_linear(d:vec3<f32>)->vec3<f32>{
 return select(pow((d+.055)/1.055,vec3(2.4)),d/12.92,d<=vec3(.04045));
}
fn puff_add(rgb:vec3<f32>)->vec3<f32>{
 return puff_linear(clamp(rgb,vec3(0.),vec3(1.)))*5.;
}
fn ggx(rough:f32,n:vec3<f32>,v:vec3<f32>,l:vec3<f32>)->vec3<f32>{let h=normalize(l+v);let nl=clamp(dot(n,l),0.,1.);let nv=clamp(dot(n,v),0.,1.);let nh=clamp(dot(n,h),0.,1.);let vh=clamp(dot(v,h),0.,1.);let a=rough*rough;let a2=a*a;let d=a2/(3.141592654*pow(1.-nh*nh*(1.-a2),2.));let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);return source_fresnel(vec3(.04),1.,vh)*(.5/max(gv+gl,1e-6))*d;}
fn puff_chip(i:PuffOut)->vec4<f32>{
 let q=i.q;let k=i.data.x;let glass=i.data.y>.5;
 let outline=max(abs(q.x)*(k*.5+.75),abs(q.y)*(1.25-k*.5))+(q.x+q.y*(k-.5))*.25+abs(q.x+q.y)*fract(k*5.3)*.3;
 if outline>.85{discard;}
 let rim=smoothstep(.55,.85,outline);
 let fx=step(fract(k*3.3)*.6-.3,q.x)*2.-1.;let fy=step(fract(k*6.1)*.6-.3,q.y)*2.-1.;
 let lean=vec3(fx*(fract(k*13.7+fy*.31)*.5+.3),0.,fy*(fract(k*17.3+fx*.17)*.5+.3));
 let v=normalize(camera.eye.xyz-i.world);
 let face=normalize(i.normal+select(vec3(0.),lean,glass));
 let n=select(face,-face,dot(face,v)<0.);
 let c=select(puff_linear(i.tint.rgb),mix(vec3(.06,.09,.08),vec3(.2,.32,.28),rim),glass);
 let alpha=select(1.,mix(.4,.9,rim),glass)*i.tint.a*i.data.w;
 let rough=select(mix(.35,.75,fract(k*5.7)),.1,glass);
 let nv=clamp(dot(n,v),0.,1.);let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,nv),0.).rg;
 let radiance=light.radiance.xyz*source_cloud(i.world)*source_sun_visibility(i.world,n);
 let f0=vec3(.04);let color=source_direct_diffuse(n,v,light.sun.xyz,radiance,c,f0,1.)+source_direct_specular(n,light.sun.xyz,radiance,ggx(rough,n,v,light.sun.xyz),source_direct_compensation(fab,f0))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),c,source_single_scatter(fab,f0,1.),source_multi_scatter(fab,f0,1.));
 let facet=fract(k*29.1+fx*.37+fy*.71)*.9+.3;
 let reflected=light.sky_ref.xyz*mix(3.,12.,pow(1.-nv,3.))*mix(.6,1.3,rim)*facet;
 let lit=color+c*source_lamp_light(i.world,n,false)+select(vec3(0.),reflected,glass);
 return source_apply_fog(vec4(lit,alpha),i.depth);
}
@fragment fn fs_puff(i:PuffOut)->@location(0)vec4<f32>{
 let q=i.q;let d=length(q);let seed=i.data.x;let k=i.data.y;
 if i.kind==0u{
  let n=puff_noise(i.turned*1.7+seed*vec2(41.3,17.9)+k*vec2(.9,-.6));
  let shape=1.-smoothstep(.25,1.,d+(n-.5)*.8);
  let a=shape*clamp(n*1.1+.5,0.,1.)*i.tint.a;
  if a<.02{discard;}
  let shade=q.y*.18+.86+(n-.5)*.4;
  return weather_effect_rgba(i.tint.rgb*shade,a,i.depth,i.data.z);
 }
 if i.kind==1u{
  let n=puff_noise(i.turned*2.2+seed*vec2(23.1,57.7)+vec2(0.,k*-2.5));
  let shape=1.-smoothstep(.05,1.,d*((1.-n)*.7+.7));
  let a=shape*i.tint.a;
  if a<.004{discard;}
  let core=(1.-smoothstep(0.,.55,d))*shape;
  let colour=mix(i.tint.rgb,vec3(1.5,1.25,.8),core*.5)*(n*.5+.75);
  return vec4(puff_add(colour*a)*.4,a*.6);
 }
 if i.kind==2u{
  let across=1.-q.y*q.y;
  let a=across*mix(.3,1.,q.x*.5+.5)*i.tint.a;
  if a<.004{discard;}
  let hot=mix(i.tint.rgb,vec3(1.6,1.5,1.3),pow(max(across,0.),4.)*.5);
  return vec4(puff_add(hot*a),1.);
 }
 if i.kind==3u{return puff_chip(i);}
 let alpha=i.tint.a*(1.-k)*min(1.,k*8.)*(1.-smoothstep(.1,1.,d));
 if alpha<.004{discard;}
 return weather_effect_rgba(i.tint.rgb,alpha,i.depth,i.data.z);
}
