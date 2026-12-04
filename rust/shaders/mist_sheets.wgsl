// src/weather.ts + webgpu/weather.ts default sheets; Source noise and shared
// lamp maps are retained by the atmosphere. Straight alpha before shared grade.
struct Camera { view_projection:mat4x4<f32>, eye:vec4<f32> };
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame { centre:vec4<f32>, shape:vec4<f32>, fog:vec4<f32> };
@group(1) @binding(0) var<uniform> f:Frame;
@group(3) @binding(4) var repeat_sampler:sampler;
@group(3) @binding(7) var noise:texture_2d<f32>;
struct LampFrame {box_xz:vec4<f32>,control:vec4<f32>};
@group(3) @binding(8) var<uniform> lamp_frame:LampFrame;
@group(3) @binding(9) var lamp_map:texture_2d<f32>;
@group(3) @binding(10) var lamp_high:texture_2d<f32>;
@group(3) @binding(11) var lamp_sampler:sampler;
struct Out { @builtin(position) position:vec4<f32>, @location(0) world:vec3<f32>, @location(1) height:f32 };
@vertex fn mist_vertex(@builtin(vertex_index) v:u32,@builtin(instance_index) layer:u32)->Out {
 let corners=array<vec2<f32>,6>(vec2(-.5,-.5),vec2(-.5,.5),vec2(.5,-.5),vec2(.5,-.5),vec2(-.5,.5),vec2(.5,.5));
 let p=vec3(f.centre.x+corners[v].x*f.centre.w,f.centre.y+f32(layer)*f.shape.x,f.centre.z+corners[v].y*f.centre.w);
 var o:Out;o.position=camera.view_projection*vec4(p,1.);o.world=p;o.height=f32(layer)*f.shape.y;return o;
}
fn vnoise(p:vec2<f32>)->f32 {let i=floor(p);let a=fract(p);let uv=(i-256.*floor(i/256.)+a*a*(3.-2.*a)+.5)/256.;return textureSampleLevel(noise,repeat_sampler,uv,0.).r;}
fn lamp_from(l:vec4<f32>,y:f32,low:vec2<f32>)->vec3<f32>{let dy=y-(l.a/max(dot(l.rgb,vec3(.3,.59,.11)),.0001)+lamp_frame.control.x);return l.rgb*(1.-smoothstep(3.,11.,dy))*smoothstep(low.x,low.y,dy);}
fn lamp_at(w:vec3<f32>)->vec3<f32>{
 if lamp_frame.control.y<=.005{return vec3(0.);}let uv=(w.xz-lamp_frame.box_xz.xy)*lamp_frame.box_xz.zw*.5+.5;
 if any(uv<vec2(0.))||any(uv>vec2(1.)){return vec3(0.);}let at=vec2(uv.x,1.-uv.y);
 var c=lamp_from(textureSampleLevel(lamp_map,lamp_sampler,at,0.),w.y,vec2(-22.,-16.));
 if lamp_frame.control.w>.5{c+=lamp_from(textureSampleLevel(lamp_high,lamp_sampler,at,0.),w.y,vec2(-5.,-2.5));}return c*lamp_frame.control.y;
}
fn display_to_scene(d:vec3<f32>)->vec3<f32>{
 let s=min(select(pow((d+.055)/1.055,vec3(2.4)),d/12.92,d<=vec3(.04045)),vec3(.7));
 if f.fog.w<0.{return s/max(-f.fog.w,.001);}let l=dot(s,vec3(.2126,.7152,.0722));let y=clamp((s-l)/.9+l,vec3(0.),vec3(.999));let a=2.51-2.43*y;let b=.15-.59*y;return(-b+sqrt(b*b+4.*a*.14*y))/(2.*a)/max(f.fog.w,.001);
}
@fragment fn mist_fragment(i:Out)->@location(0) vec4<f32>{
 let p=i.world.xz;let h=i.height;let t=f.shape.z;
 let bank=vnoise(p/220.+t*vec2(.006,.002));
 let wisp=vnoise(p/36.+h*1.9+t*vec2(.03,.012))*.65+vnoise(p/12.+7.-h*3.1-t*vec2(.02,.035))*.35;
 let alpha=f.shape.w*smoothstep(.6,.76,bank*.6+wisp*.6-h*.01);
 let colour=f.fog.rgb+(1.-exp(lamp_at(i.world)*(-.5)))*.6;
 return vec4(display_to_scene(colour),alpha);
}
