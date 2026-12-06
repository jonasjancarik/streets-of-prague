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
struct Out{@builtin(position) clip:vec4<f32>,@location(0) uv:vec2<f32>};
@vertex fn vertex(@builtin(vertex_index) v:u32)->Out{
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
 return o;
}
fn indicator_linear(c:vec3<f32>)->vec3<f32>{return select(pow((c+vec3(.055))/1.055,vec3(2.4)),c/12.92,c<=vec3(.04045));}
@fragment fn fragment(i:Out)->@location(0) vec4<f32>{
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
