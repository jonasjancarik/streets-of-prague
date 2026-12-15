// Source blinkers.ts: the lit side's two amber Glow planes (GLOW 1.6m), lying
// flat in the actual body pose a little above its roof. MeshBasicMaterial:
// unlit, fog-free, transparent, depthWrite false, FrontSide on the up face.
// The literal 64x64 canvas radial gradient is evaluated procedurally.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
// model: actual body render matrix (x forward, y up, z right; Source car space).
// lamps: front/back centres of the indicated side in that space.
struct Indicators{model:mat4x4<f32>,lamps:array<vec4<f32>,2>};
@group(1) @binding(0) var<uniform> indicators:Indicators;
const GLOW:f32=1.6;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) uv:vec2<f32>,@location(1) tint:vec4<f32>};
// The native taxi uses a second binding of the same size, with a separate
// draw range. Its open 16-sided cylinder and inverted square cone share the
// unlit, double-sided, depth-tested transparent material with the glow.
fn marker_vertex(vertex_id:u32,slot:u32)->Out {
 let index=vertex_id-12u;
 let arrow=index>=96u;
 let face=select(index/6u,(index-96u)/6u,arrow);
 let step=index%6u;
 let n=select(16u,4u,arrow);
 let right=step==1u || step==2u || step==4u;
 let a=6.28318530718*f32((face+select(0u,1u,right))%n)/f32(n);
 let b=6.28318530718*f32((face+1u)%n)/f32(n);
 let base=indicators.model[slot].xyz;
 let radius=select(1.1,.9,slot==0u);
 var point=vec3(radius*sin(a),select(2.,42.,step==2u || step>=4u),radius*cos(a));
 var color=indicators.lamps[0];
 var size=.7;
 if slot!=0u {
  size=.8*indicators.model[3][slot-1u];
  let tint=select(vec3(108.,196.,255.),vec3(94.,230.,168.),slot==1u)/255.;
  color=vec4(tint,indicators.lamps[1][slot-1u]);
 }
 if arrow {
  // Source ConeGeometry rotated about X. Each face has one side and
  // one base triangle. The arrow's vertex points down at the taxi.
  let edge=vec3(size*sin(a),size,-size*cos(a));
  point=edge;
  if step==2u { point=vec3(0.,-size,0.); }
  if step==3u { point=vec3(0.,size,0.); }
  if step==4u { point=vec3(size*sin(b),size,-size*cos(b)); }
  point.y+=indicators.model[slot].w;
  color.a=.95;
 }
 return Out(camera.view_projection*vec4(base+point,1.),vec2(0.),color);
}
// Walker's overhead RingGeometry(.7,.95,32). This draw uses the
// indicator buffer on foot. Overhead sees through tree crowns. A tilted
// street lens retains the projected depth. Neither writes to depth.
fn ring_vertex(index:u32)->Out {
 let step=index%6u;
 let outer=step==1u || step==2u || step==4u;
 let right=step==2u || step>=4u;
 let centre=indicators.model[0];
 let angle=centre.w+6.28318530718*f32((index/6u+select(0u,1u,right))%32u)/32.;
 let r=select(.7,.95,outer);
 let point=centre.xyz+vec3(cos(angle)*r,0.,-sin(angle)*r);
 var clip=camera.view_projection*vec4(point,1.);
 var color=vec3(1.,.7454042,.2541521);
 if indicators.model[1].w>0. {
  color=mix(color,indicators.model[1].rgb,smoothstep(indicators.model[2].x,indicators.model[2].y,clip.w));
 }
 if indicators.model[2].z==0. && clip.z>=0. && clip.z<=clip.w {clip.z=0.;}
 return Out(clip,vec2(0.),vec4(color,-.95));
}
@vertex fn vertex(@builtin(vertex_index) v:u32,@builtin(instance_index) slot:u32)->Out{
 if v>=132u {return ring_vertex(v-132u);}
 if v>=12u {return marker_vertex(v,slot);}
 let corners=array<vec2<f32>,6>(vec2(-.5,-.5),vec2(.5,-.5),vec2(.5,.5),vec2(-.5,-.5),vec2(.5,.5),vec2(-.5,.5));
 let q=corners[v%6u];
 let centre=indicators.lamps[min(v/6u,1u)].xyz;
 // PlaneGeometry(GLOW,GLOW).rotateX(-PI/2): local (x,y) -> (x,0,-y), normal +y.
 let world=indicators.model*vec4(centre+vec3(q.x*GLOW,0.,-q.y*GLOW),1.);
 let mid=indicators.model*vec4(centre,1.);
 let up=(indicators.model*vec4(0.,1.,0.,0.)).xyz;
 var o:Out;
 // A planar quad is front-facing exactly when the eye is on its normal side.
 o.clip=select(vec4(2.,2.,2.,1.),camera.view_projection*world,dot(up,camera.eye.xyz-mid.xyz)>0.);
 o.uv=q*2.;
 o.tint=vec4(0.);
 return o;
}
fn indicator_linear(c:vec3<f32>)->vec3<f32>{return select(pow((c+vec3(.055))/1.055,vec3(2.4)),c/12.92,c<=vec3(.04045));}
@fragment fn fragment(i:Out)->@location(0) vec4<f32>{
 if i.tint.a<0. {return vec4(i.tint.rgb,-i.tint.a);}
 if i.tint.a>0. {return vec4(indicator_linear(i.tint.rgb),i.tint.a);}
 let r=length(i.uv);
 if r>=1. {discard;}
 // Canvas stops, interpolated unpremultiplied in sRGB, then the SRGBColorSpace
 // texture decode: rgba(255,240,200,1) .25 rgba(255,176,0,.95)
 // .6 rgba(255,140,0,.35) 1 rgba(255,140,0,0).
 let s0=vec4(1.,240./255.,200./255.,1.);let s1=vec4(1.,176./255.,0.,.95);
 let s2=vec4(1.,140./255.,0.,.35);let s3=vec4(1.,140./255.,0.,0.);
 var c=mix(s2,s3,(r-.6)/.4);
 if r<.25 {c=mix(s0,s1,r/.25);} else if r<.6 {c=mix(s1,s2,(r-.25)/.35);}
 return vec4(indicator_linear(c.rgb),c.a);
}
