// Source streaks.ts quad + webgpu/glows.ts setStreakShade (the WebGPU material).
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Streak{at:vec4<f32>,dir:vec4<f32>,colour:vec4<f32>};
struct StreakFrame{control:vec4<f32>};
@group(1) @binding(0) var<storage,read> streaks:array<Streak>;
@group(1) @binding(1) var<uniform> streak_frame:StreakFrame;
@group(1) @binding(2) var streak_noise_sampler:sampler;
struct StreakOut{@builtin(position) clip:vec4<f32>,@location(0) uv:vec2<f32>,@location(1) colour:vec3<f32>,@location(2) p:vec2<f32>};
// PlaneGeometry(1,1).rotateX(-PI/2).translate(0,0,.25): x across, z from a
// quarter behind the mirror point to three quarters towards the camera; uv.y 1 at the back.
@vertex fn vs_streak(@builtin(vertex_index) v:u32,@builtin(instance_index) index:u32)->StreakOut{
 let q=array<vec2<f32>,6>(vec2(-.5,-.25),vec2(.5,-.25),vec2(.5,.75),vec2(-.5,-.25),vec2(.5,.75),vec2(-.5,.75));
 let s=streaks[index];let c=q[v];
 let w=s.at.xyz+vec3(s.dir.y,0.,-s.dir.x)*(c.x*s.at.w)+vec3(s.dir.x,0.,s.dir.y)*(c.y*s.dir.z);
 var o:StreakOut;o.clip=camera.view_projection*vec4(w,1.);o.uv=vec2(c.x+.5,.75-c.y);o.colour=s.colour.rgb;o.p=vec2(w.x,-w.z);return o;
}
// common.ts vnoise/fbm2 on the shared NOISE lattice (as the ground reads it).
fn streak_noise(p:vec2<f32>)->f32{let i=floor(p);let f=fract(p);return textureSampleLevel(source_noise,streak_noise_sampler,((i-256.*floor(i/256.))+f*f*(f*(-2.)+vec2(3.))+vec2(.5))/256.,0.).r;}
fn streak_fbm2(p:vec2<f32>)->f32{return (streak_noise(p)*2.+streak_noise(p*2.03+vec2(11.7)))/3.;}
fn streak_eotf(c:vec3<f32>)->vec3<f32>{return select(c/12.92,pow((c+vec3(.055))/1.055,vec3(2.4)),c>vec3(.04045));}
@fragment fn fs_streak(i:StreakOut)->@location(0) vec4<f32>{
 let along=1.-i.uv.y;let x=(i.uv.x-.5)*2.;
 let f=select((1.-along)/.75,along/.25,along<.25);
 let across=1.-x*x;
 // Brightest in the puddles: the ground's own pattern (WEATHER_GLSL).
 let puddle=smoothstep(.66,.71,streak_fbm2(i.p*.3+vec2(31.))*.75+streak_fbm2(i.p*.04+vec2(7.))*.35);
 let flicker=1.-streak_frame.control.y*.5*streak_noise(vec2(along*9.+x*2.,streak_frame.control.z*4.));
 let a=f*f*across*across*streak_frame.control.x*lamp_frame.control.y*(puddle*.75+.25)*flicker*streak_frame.control.w;
 // additive(): unmap(colour, true), added on top in the linear frame.
 return vec4(streak_eotf(clamp(i.colour*a,vec3(0.),vec3(1.)))*5.,1.);
}
