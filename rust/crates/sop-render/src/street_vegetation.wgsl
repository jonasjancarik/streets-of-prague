// Source webgpu/streetGrass.ts and streetLitter.ts. Receive only, no cast.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame{park:vec4<f32>,weather:vec4<f32>,sway:vec4<f32>};
@group(1) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(1) var picture:texture_2d<f32>;
@group(1) @binding(2) var picture_sampler:sampler;
@group(1) @binding(3) var noise_sampler:sampler;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) tint:vec3<f32>,@location(4) data:vec4<f32>,@location(5) depth:f32,@location(6) centre:vec3<f32>};
fn output(p:vec3<f32>,n:vec3<f32>,uv:vec2<f32>,tint:vec3<f32>,data:vec4<f32>)->Out{var o:Out;o.clip=camera.view_projection*vec4(p,1.);o.world=p;o.centre=p;o.normal=n;o.uv=uv;o.tint=tint;o.data=data;o.depth=o.clip.w;return o;}
fn vegetation_noise(p:vec2<f32>)->f32{let i=floor(p);let f=fract(p);return textureSampleLevel(source_noise,noise_sampler,((i-256.*floor(i/256.))+f*f*(vec2(3.)-2.*f)+vec2(.5))/256.,0.).r;}
@vertex fn vs_grass(@location(0) centre:vec3<f32>,@location(1) corner:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) blade:vec3<f32>,@location(4) lie:vec2<f32>)->Out{
 let far=distance(camera.eye.xyz,centre);let lasts=mix(5.,24.,smoothstep(.85,.15,blade.y));// Snow buries most tufts early and a few late; a buried one is gone, not laid flat on top.
 let under=.05+.4*pow(fract(blade.x*9.7+blade.y*5.3),6.);let clear=1.-smoothstep(under,under+.12,frame.weather.y);
 let kept=(1.-smoothstep(lasts*.75,lasts,far))*clear;let wider=mix(1.,select(1.9,1.4,blade.x>1.5),smoothstep(5.,17.,far))*step(.01,clear);let gust=sin(frame.sway.x*1.7-dot(centre.xz,frame.sway.zw)*.35)+sin(frame.sway.x*4.1+blade.x*40.)*.4+.5;let bend=vec3(frame.sway.z,0.,frame.sway.w)*gust*uv.y*blade.z*frame.sway.y*.55;
 var out=output(centre+vec3(corner.x*wider,corner.y*kept,corner.z*wider)+bend,normalize(vec3(-lie.x,1.,lie.y)),uv,vec3(1.),vec4(blade,far));out.centre=centre;return out;
}
@vertex fn vs_litter(@location(0) centre:vec3<f32>,@location(1) corner:vec3<f32>,@location(2) normal:vec3<f32>,@location(3) uv:vec2<f32>,@location(4) tint:vec3<f32>,@location(5) leaf:vec2<f32>)->Out{
 let far=distance(camera.eye.xyz,centre);let amount=clamp(frame.weather.w*2.-.8,0.,1.);let kept=smoothstep(leaf.y*.95,leaf.y*.95+.05,amount)*(1.-smoothstep(17.,22.,far))*(1.-smoothstep(.12,.55,frame.weather.y));return output(centre+corner*kept,normal,uv,tint,vec4(leaf,0.,far));
}
fn road_noise(p:vec2<f32>)->f32{return vegetation_noise(p);}
fn road_fbm2(p:vec2<f32>)->f32{return (road_noise(p)*2.+road_noise(p*2.03+vec2(11.7)))/3.;}
fn road_fbm(p:vec2<f32>)->f32{var s=0.;var a=.5;var q=p;for(var i=0;i<4;i++){s+=road_noise(q)*a;q=q*2.03+vec2(11.7);a*=.5;}return s;}
// Weeds in the paving carry two more in their tone: dusty olive, some gone to straw.
@fragment fn fs_grass(i:Out)->@location(0) vec4<f32>{
 let p=textureSample(picture,picture_sampler,vec2(i.uv.x,1.-(i.uv.y*.66+.2)));
 let column=floor(i.uv.x*150.);let cut=fract(sin(column*127.1+floor(i.data.x*97.)*311.7)*43758.5453);
 let stands=step(.4,cut)*step(i.uv.y,fract(cut*7.7)*.75+.3)*step(fract(cut*13.3)*.16,i.uv.y);
 if(p.a*stands<.3){discard;}
 let light=dot(p.rgb,vec3(.3,.59,.11));let weed=step(1.5,i.data.x);let q=vec2(i.centre.x,-i.centre.z);
 // The colour of the turf it stands in: dark at the root as the thatch, light at the tip.
 let c=lawn_tone(vec3(.153,.258,.0742),q,frame.park,lawn_clump(q),1.);
 let own=mix(vec3(.93,.98,.98),vec3(1.10,1.03,.86),fract(i.data.x*5.7))*mix(.86,1.12,i.data.x-2.*weed);
 var shown=mix(c*own*mix(.50,1.32,smoothstep(.02,.42,i.uv.y))*(.62+.62*light),c,smoothstep(3.,12.,i.data.w));
 shown=mix(shown,dot(shown,vec3(.3,.59,.11))*vec3(1.36,1.27,.80),step(.93,fract(i.data.x*17.3))*.8);
 if(weed>.5){
  let grey=vec3(dot(shown,vec3(.3,.59,.11)));shown=mix(grey*vec3(1.08,1.02,.8),shown,.42)*.8;
  shown=mix(shown,grey*vec3(1.2,1.,.66)*.85,smoothstep(.62,.95,i.data.x-2.)*.8);
 }
 // What still stands out of snow is frozen straw.
 shown=mix(shown,dot(shown,vec3(.3,.59,.11))*vec3(1.75,1.42,.86),smoothstep(.02,.15,frame.weather.y)*.8);
 shown*=(road_fbm(q*.004)*.14+.93)*(1.-frame.weather.x*.2);
 return source_apply_fog(vec4(max(source_lambert(shown,normalize(i.normal),i.world),vec3(0.)),1.),i.depth);
}
@fragment fn fs_litter(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{let rib=1.-smoothstep(.006,.022,abs(i.uv.x));let side=abs(fract(i.uv.y*9.-abs(i.uv.x)*6.)-.5);let vein=1.-smoothstep(.015,.065,side);let edge=smoothstep(.15,.44,abs(i.uv.x));let shade=mix(.78,1.18,i.data.x)*(1.-edge*.15)*(1.-(rib*.2+vein*.1)*(1.-smoothstep(2.,6.,i.data.w)));let mottled=mix(.76,1.12,vegetation_noise(i.uv*18.+vec2(i.data.x*73.)));let c=i.tint*shade*mottled*(1.-frame.weather.x*.32);let n=normalize(select(-i.normal,i.normal,front));return source_apply_fog(vec4(max(source_lambert(c,n,i.world),vec3(0.)),1.),i.depth);}
