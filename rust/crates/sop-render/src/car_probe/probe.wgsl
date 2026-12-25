// BEGIN_NATIVE_CAR_PROBE
struct ProbeStreet {left:vec4<f32>,right:vec4<f32>,limits:vec4<f32>};
struct CarProbe {
 at:vec4<f32>,fade:vec4<f32>,layers:vec4<u32>,previous:vec4<f32>,
 street:ProbeStreet,prior_street:ProbeStreet,
};
@group(2) @binding(11) var<uniform> car_probe:CarProbe;
@group(2) @binding(12) var car_probe_cubes:texture_cube_array<f32>;
@group(2) @binding(13) var car_probe_sampler:sampler;
fn source_probe_sample(direction:vec3<f32>,layer:u32)->vec4<f32>{
 // Pinned Three CubeTextureNode's WebGPU render-target direction convention.
 // Source targets have exactly one mip. Explicit LOD0 is the same linear cube
 // read without introducing derivative requirements in a material branch.
 return textureSampleLevel(car_probe_cubes,car_probe_sampler,vec3(-direction.x,direction.yz),i32(layer),0.);
}
// Local cubemap projection, using finite façade planes in place of a closed
// box. A ray through the open end of a street should still reflect the sky.
fn probe_direction(r:vec3<f32>,offset:vec3<f32>,street:ProbeStreet)->vec3<f32>{
 let wall_b=dot(r.xz,street.right.xy)<dot(r.xz,street.left.xy);
 let plane=select(street.left,street.right,wall_b);
 let span=select(street.limits.xy,street.limits.zw,wall_b);
 let toward=-dot(r.xz,plane.xy);
 let separation=plane.z+dot(plane.xy,offset.xz);
 if toward<=.04 || separation<=0. {return r;}
 let t=separation/toward;
 let hit=offset+t*r;
 let along=dot(hit.xz,vec2(-plane.y,plane.x));
 let past=max(span.x-along,along-span.y);
 let on_wall=(1.-smoothstep(.0,4.,past))*(1.-smoothstep(plane.w-.8,plane.w+.5,hit.y))
             *smoothstep(-2.5,-1.7,hit.y);
 let fade=on_wall*smoothstep(.04,.25,toward)*smoothstep(0.,1.,separation)
          *(1.-smoothstep(18.,34.,length(offset)))*(1.-smoothstep(24.,45.,t));
 let direction=hit*inverseSqrt(max(.0001,dot(hit,hit)));
 // At the transition keep very oblique reflections from flipping sides.
 let corrected=mix(r,direction,fade*smoothstep(-.25,.25,dot(r,direction)));
 return normalize(corrected);
}
fn source_car_probe(base:vec3<f32>,r:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 if car_probe.at.w<.5{return base;}
 let weight=1.-smoothstep(car_probe.fade.w,car_probe.fade.z,distance(world.xz,car_probe.at.xz));
 // Outside the Source fade, only the street strip contributes.
 if weight==0.{return base;}
 // Source webgpu/vehicles.ts: four samples blur paint's street reflection.
 var recent=r;
 var prior=r;
 var spread=.045;
 if car_probe.layers.z!=0u {
  recent=probe_direction(r,world-car_probe.at.xyz,car_probe.street);
  prior=probe_direction(r,world-car_probe.previous.xyz,car_probe.prior_street);
  // Smooth glass keeps thin details. Dry, dirty lacquer spreads highlights.
  let wet=clamp(car_environment.control.z,0.,1.);
  spread=select(mix(.032,.016,wet),.009,car_glazed())+.04*clamp(car_soil,0.,1.);
 }
 var tangent=cross(r,vec3(.31,.9,.3));
 if dot(tangent,tangent)<.00001 {tangent=cross(r,vec3(1.,0.,0.));}
 let side=normalize(tangent)*spread;
 let up=normalize(cross(r,side))*spread;
 let offsets=array<vec3<f32>,4>(side+up*.4,-side-up*.4,up-side*.4,-up+side*.4);
 var sample=vec4(0.);
 for(var i=0u;i<4u;i++){
  sample+=mix(source_probe_sample(prior+offsets[i],car_probe.layers.y),source_probe_sample(recent+offsets[i],car_probe.layers.x),car_probe.fade.x)*.25;
 }
 if car_probe.layers.z!=0u {
  // Captures clear to transparent. Coverage is already in the filtered
  // colour at a roof edge. Applying it a second time makes a dark line.
  let local=sample.rgb*car_probe.fade.y+probe_lamps(r,world,spread);
  return base*(1.-sample.a*weight)+local*weight;
 }
 return mix(base,sample.rgb*car_probe.fade.y,sample.a*weight);
}
// END_NATIVE_CAR_PROBE
