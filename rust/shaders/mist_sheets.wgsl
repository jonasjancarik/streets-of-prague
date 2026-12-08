// src/weather.ts + webgpu/weather.ts default sheets; Source noise and shared
// lamp maps are retained by the atmosphere. Straight alpha before shared grade.
struct Camera { view_projection:mat4x4<f32>, eye:vec4<f32> };
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame { centre:vec4<f32>, shape:vec4<f32>, fog:vec4<f32> };
@group(1) @binding(0) var<uniform> f:Frame;
@group(3) @binding(4) var repeat_sampler:sampler;
@group(3) @binding(7) var noise:texture_2d<f32>;
struct LampClose {matrix:mat4x4<f32>,pool:vec4<f32>,dir:vec4<f32>,colour:vec4<f32>,head:vec4<f32>};
struct LampFrame {box_xz:vec4<f32>,control:vec4<f32>,shadow:vec4<f32>,near:vec4<f32>,close:array<LampClose,3>,roi:vec4<f32>,selected:vec4<i32>};
@group(3) @binding(8) var<uniform> lamp_frame:LampFrame;
@group(3) @binding(9) var lamp_map:texture_2d<f32>;
@group(3) @binding(10) var lamp_high:texture_2d<f32>;
@group(3) @binding(11) var lamp_sampler:sampler;
@group(3) @binding(15) var lamp_open:texture_2d<f32>;
@group(3) @binding(16) var lamp_near:texture_2d<f32>;

@group(3) @binding(17) var lamp_close:texture_depth_2d;
// Exact Source4x4 manually weighted PCF; every tap stays in its own2048 slot.
fn source_lamp_posed(w:vec3<f32>,n:vec3<f32>,has_normal:bool)->vec3<f32>{
 var lost=vec3(0.);
 for(var slot=0u;slot<3u;slot++){
  let s=lamp_frame.close[slot];if(s.dir.w<=0.){continue;}
  let o=w.xz-s.pool.xy;let q=vec2(dot(o,s.dir.xy)/s.pool.z,dot(o,vec2(-s.dir.y,s.dir.x))/s.pool.w);
  let d=dot(q,q);let e=d*s.dir.z*s.dir.z+1.;let f=inverseSqrt(e)/e*(1.-smoothstep(.5,1.,d))*1.8;
  if(f<=.002){continue;}
  let toward=s.head.xyz-w;let length=max(length(toward),.000001);let texel=length*s.head.w;
  let p=s.matrix*vec4(w+select(vec3(0.),n*.06,has_normal)+toward/length*(texel+.02),1.);
  let ndc=p.xyz/p.w;if(p.w<=0.||abs(ndc.x)>=1.||abs(ndc.y)>=1.||ndc.z>=1.){continue;}
  let at=vec2(ndc.x*.5+.5,.5-ndc.y*.5)*2048.-.5;let i0=floor(at);let fr=fract(at);
  let wx=array<f32,4>(1.-fr.x,1.,1.,fr.x);let wy=array<f32,4>(1.-fr.y,1.,1.,fr.y);var shown=0.;
  for(var y=-1;y<=2;y++){for(var x=-1;x<=2;x++){
   let c=vec2<i32>(clamp(i0+vec2(f32(x),f32(y)),vec2(0.),vec2(2047.)));
   let depth=textureLoad(lamp_close,vec2(c.x+i32(slot)*2048,c.y),0);
   shown+=step(ndc.z,depth)*wx[u32(x+1)]*wy[u32(y+1)];
  }}
  lost+=s.colour.rgb*f*(1.-shown/9.)*s.dir.w;
 }
 return lost;
}

