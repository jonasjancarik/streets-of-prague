struct SmokeFrame{view:mat4x4<f32>,tint:vec4<f32>,control:vec4<f32>,wind:vec4<f32>};
@group(1)@binding(0)var<uniform>smoke:SmokeFrame;
struct SmokeOut{@builtin(position)clip:vec4<f32>,@location(0)q:vec2<f32>,@location(1)alpha:f32,@location(2)depth:f32};
@vertex fn vs_smoke(@builtin(vertex_index)v:u32,@location(0)start:vec3<f32>,@location(1)puff:vec2<f32>)->SmokeOut{
 let quad=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
 let now=smoke.control.z;let small=step(1.5,puff.x);let own=puff.x-2.*small;let scale=1.-.5*small;let life=5.5*(.8+.4*own)*scale;let k=fract(now/life+puff.y);let t=k*life;
 let gust=vec2(sin(now*.5+puff.x*40.+k*5.),cos(now*.4+puff.x*23.+k*4.))*.6*k;
 let along=smoke.wind.xy*t*(.35+.65*k)+gust;let p=start+vec3(along.x,.9*t*(1.-.45*k),along.y);
 let wisp=fract(puff.y*7.31);let alpha=smoke.control.w*(.5+.5*own)*(.25+.75*wisp)*smoothstep(0.,.12,k)*pow(1.-k,1.5);
 let view=smoke.view*vec4(p,1.);let clip=camera.view_projection*vec4(p,1.);var across=0.;
 if view.z<0.{across=smoke.control.y*1.4*mix(.6,3.2,sqrt(k))*(.7+.6*wisp)*scale/(-view.z);}
 let q=quad[v];var o:SmokeOut;o.clip=vec4(clip.xy+q*across/smoke.control.xy*clip.w,clip.zw);o.q=q;o.alpha=alpha;o.depth=-view.z;return o;
}
@fragment fn fs_smoke(i:SmokeOut)->@location(0)vec4<f32>{
 let a=i.alpha*(1.-smoothstep(0.,1.,length(i.q)))*.15;if a<.004{discard;}
 let colour=min(max(smoke.tint.rgb*1.25,vec3(.3,.32,.36)),vec3(.96));return weather_effect_rgba(colour,a,i.depth,smoke.tint.w);
}
