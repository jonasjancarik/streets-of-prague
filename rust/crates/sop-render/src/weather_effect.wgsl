// The non-additive WebGPU glows in src/webgpu/glows.ts mix their
// display colour with the current fog input *before* unmap(). The two
// materials share the default src/webgpu/grade.ts inverse, including
// the exposure-only branch. Alpha stays in coverage space.
fn weather_effect_rgba(colour:vec3<f32>,alpha:f32,depth:f32,exposure:f32)->vec4<f32>{
 let fogged=source_apply_fog(vec4(colour,alpha),depth);
 let d=clamp(fogged.rgb,vec3(0.),vec3(1.));
 let seen=select(pow((d+.055)/1.055,vec3(2.4)),d/12.92,d<=vec3(.04045));
 if exposure<0.{return vec4(seen/max(-exposure,.001),alpha);}
 let l=dot(seen,vec3(.2126,.7152,.0722));
 let y=clamp((seen-l)/.9+l,vec3(0.),vec3(.999));
 let a=2.51-2.43*y;
 let b=.15-.59*y;
 let linear=(-b+sqrt(b*b+4.*a*.14*y))/(2.*a);
 return vec4(linear/max(exposure,.001),alpha);
}
