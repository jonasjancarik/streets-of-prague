struct View {matrix:mat4x4f,eye:vec4f,ground:vec4f}
@group(0) @binding(0) var<uniform> view:View;
@group(0) @binding(1) var depth:texture_depth_2d;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
 return vec4f(vec2f(f32((i<<1u)&2u),f32(i&2u))*2.-1.,0.,1.);
}
fn blocker(uv:vec2f, z:f32)->f32{
 let d=textureLoad(depth,clamp(vec2i(uv),vec2i(0),vec2i(1023,511)),0);
 return 1.-step(z,d);
}
@fragment fn fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
 let offset=(pixel.xy-vec2f(192.,128.))/vec2f(12.,24.);
 let p=view.ground.xyz+vec3f(offset.x,.025,offset.y);
 let clip=view.matrix*vec4f(p,1.);
 if clip.w<=.08 {return vec4f(0.);}
 let q=clip.xyz/clip.w;
 let weight=(1.-smoothstep(.85,1.,max(abs(q.x),abs(q.y))))*
   (1.-smoothstep(4.5,5.3,max(abs(offset.x),abs(offset.y))))*
   (1.-smoothstep(4.,6.,distance(p.xz,view.eye.xz)));
 if weight<=0. {return vec4f(0.);}
 let uv=(q.xy*vec2f(.5,-.5)+.5)*vec2f(1024.,512.);
 // Compare slightly toward the light. Widen the filter away from contact.
 let z=q.z-.0016/(clip.w*clip.w);
 let closest=textureLoad(depth,vec2i(uv),0);
 let width=clamp(1.2+max(z-closest,0.)*clip.w*130.,1.2,5.);
 var shade=0.;
 for(var y=-2;y<=2;y++){
  for(var x=-2;x<=2;x++){
   shade+=blocker(uv+vec2f(f32(x),f32(y))*.5*width,z);
  }
 }
 return vec4f(shade*(.86/25.)*weight,0.,0.,0.);
}
