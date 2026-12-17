// src/weather.ts + webgpu/weather.ts default sheets; Source noise and shared
// lamp maps are retained by the atmosphere. Straight alpha before shared grade.
struct Camera { view_projection:mat4x4<f32>, eye:vec4<f32> };
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame { centre:vec4<f32>, shape:vec4<f32>, fog:vec4<f32>, scales:vec4<f32>, blend:vec4<f32>, street:vec4<f32> };
@group(1) @binding(0) var<uniform> f:Frame;
@group(3) @binding(4) var repeat_sampler:sampler;
@group(3) @binding(7) var noise:texture_2d<f32>;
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
 let bank=vnoise(p/f.scales.x+t*vec2(.006,.002));
 let wisp=vnoise(p/f.scales.y+h*1.9+t*vec2(.03,.012))*.65+vnoise(p/f.scales.z+7.-h*3.1-t*vec2(.02,.035))*.35;
 let fade=select(1.,smoothstep(12.,50.,distance(camera.eye.xyz,i.world)),f.street.x>.5);
 let alpha=f.shape.w*fade*smoothstep(f.blend.z,f.blend.w,bank*f.blend.x+wisp*f.blend.y-h*f.scales.w);
 // Zero straight alpha leaves both the stored colour and depth untouched.
 if alpha==0. {return vec4(0.);}
 let colour=f.fog.rgb+(1.-exp(source_lamp_particle(i.world)*(-.5)))*.6;
 return vec4(display_to_scene(colour),alpha);
}
