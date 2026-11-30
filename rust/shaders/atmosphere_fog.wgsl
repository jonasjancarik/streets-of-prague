// Three187 Fog.js rangeFogFactor/fog, MIT rust/licenses/three-LICENSE.txt.
// Depth is -positionView.z, not radial distance or exponential height density.
fn atmosphere_fog_factor(depth:f32,near:f32,far:f32,enabled:bool)->f32{
 // Equal-edge source no-fog sentinel: choose a safe UNUSED edge before selecting0.
 // This is admitted only while the camera-visible depth is below100000.
 let safe_far=select(near+1.,far,enabled);return select(0.,smoothstep(near,safe_far,depth),enabled);
}
fn atmosphere_fog(rgba:vec4<f32>,color:vec3<f32>,factor:f32)->vec4<f32>{return vec4(mix(rgba.rgb,color,factor),rgba.a);}
