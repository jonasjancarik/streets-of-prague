fn dome_noise(p:vec2<f32>)->f32 {return textureSampleLevel(source_noise,cloud_sampler,sky_noise_uv(p),0.0).r;}
fn dome_clouds(p:vec2<f32>)->f32 {return textureSampleLevel(clouds,cloud_sampler,p,0.0).r;}
// Metres to the nearest cloud from a point: at in repeats of the square, up in 0..1.
fn dome_volume(at:vec2<f32>,up:f32)->f32 {
 let uv=sky_volume_uv(at,up);
 return sky_volume_distance(textureSampleLevel(cloud_bank,dfg_sampler,uv.xy,0.0),uv.z);
}
const DOME_STEPS:i32=10;
// Walks a ray through the fair-weather clouds: cover, sunlight, clearness of the air.
fn dome_fair(d:vec3<f32>,over:vec2<f32>,shade:vec3<f32>)->vec3<f32> {
 let reach=sky_reach(d);let run=reach.y-reach.x;
 // Far away the pattern is bent, and whole groups of clouds swell or are missing, so that
 // its repeats do not show. Overhead the clouds stand over their shadows.
 let distant=smoothstep(3000.0,8000.0,reach.x);
 var origin=sky_origin(over,shade,light.cloud.xy);var fewer=0.0;
 if distant>0.0 {
  let middle=over+d.xz*(reach.x+run*0.4);
  let bend=(vec2<f32>(dome_noise(middle/3100.0),dome_noise(middle/2700.0+vec2<f32>(37.3)))-vec2<f32>(0.5))*distant;
  origin+=bend*0.14;fewer=(bend.x+bend.y)*120.0+distant*20.0;
 }
 // An edge is as soft as the piece of the layer that one pixel covers.
 let soft=8.0+reach.x*0.00035/max(d.y,0.02);
 let least=max(run/f32(DOME_STEPS)*0.45,12.0);
 var s=reach.x;var through=1.0;var mean=0.0;var was=0.0;var stride=0.0;var before=1000.0;
 for(var i=0;i<DOME_STEPS;i++){
  let up=(s*d.y-SKY_BOTTOM)/SKY_DEPTH;
  if up>=1.0||through<0.1 {break;}
  let at=origin+d.xz*(s/SKY_SPAN);
  var away=dome_volume(at,up)+fewer;
  // Torn threads round the clouds overhead, finer than the volume.
  if s<4500.0&&abs(away)<26.0 {away+=(dome_clouds(at*9.0+vec2<f32>(up*1.7,up*1.1))-0.5)*20.0*(1.0-s/4500.0);}
  let now=1.0-smoothstep(-soft,soft,away);
  // Only the piece of the stride inside the cloud counts, and it lies at the end where
  // the cloud is: the surface then runs on smoothly from one number of strides to the next.
  let low=min(before,away);let inside=clamp((soft-low)/max(max(before,away)-low,1.0),0.0,1.0);
  let part=through*min((was+now)*stride*inside*0.045,1.0);
  mean+=part*(s-stride*select(1.0-inside*0.5,inside*0.5,away<before));
  through-=part;was=now;before=away;
  stride=max(abs(away)*select(0.9,1.2,away>45.0),least);s+=stride;
 }
 let cover=min((1.0-through)*1.111,1.0)*smoothstep(0.02,0.055,d.y);
 if cover<0.004 {return vec3<f32>(0.0);}
 mean/=1.0-through;
 // Light: how deep the sun has to come through the cloud, at three distances.
 let at=origin+d.xz*(mean/SKY_SPAN);let up=(mean*d.y-SKY_BOTTOM)/SKY_DEPTH;
 let along=shade.xz/SKY_SPAN;let rise=shade.y/SKY_DEPTH;
 // Farther away the lumps are too small to see, and so are their shadows.
 let reached=26.0+soft*0.9;
 let a=dome_volume(at,up)+fewer;
 let b=dome_volume(at+along*reached,up+rise*reached)+fewer;
 let c=dome_volume(at+along*120.0,up+rise*120.0)+fewer;
 let facing=clamp((b-a)/reached,-1.0,1.0);
 let deep=2.75-smoothstep(-reached*1.6,reached*0.6,b)*1.25-smoothstep(-60.0,30.0,c)*1.5;
 let sunlit=exp(-deep)*(0.98+0.32*facing);
 let lit=clamp(sunlit+0.30*up-0.05,0.0,1.3);
 return vec3<f32>(cover,lit,exp(-mean/8500.0));
}
// Where high layers have drifted to. The cloud clock runs 0..1 and starts again; this
// turns back with the same speed instead of jumping.
fn dome_drift()->vec2<f32> {return sin(light.cloud.xy*6.2831853)*230.0;}
// The closed layer of cloudy, rainy and snowy weather: rolls and lumps a few hundred metres
// across under broad thick and thin places. Its lumps run together far away.
fn dome_deck(d:vec3<f32>,over:vec2<f32>,amount:f32)->vec3<f32> {
 let away=1800.0/max(d.y,0.03);
 let at=over+d.xz*away+dome_drift();
 let broad=vec2<f32>(dome_noise(at/4300.0),dome_noise(at/2900.0+vec2<f32>(11.7)))-vec2<f32>(0.5);
 let turned=vec2<f32>(at.x*0.82+at.y*0.57,at.y*0.82-at.x*0.57);
 let rolls=dome_clouds(turned*vec2<f32>(1.0/5600.0,1.0/3900.0)+broad*0.16)-0.5;
 let lumps=dome_clouds(at/1500.0+broad.yx*0.30+vec2<f32>(0.37))-0.5;
 let clear=1.0-smoothstep(4500.0,14000.0,away);
 let field=0.53+broad.x*0.26+broad.y*0.16+rolls*0.30*(1.0-smoothstep(14000.0,34000.0,away))+lumps*0.17*clear;
 return vec3<f32>(sky_deck(field,amount),sky_deck_shade(field,amount),exp(-away/16000.0));
}
// Ice cloud far above the cumulus: a few thin, combed patches, half transparent at most.
fn dome_veil(d:vec3<f32>,over:vec2<f32>)->f32 {
 let at=(over+d.xz*(8500.0/max(d.y,0.05))+dome_drift()*3.0)/1000.0;
 let bend=vec2<f32>(dome_noise(at/16.0),dome_noise(at/11.0+vec2<f32>(23.1)))-vec2<f32>(0.5);
 let sheet=dome_clouds(at/74.0+bend*0.07+vec2<f32>(0.13,0.41));
 let along=vec2<f32>(at.x*0.77+at.y*0.64,at.y*0.77-at.x*0.64)+bend*vec2<f32>(3.0,6.0);
 let hair=dome_clouds(along/vec2<f32>(19.0,6.1));
 let thick=smoothstep(0.42,1.0,sheet);
 return thick*thick*(0.55+0.45*hair)*0.20*smoothstep(0.08,0.40,d.y);
}
fn source_sky_at(direction:vec3<f32>,over:vec2<f32>)->vec4<f32>{
 let a=source_atmosphere;
 let d=normalize(direction);
 var seen=SkySeen(vec3<f32>(0.0),vec3<f32>(0.0),0.0);
 if d.y>0.02 {
  if a.air.y>0.005 {seen.deck=dome_deck(d,over,a.air.y);}
  if a.air.x>0.005 {
   let fair=dome_fair(d,over,a.shade.xyz);
   seen.fair=vec3<f32>(fair.x*a.air.x,fair.yz);
   if fair.x<0.98 {seen.veil=dome_veil(d,over)*a.air.x;}
  }
 }
 let u=SourceDome(a.zenith.rgb,a.horizon.rgb,a.lit.rgb,a.base.rgb,a.disc.rgb,a.glow.rgb,a.dusk.rgb,a.sun,a.shade,a.air);
 return sky_compose(direction,u,seen);
}
