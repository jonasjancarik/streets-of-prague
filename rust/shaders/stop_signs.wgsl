// Actual StopSign families: Standard case, Lambert printed/pole, Basic labels.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Pose {world:vec4<f32>,relative:vec4<f32>,rotation:vec2<f32>,printed:u32,label:u32};
struct DrawData {projection:mat4x4<f32>,poses:array<Pose,8>};
@group(1) @binding(0) var<storage,read> draw_data:DrawData;
@group(2) @binding(0) var prints:texture_2d_array<f32>;
@group(2) @binding(1) var names:texture_2d_array<f32>;
@group(2) @binding(2) var icon:texture_2d_array<f32>;
@group(2) @binding(3) var canvas_sampler:sampler;
struct Material {control:vec4<f32>,padding:vec4<f32>};
@group(2) @binding(4) var<uniform> material:Material;
struct Output {
 @builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) color:vec3<f32>,
 @location(2) world:vec3<f32>,@location(3) uv:vec2<f32>,@location(4) @interpolate(flat) layers:vec2<u32>,
 @location(5) local_y:f32,@location(6) depth:f32,
};
fn turn(p:vec3<f32>,cs:vec2<f32>)->vec3<f32>{return vec3(cs.x*p.x+cs.y*p.z,p.y,-cs.y*p.x+cs.x*p.z);}
fn rotate_case(v:vec3<f32>,q:vec4<f32>)->vec3<f32>{
 let twice=2.*cross(q.xyz,v);return v+q.w*twice+cross(q.xyz,twice);
}
@vertex fn vs_stop(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) uv:vec2<f32>,@location(4) role:u32,@builtin(instance_index) index:u32)->Output{
 let pose=draw_data.poses[index];var cs=pose.rotation;
 // The common case and pole use the original StopSign geometry. Only
 // the overhead tram symbol is north-up. Labels still follow the track.
 let tram=(u32(pose.relative.w)&1u)!=0u;
 var vertex=position;
 if(tram && role==3u){cs=vec2(1.,0.);vertex=vec3(position.x*(2.2/1.9),position.y,position.z*(2.2/1.9));}
 if(tram && role==4u){vertex=vec3(position.x*(1.8/1.6),2.35+(position.y-2.35)*(.34/.30),position.z);}
 if(role<2u){cs=vec2(-cs.y,cs.x);}else if(role==2u){cs=vec2(1.,0.);}
 var local=turn(vertex,cs);var n=turn(normal,cs);var origin=pose.world.xyz;
 if(pose.relative.w>=2.){
  local=rotate_case(local,pose.world);n=rotate_case(n,pose.world);
  origin=camera.eye.xyz+pose.relative.xyz;
 }
 var out:Output;out.clip=draw_data.projection*vec4(local+pose.relative.xyz,1.);
 out.normal=n;out.color=color;out.world=local+origin;out.uv=uv;
 out.layers=vec2(select(pose.printed,u32(tram),role==3u),pose.label);out.local_y=position.y;out.depth=out.clip.w;return out;
}
// Current Native Standard closure, shared arithmetic with the admitted avatar.
// Frame is authored BoxGeometry: every face has constant geometry normal, so
// Three's geometry-roughness derivative contributes zero (CPU source proof).
fn ggx_brdf(f0:vec3<f32>,rough:f32,n:vec3<f32>,eye:vec3<f32>,sun:vec3<f32>)->vec3<f32>{
 let half_vector=normalize(sun+eye);let nl=clamp(dot(n,sun),0.,1.);let nv=clamp(dot(n,eye),0.,1.);let nh=clamp(dot(n,half_vector),0.,1.);let vh=clamp(dot(eye,half_vector),0.,1.);
 let r=max(rough,.045);let alpha=r*r;let a2=alpha*alpha;let denom=1.-nh*nh*(1.-a2);let d=(a2/(denom*denom))*(1./3.141592654);
 let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);let visibility=.5/max(gv+gl,1e-6);
 let fresnel=exp2((-5.55473*vh-6.98316)*vh);let f=f0*(1.-fresnel)+vec3(fresnel);return (f*visibility)*d;
}
fn stop_lambert(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>)->vec3<f32>{LAMBERT_BODY}
fn stop_standard(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>)->vec3<f32>{STANDARD_BODY}
fn stop_fog(c:vec4<f32>,depth:f32)->vec4<f32>{FOG_BODY}
// Actual webgpu/wear.ts/common.hash12, POLE_WEAR only. Source frame has no wear.
fn wear_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn wear_noise(p:vec2<f32>)->f32{let i=floor(p);let t=p-i;let u=t*t*(t*(-2.)+vec2(3.));return mix(mix(wear_hash(i),wear_hash(i+vec2(1.,0.)),u.x),mix(wear_hash(i+vec2(0.,1.)),wear_hash(i+vec2(1.)),u.x),u.y);}
fn pole_wear(c0:vec3<f32>,p:vec3<f32>,h:f32)->vec3<f32>{
 let across=cross(dpdx(p),dpdy(p));let size=length(across);let face=select(normalize(camera.eye.xyz-p),across/size,size>1e-18);let n=face*select(1.,-1.,dot(face,camera.eye.xyz-p)<0.);
 let fine=1.-smoothstep(.04,.25,length(fwidth(p)));let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);
 let m=wear_noise(q*1.6+vec2(3.1))*.65+mix(.5,wear_noise(q*4.3+vec2(7.7)),fine)*.35;
 var c=c0*((m-.5)*.4+1.);let s=wear_noise(vec2(along*9.,p.y*.7+along*.3));
 c=mix(c,vec3(.1,.095,.085),.36*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(m+.5));
 let edge=(wear_noise(vec2(along*3.5,1.7))-.5)*.48;
 let g=(1.-smoothstep(0.,.8,h-edge))*(1.-smoothstep(.6,.95,n.y)*.7);
 c=mix(c,vec3(.15,.125,.09),g*.7225*(m*.6+.7));
 // Source POLE_WEAR dust=0; dust octave contributes exactly zero.
 return mix(c0,c,material.control.z);
}
@fragment fn fs_frame(in:Output)->@location(0) vec4<f32>{return stop_fog(vec4(stop_standard(in.color,normalize(in.normal),in.world),1.),in.depth);}
@fragment fn fs_print(in:Output)->@location(0) vec4<f32>{let c=textureSample(prints,canvas_sampler,in.uv,in.layers.x).rgb;return stop_fog(vec4(stop_lambert(c,normalize(in.normal),in.world),1.),in.depth);}
@fragment fn fs_pole(in:Output)->@location(0) vec4<f32>{let c=pole_wear(in.color,in.world,in.local_y);return stop_fog(vec4(stop_lambert(c,normalize(in.normal),in.world),1.),in.depth);}
@fragment fn fs_name(in:Output)->@location(0) vec4<f32>{return stop_fog(textureSample(names,canvas_sampler,in.uv,in.layers.y),in.depth);}
@fragment fn fs_icon(in:Output)->@location(0) vec4<f32>{return stop_fog(textureSample(icon,canvas_sampler,in.uv,in.layers.x),in.depth);}
