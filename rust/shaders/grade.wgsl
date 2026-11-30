// Inactive current src/webgpu/grade.ts + Three187 RenderOutput/color transfer.
// Three translated portions: MIT, rust/licenses/three-LICENSE.txt.
// source_grade_rgb is linear. source_srgb_encode/source_render_output RGB is
// ALREADY sRGB-encoded: never feed that output to hardware sRGB encoding again.
fn source_grade_rgb(color:vec3<f32>,exposure:f32,shadow:vec3<f32>,light:vec3<f32>,saturation:f32,contrast:f32,look_enabled:bool)->vec3<f32>{
 let luma=vec3(.2126,.7152,.0722);let x=max(color*exposure,vec3(0.));
 let y=clamp((x*(x*2.51+vec3(.15)))/(x*(x*2.43+vec3(.59))+vec3(.14)),vec3(0.),vec3(1.));
 let keep=.9*(1.-smoothstep(.5,1.,max(y.x,max(y.y,y.z)))*.34);
 let base=clamp(mix(vec3(dot(y,luma)),y,keep),vec3(0.),vec3(1.));
 let brightness=dot(base,luma);let tinted=mix(vec3(brightness),base,saturation)*mix(shadow,light,smoothstep(.02,.6,brightness));
 let looked=clamp(mix(tinted,(tinted*tinted)*(tinted*(-2.)+vec3(3.)),contrast),vec3(0.),vec3(1.));
 return select(select(base,looked,look_enabled),color*(-exposure),exposure<0.);
}
fn source_srgb_channel(color:f32)->f32{
 return select(pow(color,.41666)*1.055-.055,color*12.92,color<=.0031308);
}
fn source_srgb_encode(color:vec3<f32>)->vec3<f32>{
 return vec3(source_srgb_channel(color.x),source_srgb_channel(color.y),source_srgb_channel(color.z));
}
fn source_render_output(color:vec4<f32>,exposure:f32,shadow:vec3<f32>,light:vec3<f32>,saturation:f32,contrast:f32,look_enabled:bool)->vec4<f32>{
 let alpha=clamp(color.a,0.,1.);
 // Source alpha0 path returns exact zero before tone mapping/color conversion.
 let straight=select(color.rgb/alpha,vec3(0.),alpha==0.);
 let graded=source_grade_rgb(straight,exposure,shadow,light,saturation,contrast,look_enabled);
 let encoded=source_srgb_encode(graded);return vec4(encoded*alpha,alpha);
}