fn source_lamp_near_sample(w:vec3<f32>,l:vec4<f32>)->vec4<f32>{
 if(lamp_frame.near.w<.5){return l;}let q=(w.xz-lamp_frame.near.xy)*lamp_frame.near.z;
 let k=1.-smoothstep(.8,1.,max(abs(q.x),abs(q.y)));
 if(k<=0.){return l;}return mix(l,textureSampleLevel(lamp_near,lamp_sampler,vec2(q.x*.25+.25,.5-q.y*.5),0.),k);
}
struct SourceLampLow {light:vec4<f32>,reference:vec4<f32>};
fn source_lamp_low(w:vec3<f32>,at:vec2<f32>,n:vec3<f32>,has_normal:bool)->SourceLampLow{
 var l=source_lamp_near_sample(w,textureSampleLevel(lamp_map,lamp_sampler,at,0.));var reference=l;var opened=0.;
 if(lamp_frame.shadow.z>.5){let o=textureSampleLevel(lamp_open,lamp_sampler,at,0.);let oy=w.y-(o.a/max(dot(o.rgb,vec3(.3,.59,.11)),.0001)+lamp_frame.control.x);opened=smoothstep(2.2,3.4,oy);l=vec4(mix(l.rgb,o.rgb,opened),l.a);reference=o;}
 if(lamp_frame.roi.w>.5){let inside=1.-smoothstep(lamp_frame.roi.z*.75,lamp_frame.roi.z,length(w.xz-lamp_frame.roi.xy));if(inside>0.){let q=(w.xz-lamp_frame.near.xy)*lamp_frame.near.z;let back=textureSampleLevel(lamp_near,lamp_sampler,vec2(q.x*.25+.75,.5-q.y*.5),0.).rgb;let gone=source_lamp_posed(w,n,has_normal);l=vec4(l.rgb+(back*(1.-opened)-gone)*inside,l.a);}}
 // Source lampLight clamps the posed subtraction before height and wall rolloff.
 return SourceLampLow(vec4(max(l.rgb,vec3(0.)),l.a),reference);
}
fn source_lamp_from(l:vec4<f32>,reference:vec4<f32>,world_y:f32,normal_y:f32,roofs:bool,low:vec2<f32>)->vec3<f32>{
 let dy=world_y-(reference.a/max(dot(reference.rgb,vec3(.3,.59,.11)),.0001)+lamp_frame.control.x);
 let facing=select(vec2(.5,.8),vec2(.34,.57),roofs);let over=select(vec2(3.5,5.5),vec2(1.2,2.2),roofs);
 let k=(1.-smoothstep(3.,11.,dy))*smoothstep(low.x,low.y,dy)*(1.-smoothstep(facing.x,facing.y,normal_y)*smoothstep(over.x,over.y,dy));return l.rgb*k;
}
fn source_lamp_base(w:vec3<f32>,n:vec3<f32>,has_normal:bool,roofs:bool)->vec3<f32>{
 if lamp_frame.control.y<=.005 {return vec3(0.);}
 let uv=(w.xz-lamp_frame.box_xz.xy)*lamp_frame.box_xz.zw*.5+vec2(.5);
 if any(uv<vec2(0.))||any(uv>vec2(1.)){return vec3(0.);}
 let at=vec2(uv.x,1.-uv.y);
 let low=source_lamp_low(w,at,n,has_normal);var c=source_lamp_from(low.light,low.reference,w.y,n.y,roofs,vec2(-22.,-16.));
 if lamp_frame.control.w>.5 {let h=textureSampleLevel(lamp_high,lamp_sampler,at,0.);c+=source_lamp_from(h,h,w.y,n.y,roofs,vec2(-5.,-2.5));}
 return c*lamp_frame.control.y;
}
fn source_lamp_particle(w:vec3<f32>)->vec3<f32>{return source_lamp_base(w,vec3(0.,-1.,0.),false,false);}
fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{
 let c=source_lamp_base(w,n,true,roofs);return c/(1.+dot(c,vec3(.3,.59,.11))/.85*(1.-smoothstep(.3,.7,n.y)));
}

struct Out { @builtin(position) position:vec4<f32>, @location(0) world:vec3<f32>, @location(1) height:f32 };
@vertex fn mist_vertex(@builtin(vertex_index) v:u32,@builtin(instance_index) layer:u32)->Out {
 let corners=array<vec2<f32>,6>(vec2(-.5,-.5),vec2(-.5,.5),vec2(.5,-.5),vec2(.5,-.5),vec2(-.5,.5),vec2(.5,.5));
 let p=vec3(f.centre.x+corners[v].x*f.centre.w,f.centre.y+f32(layer)*f.shape.x,f.centre.z+corners[v].y*f.centre.w);
 var o:Out;o.position=camera.view_projection*vec4(p,1.);o.world=p;o.height=f32(layer)*f.shape.y;return o;
}
fn vnoise(p:vec2<f32>)->f32 {let i=floor(p);let a=fract(p);let uv=(i-256.*floor(i/256.)+a*a*(3.-2.*a)+.5)/256.;return textureSampleLevel(noise,repeat_sampler,uv,0.).r;}
fn display_to_scene(d:vec3<f32>)->vec3<f32>{
 let s=min(select(pow((d+.055)/1.055,vec3(2.4)),d/12.92,d<=vec3(.04045)),vec3(.7));
 if f.fog.w<0.{return s/max(-f.fog.w,.001);}let l=dot(s,vec3(.2126,.7152,.0722));let y=clamp((s-l)/.9+l,vec3(0.),vec3(.999));let a=2.51-2.43*y;let b=.15-.59*y;return(-b+sqrt(b*b+4.*a*.14*y))/(2.*a)/max(f.fog.w,.001);
}
@fragment fn mist_fragment(i:Out)->@location(0) vec4<f32>{
 let p=i.world.xz;let h=i.height;let t=f.shape.z;
 let bank=vnoise(p/220.+t*vec2(.006,.002));
 let wisp=vnoise(p/36.+h*1.9+t*vec2(.03,.012))*.65+vnoise(p/12.+7.-h*3.1-t*vec2(.02,.035))*.35;
 let alpha=f.shape.w*smoothstep(.6,.76,bank*.6+wisp*.6-h*.01);
 let colour=f.fog.rgb+(1.-exp(source_lamp_particle(i.world)*(-.5)))*.6;
 return vec4(display_to_scene(colour),alpha);
}
