// Source map/fences.ts, map/railings.ts, webgpu/streetHedges.ts.
// No CUTAWAY: Source fences/hedges retain ordinary depth during Metro pictures.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame{season:vec4<f32>,weather:vec4<f32>,wind:vec4<f32>};
@group(1) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(1) var picture:texture_2d<f32>;
@group(1) @binding(2) var picture_sampler:sampler;
@group(1) @binding(4) var noise_sampler:sampler;
struct Material{kind:vec4<u32>};
@group(1) @binding(3) var<uniform> material:Material;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) leaf:vec4<f32>,@location(4) depth:f32};
fn output(p:vec3<f32>,n:vec3<f32>,uv:vec2<f32>,leaf:vec4<f32>)->Out{var o:Out;o.clip=camera.view_projection*vec4(p,1.);o.world=p;o.normal=n;o.uv=vec2(uv.x,1.-uv.y);o.leaf=leaf;o.depth=o.clip.w;return o;}
@vertex fn vs_base(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>)->Out{return output(p,n,uv,vec4(0.));}
@vertex fn vs_skin(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) height:f32)->Out{var at=p;if(distance(p,camera.eye.xyz)>=60.){at.y-=50.;}return output(at,n,uv,vec4(0.,height,0.,0.));}
@vertex fn vs_leaf(@builtin(vertex_index) vertex:u32,@location(0) centre:vec3<f32>,@location(1) n:vec3<f32>,@location(2) leaf:vec4<f32>,@location(3) a:vec3<f32>,@location(4) b:vec3<f32>,@location(5) c:vec3<f32>,@location(6) d:vec3<f32>)->Out{
 let order=array<u32,6>(0u,1u,2u,0u,2u,3u);let corners=array<vec3<f32>,4>(a,b,c,d);let uvs=array<vec2<f32>,4>(vec2(0.,0.),vec2(1.,0.),vec2(1.,1.),vec2(0.,1.));let corner=corners[order[vertex]];let uv=uvs[order[vertex]];
 let far=distance(camera.eye.xyz,centre);let rank=leaf.w;
 let lasts=mix(14.,60.,smoothstep(.8,.2,rank)*.75+(1.-smoothstep(0.,.2,rank))*.25);
 let kept=1.-smoothstep(lasts*.8,lasts,far);let grown=mix(1.,1.7,smoothstep(14.,46.,far));
 let stir=(sin(frame.weather.z*2.9+leaf.x*61.)+sin(frame.weather.z*1.3+centre.x*.7+centre.z*.5))*frame.wind.z*leaf.z*.008;
 let at=centre+corner*kept*grown+vec3(frame.wind.x,.4,frame.wind.y)*stir;return output(at,n,uv,leaf);
}
fn hedge_noise(p:vec2<f32>)->f32{let i=floor(p);let f=fract(p);return textureSampleLevel(source_noise,noise_sampler,((i-256.*floor(i/256.))+f*f*(f*(-2.)+vec2(3.))+vec2(.5))/256.,0.).r;}
@fragment fn fs_fence(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{let k=material.kind.x;let tex=textureSample(picture,picture_sampler,i.uv);let hedge_at=vec2(i.world.x+i.world.z*.7,i.world.y+i.world.z*.3);let hedge_near=1.-smoothstep(.01,.035,length(fwidth(hedge_at)));let alpha=select(.5,.19,k==5u);if((k==0u||k==2u||k==4u||k==5u||k==7u)&&tex.a<alpha){discard;}var c=tex.rgb;let n=normalize(select(i.normal,-i.normal,k==4u&&!front));
 if(k==1u){let v=1.-i.uv.y;let shade=select(1.-.3*smoothstep(.12,.3,abs(fract(v)-.5)),mix(.55,1.,smoothstep(0.,1.,v)),v<1.5);let at=vec2(i.world.x+i.world.z*.7,i.world.y+i.world.z*.3);let near=hedge_near;let leaf=hedge_noise(at*31.)*.6+hedge_noise(at*vec2(83.,71.)+vec2(9.))*.4-.5;let gap=smoothstep(.6,.8,hedge_noise(at*12.+vec2(3.)));let close=(1.+leaf*1.1*near)*(1.-gap*.5*near);let mottling=hedge_noise(at*.55+vec2(21.))*.3+.86;let growth=mix(vec3(1.),vec3(1.16,1.12,.72),smoothstep(.55,1.,v)*hedge_noise(at*1.7+vec2(5.))*.7);c*=frame.season.rgb*shade*close*mottling*growth;}
 if(k==6u){let mottling=hedge_noise(vec2(i.world.x+i.world.z*.7,i.world.y)*.55+vec2(21.))*.3+.84;let shade=mix(.5,.9,smoothstep(0.,.5,i.leaf.y));c*=frame.season.rgb*shade*mottling*(1.-frame.weather.x*.18);let snow=smoothstep(.35,.85,n.y)*smoothstep(.2,.8,frame.weather.y)*.75;c=mix(c,vec3(.78,.8,.84),snow);}
 if(k==7u){let shade=mix(.5,.98,smoothstep(.05,.9,i.leaf.z))*mix(.6,1.,smoothstep(0.,.45,i.leaf.y));let young=smoothstep(.72,1.,fract(i.leaf.x*7.3))*smoothstep(.4,1.,i.leaf.z)*smoothstep(.3,1.,i.leaf.y);let dry=mix(vec3(1.),vec3(1.22,1.16,.74),young*.6);c*=vec3(.9,.96,.9)*frame.season.rgb*shade*mix(.78,1.1,i.leaf.x)*dry*(1.-frame.weather.x*.18);let snow=smoothstep(.35,.85,n.y)*smoothstep(.2,.8,frame.weather.y)*i.leaf.z*.6;c=mix(c,vec3(.78,.8,.84),snow);}
 return source_apply_fog(vec4(max(source_lambert(c,n,i.world),vec3(0.)),select(1.,tex.a,k==5u)),i.depth);
}
