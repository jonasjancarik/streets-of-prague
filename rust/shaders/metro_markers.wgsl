// Source Metro: Standard casing, Lambert base+emission, worn pole, Basic M icon.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Pose {world:vec4<f32>,relative:vec4<f32>,rotation:vec2<f32>,printed:u32,icon:u32};
struct DrawData {projection:mat4x4<f32>,view:mat4x4<f32>,poses:array<Pose,128>};
@group(1) @binding(0) var<storage,read> draw_data:DrawData;
@group(2) @binding(0) var prints:texture_2d_array<f32>;
@group(2) @binding(1) var emission:texture_2d_array<f32>;
@group(2) @binding(2) var icon:texture_2d_array<f32>;
@group(2) @binding(3) var canvas_sampler:sampler;
struct Material {control:vec4<f32>,padding:vec4<f32>};
@group(2) @binding(4) var<uniform> material:Material;
@group(2) @binding(5) var icon_sampler:sampler;
struct Output {
 @builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) color:vec3<f32>,
 @location(2) world:vec3<f32>,@location(3) uv:vec2<f32>,@location(4) @interpolate(flat) layers:vec2<u32>,
 @location(5) shaft:vec2<f32>,@location(6) depth:f32,@location(7) view_normal:vec3<f32>,
};
fn turn(p:vec3<f32>,cs:vec2<f32>)->vec3<f32>{return vec3(cs.x*p.x+cs.y*p.z,p.y,-cs.y*p.x+cs.x*p.z);}
@vertex fn vs_stop(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) uv:vec2<f32>,@location(4) role:u32,@builtin(instance_index) index:u32)->Output{
 let pose=draw_data.poses[index];var cs=pose.rotation;
 // Source overview group is north-aligned; only MetroStreetMarker rotates.
 if(role>=2u){cs=vec2(1.,0.);}
 let local=turn(position,cs);var out:Output;out.clip=draw_data.projection*vec4(local+pose.relative.xyz,1.);
 out.normal=turn(normal,cs);out.view_normal=(draw_data.view*vec4(out.normal,0.)).xyz;out.color=color;out.world=local+pose.world.xyz;out.uv=uv;
 out.layers=vec2(pose.printed,pose.icon);out.shaft=vec2(position.y,pose.relative.w);out.depth=out.clip.w;return out;
}
// Current Native Standard closure, shared arithmetic with the admitted avatar.
// Source smooth CylinderGeometry needs its actual view-normal derivatives.
fn ggx_brdf(f0:vec3<f32>,rough:f32,n:vec3<f32>,eye:vec3<f32>,sun:vec3<f32>)->vec3<f32>{
 let half_vector=normalize(sun+eye);let nl=clamp(dot(n,sun),0.,1.);let nv=clamp(dot(n,eye),0.,1.);let nh=clamp(dot(n,half_vector),0.,1.);let vh=clamp(dot(eye,half_vector),0.,1.);
 let r=max(rough,.045);let alpha=r*r;let a2=alpha*alpha;let denom=1.-nh*nh*(1.-a2);let d=(a2/(denom*denom))*(1./3.141592654);
 let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);let visibility=.5/max(gv+gl,1e-6);
 let fresnel=exp2((-5.55473*vh-6.98316)*vh);let f=f0*(1.-fresnel)+vec3(fresnel);return (f*visibility)*d;
}
fn stop_lambert(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>)->vec3<f32>{LAMBERT_BODY}
fn stop_standard(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>,view_normal:vec3<f32>)->vec3<f32>{STANDARD_BODY}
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
// Dither the street shaft below the printed name. The overhead post and
// translucent M have their own cutaway at the same entrance.
fn shaft_cutaway(in:Output) {
 let fade=in.shaft.y*(1.-smoothstep(1.86,2.06,in.shaft.x));
 if(fade>0. && fract(52.9829189*fract(dot(floor(in.clip.xy),vec2(.06711056,.00583715))))<fade){discard;}
}
@fragment fn fs_frame(in:Output)->@location(0) vec4<f32>{shaft_cutaway(in);return stop_fog(vec4(stop_standard(in.color,normalize(in.normal),in.world,normalize(in.view_normal)),1.),in.depth);}
@fragment fn fs_print(in:Output)->@location(0) vec4<f32>{shaft_cutaway(in);let c=textureSample(prints,canvas_sampler,in.uv,in.layers.x).rgb;return stop_fog(vec4(stop_lambert(c,normalize(in.normal),in.world)+textureSample(emission,canvas_sampler,in.uv,in.layers.x).rgb*material.control.w,1.),in.depth);}
@fragment fn fs_pole(in:Output)->@location(0) vec4<f32>{
 var post=in;post.shaft.x=0.;shaft_cutaway(post);let c=pole_wear(in.color,in.world,in.shaft.x);return stop_fog(vec4(stop_lambert(c,normalize(in.normal),in.world),1.),in.depth);}
@fragment fn fs_icon(in:Output)->@location(0) vec4<f32>{
 let c=stop_fog(textureSample(icon,icon_sampler,in.uv,in.layers.y),in.depth);
 return vec4(c.rgb,c.a*(1.-.82*in.shaft.y));
}
