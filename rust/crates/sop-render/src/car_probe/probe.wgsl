// BEGIN_NATIVE_CAR_PROBE
struct CarProbe {at:vec4<f32>,fade:vec4<f32>,layers:vec4<u32>};
@group(2) @binding(11) var<uniform> car_probe:CarProbe;
@group(2) @binding(12) var car_probe_cubes:texture_cube_array<f32>;
@group(2) @binding(13) var car_probe_sampler:sampler;
fn source_probe_sample(direction:vec3<f32>,layer:u32)->vec4<f32>{
 // Pinned Three CubeTextureNode's WebGPU render-target direction convention.
 // Source targets have exactly one mip. Explicit LOD0 is the same linear cube
 // read without introducing derivative requirements in a material branch.
 return textureSampleLevel(car_probe_cubes,car_probe_sampler,vec3(-direction.x,direction.yz),i32(layer),0.);
}
fn source_car_probe(base:vec3<f32>,r:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 if car_probe.at.w<.5{return base;}
 let weight=1.-smoothstep(car_probe.fade.w,car_probe.fade.z,distance(world.xz,car_probe.at.xz));
 // Outside the Source fade, only the street strip contributes.
 if weight==0.{return base;}
 // Source webgpu/vehicles.ts: four samples blur paint's street reflection.
 let side=normalize(cross(r,vec3(.31,.9,.3)))*.045;
 let up=normalize(cross(r,side))*.045;
 let offsets=array<vec3<f32>,4>(side+up*.4,-side-up*.4,up-side*.4,-up+side*.4);
 var sample=vec4(0.);
 for(var i=0u;i<4u;i++){
  sample+=mix(source_probe_sample(r+offsets[i],car_probe.layers.y),source_probe_sample(r+offsets[i],car_probe.layers.x),car_probe.fade.x)*.25;
 }
 return mix(base,sample.rgb*car_probe.fade.y,sample.a*weight);
}
// END_NATIVE_CAR_PROBE
