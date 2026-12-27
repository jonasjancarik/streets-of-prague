// Light that spills round lamps and bright windows: what is brighter than the
// picture can show, taken at a quarter of its size and spread at a sixteenth.
struct Seam {undo:mat4x4f,eye:vec4f,grade:vec4f}
@group(0) @binding(0) var<uniform> seam:Seam;
@group(0) @binding(1) var from_:texture_2d<f32>;
@group(0) @binding(2) var smooth_:sampler;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
 return vec4f(f32(i&1u)*4.-1.,f32(i>>1u)*4.-1.,0.,1.);
}
fn taps(at:vec2f,wide:f32)->array<vec3f,4>{
 let px=1./vec2f(textureDimensions(from_));
 let uv=at*4.*px;
 return array<vec3f,4>(
  textureSampleLevel(from_,smooth_,uv+vec2f(-wide,-wide)*px,0.).rgb,textureSampleLevel(from_,smooth_,uv+vec2f(wide,-wide)*px,0.).rgb,
  textureSampleLevel(from_,smooth_,uv+vec2f(-wide,wide)*px,0.).rgb,textureSampleLevel(from_,smooth_,uv+vec2f(wide,wide)*px,0.).rgb);
}
@fragment fn fs_bright(@builtin(position) at:vec4f)->@location(0) vec4f{
 var c=taps(at.xy,1.);
 var sum=vec3f(0.);var all=0.;
 for(var i=0u;i<4u;i++){
  let l=dot(c[i],vec3f(0.2126,0.7152,0.0722))*seam.grade.x;
  // Single glints must not flicker.
  let w=1./(1.+l);
  sum+=min(c[i],vec3f(60.))*smoothstep(0.75,1.7,l)*w;all+=w;
 }
 return vec4f(sum/all,1.);
}
@fragment fn fs_down(@builtin(position) at:vec4f)->@location(0) vec4f{
 var c=taps(at.xy,1.);var d=taps(at.xy,3.);
 return vec4f((c[0]+c[1]+c[2]+c[3])*0.16+(d[0]+d[1]+d[2]+d[3])*0.09,1.);
}
@fragment fn fs_wide(@builtin(position) at:vec4f)->@location(0) vec4f{
 let px=1./vec2f(textureDimensions(from_));
 var sum=vec3f(0.);var all=0.;
 for(var y=-3;y<=3;y++){for(var x=-3;x<=3;x++){
  let o=vec2f(f32(x),f32(y))*1.7;
  let w=exp(-dot(o,o)/13.);
  sum+=textureSampleLevel(from_,smooth_,(at.xy+o)*px,0.).rgb*w;all+=w;
 }}
 return vec4f(sum/all,1.);
}
