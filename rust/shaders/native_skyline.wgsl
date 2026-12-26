// Survey towers may share a tile with the end of the street. Above the
// street haze their contrast should fade with distance, even when the
// building lies beyond the road fog range in front of a distant landmark.
fn skyline_mix(rgba:vec4<f32>,world:vec3<f32>,depth:f32,flags:f32,fog:vec4<f32>,colour:vec3<f32>)->vec4<f32>{
 if(fog.z<.5){return rgba;}
 var amount=smoothstep(fog.x,fog.y,depth);
 if((u32(flags)&8u)!=0u){
  let high=smoothstep(2.,24.,world.y-camera.eye.y);
  let clear=smoothstep(250.,470.,fog.y)*(1.-light.control.z);
  let thin=1.-exp2(-.00058*max(depth,0.));
  amount=mix(amount,min(amount,thin),high*clear);
 }
 return vec4(mix(rgba.rgb,colour,amount),rgba.a);
}
