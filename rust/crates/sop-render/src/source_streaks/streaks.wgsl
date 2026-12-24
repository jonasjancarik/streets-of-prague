// Source streaks.ts quad + webgpu/glows.ts setStreakShade (the WebGPU material).
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Streak{at:vec4<f32>,dir:vec4<f32>,colour:vec4<f32>};
struct StreakFrame{control:vec4<f32>};
@group(1) @binding(0) var<storage,read> streaks:array<Streak>;
@group(1) @binding(1) var<uniform> streak_frame:StreakFrame;
@group(1) @binding(2) var streak_noise_sampler:sampler;
struct StreakOut{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) edge:vec2<f32>,@location(2) @interpolate(flat) index:u32};
// A strip on the ground along the line from the camera to the light, over the points whose
// wet stones can still throw the light into the eye.
fn streak_way(s:Streak)->vec2<f32>{return vec2(sin(s.dir.x),cos(s.dir.x));}
fn streak_lamp(s:Streak)->vec3<f32>{
 // The street climbs evenly between the two, so the light's distance follows from its height.
 let high=max(camera.eye.y-s.at.y,.1);let far=distance(camera.eye.xz,s.at.xz)*s.colour.w;let way=streak_way(s);
 let back=2.*far/max(high+sqrt(max(high*high+4.*s.dir.y*far,0.)),.1);
 return s.at.xyz+vec3(-way.x*back,s.colour.w-.04-s.dir.y*back,-way.y*back);
}
@vertex fn vs_streak(@builtin(vertex_index) v:u32,@builtin(instance_index) index:u32)->StreakOut{
 let q=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
 let s=streaks[index];let c=q[v];let way=streak_way(s);
 let seen=distance(camera.eye.xyz,s.at.xyz);let lamp=distance(streak_lamp(s),s.at.xyz);
 let half_=s.at.w+min(.9*max(camera.eye.y-s.at.y,.1)/seen/(1./seen+1./max(lamp,.1)),2.5);
 let d=select(-s.dir.w,s.dir.z,c.y>0.);
 let w=s.at.xyz+vec3(way.y,0.,-way.x)*(c.x*half_)+vec3(way.x,s.dir.y,way.y)*d;
 var o:StreakOut;o.clip=camera.view_projection*vec4(w,1.);o.world=w;o.edge=c;o.index=index;return o;
}
// common.ts vnoise/fbm2 on the shared NOISE lattice (as the ground reads it).
fn streak_noise(p:vec2<f32>)->f32{let i=floor(p);let f=fract(p);return textureSampleLevel(source_noise,streak_noise_sampler,((i-256.*floor(i/256.))+f*f*(f*(-2.)+vec2(3.))+vec2(.5))/256.,0.).r;}
fn streak_fbm2(p:vec2<f32>)->f32{return (streak_noise(p)*2.+streak_noise(p*2.03+vec2(11.7)))/3.;}
@fragment fn fs_streak(i:StreakOut)->@location(0) vec4<f32>{
 let s=streaks[i.index];let way=streak_way(s);let across=vec3(way.y,0.,-way.x);let p=vec2(i.world.x,-i.world.z);
 let pixel=max(length(fwidth(i.world.xz)),.0005);
 let eye=camera.eye.xyz-i.world;var ray=streak_lamp(s)-i.world;
 // From a window comes the light of its nearest part.
 let side=dot(ray,across);ray-=across*clamp(side,-s.at.w,s.at.w);
 let v=normalize(eye);let h=normalize(v+normalize(ray));
 // Every grain tilts its own way, so the streak breaks up into sparks close by.
 let grain=1.-smoothstep(.01,.05,pixel);let broad=1.-smoothstep(.06,.4,pixel);
 let wave=(vec2(streak_noise(p*43.),streak_noise(p*43.+vec2(19.)))-vec2(.5))*.34*grain+(vec2(streak_noise(p*9.+vec2(5.)),streak_noise(p*9.+vec2(31.)))-vec2(.5))*.12*broad;
 let lean=h.xz/max(h.y,.05);let film_lean=lean+wave;
 let film=exp(-dot(film_lean,film_lean)*34.);
 // Standing water, where the ground has it (wet_ground.wgsl, less the kerb's part), mirrors
 // the light itself; the rain breaks it into pieces.
 let wet=streak_frame.control.x;let rain=streak_frame.control.y;
 let depth=streak_fbm2(p*.3+vec2(31.))*.72+streak_fbm2(p*.04+vec2(7.))*.32+(streak_noise(p*1.13+vec2(19.))-.5)*.13-mix(1.05,.665,smoothstep(.2,.95,wet));
 let pool=smoothstep(0.,.03,depth);
 let shake=(vec2(streak_noise(p*vec2(17.)+vec2(streak_frame.control.z*3.)),streak_noise(p*17.+vec2(9.)-vec2(streak_frame.control.z*3.4)))-vec2(.5))*(.02+.09*rain)*broad;
 let still=lean+shake;let mirror=exp(-dot(still,still)*420.)*2.2;
 let e=1.-clamp(dot(h,v),0.,1.);let e2=e*e;let fresnel=.05+.95*e2*e2*e;
 let ends=smoothstep(1.,.65,abs(i.edge.x))*smoothstep(1.,.75,abs(i.edge.y));
 let a=ends*fresnel*mix(film,mirror,pool)*wet*lamp_frame.control.y*streak_frame.control.w;
 return vec4(min(max(s.colour.rgb*a,vec3(0.)),vec3(4.)),1.);
}
