// Source survey photographs: Basic/no fog, ordered alpha then additive light.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame{model:mat4x4<f32>,tint:vec4<f32>,day:array<vec4<f32>,2>,lights:array<vec4<f32>,2>,
 tower:mat4x4<f32>,haze:vec4<f32>,sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,
 laser:vec4<f32>,power:vec4<f32>,cloud:vec4<f32>,lamps:array<vec4<f32>,18>};
@group(1) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(1) var photograph:texture_2d<f32>;
@group(1) @binding(2) var picture_sampler:sampler;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) uv:vec2<f32>,@location(1) @interpolate(flat) view:u32};
// Bake cameras in metres, in the same order as the eight views in
// pipeline/castle_horizon_bake.py. A long lens magnifies depth jumps
// between adjacent rooflines. Reduce the relief along the original rays
// so the photograph stays registered when seen from its survey position.
const SURVEY_EYE = array<vec3<f32>, 8>(
    vec3(0.00, 78.00, -1500.00),
    vec3(968.74, 56.00, -968.74),
    vec3(1130.00, 27.00, -0.00),
    vec3(693.82, 19.50, 460.98),
    vec3(351.99, 24.00, 1313.66),
    vec3(-774.33, 66.00, 1105.86),
    vec3(-1295.05, 89.00, 113.30),
    vec3(-1004.09, 91.00, -1004.09)
);
@vertex fn vs_main(@location(0) q:vec4<i32>,@location(1) uv:vec2<f32>,@location(2) view:u32)->Out{
 var p = vec3<f32>(q.xyz);
 if frame.tint.w > 0. {
  // The mesh stores five-centimetre coordinates. All views aim at 71 m.
  let eye = 20. * SURVEY_EYE[view];
  let centre = vec3(0., 1420., 0.) - eye;
  let ray = p - eye;
  let scale = dot(centre, centre) / max(1., dot(ray, centre));
  p += ray * ((scale - 1.) * frame.tint.w);
 }
 var o:Out;
 o.clip=camera.view_projection*frame.model*vec4(p,1.);
 o.uv=uv;
 o.view=view;
 return o;
}
@fragment fn fs_day(i:Out)->@location(0) vec4<f32>{let rgba=textureSample(photograph,picture_sampler,i.uv);return vec4(rgba.rgb*frame.tint.rgb,rgba.a*frame.day[i.view/4u][i.view%4u]);}
@fragment fn fs_lights(i:Out)->@location(0) vec4<f32>{let rgba=textureSample(photograph,picture_sampler,i.uv);return vec4(rgba.rgb,rgba.a*frame.lights[i.view/4u][i.view%4u]);}

struct TowerOut{
 @builtin(position) clip:vec4<f32>,
 @location(0) uv:vec2<f32>,
 @location(1) value:vec3<f32>
};
@vertex fn vs_tower(@location(0) p:vec4<f32>,@location(1) n:vec4<f32>,@location(2) uv:vec2<f32>,@builtin(instance_index) light:u32)->TowerOut{
 var o:TowerOut;
 let pos=p.xyz*240.;
 o.clip=camera.view_projection*frame.tower*vec4(pos*select(1.,1.003,light!=0u),1.);
 let normal=normalize((frame.tower*vec4(n.xyz,0.)).xyz);
 let hemi=mix(frame.ground.rgb,frame.sky.rgb,normal.y*0.5+0.5);
 let sun=frame.radiance.rgb*max(0.,dot(normal,frame.sun.xyz));
 o.value=(hemi+sun)/3.14159265;
 o.uv=uv;
 if light!=0u{
  let facing=max(0.,dot(n.xz,vec2(-.6,.8))/max(length(n.xz),.00001));
  let catches=(1.-max(0.,n.y))*(.62+.38*facing);
  o.uv=vec2((.5+6.5*(1.-catches))/8.,1.-pos.y/222.);
  o.value=vec3(frame.power.x);
 }
 return o;
}
@fragment fn fs_tower(i:TowerOut)->@location(0) vec4<f32>{
 let albedo=textureSample(photograph,picture_sampler,i.uv).rgb;
 return vec4(mix(i.value*albedo,frame.haze.xyz,frame.haze.w),1.);
}
@fragment fn fs_glow(i:TowerOut)->@location(0) vec4<f32>{
 return textureSample(photograph,picture_sampler,i.uv)*vec4(i.value,1.);
}
@vertex fn vs_glow(@builtin(vertex_index) v:u32,@builtin(instance_index) id:u32)->TowerOut{
 var o:TowerOut;
 let q=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.))[v];
 o.uv=vec2(.5)+vec2(.5,-.5)*q;
 var pos=frame.laser.xyz;
 let blue=vec3(.068478,.046665,1.);
 if id<18u {
  let lamp=frame.lamps[id];
  pos=(frame.tower*vec4(lamp.xyz,1.)).xyz;
  let m=camera.view_projection;
  let right=normalize(vec3(m[0].x,m[1].x,m[2].x));
  let up=normalize(vec3(m[0].y,m[1].y,m[2].y));
  pos+=(right*q.x+up*q.y)*(.5*lamp.w);
  o.value=select(vec3(1.,.023153,.01033),vec3(1.,.887923,.745404),id==17u)*frame.power.x;
 }else if id==18u{
  let d=camera.eye.xz-pos.xz;
  let a=atan2(d.x,d.y);
  pos+=vec3(cos(a)*q.x*frame.power.y*.5,(1.+q.y)*.5*frame.laser.w,-sin(a)*q.x*frame.power.y*.5);
  o.value=blue*frame.power.z;
 }else{
  let a=select(frame.cloud.y,1.7-frame.cloud.y,id==20u);
  let r=frame.power.w*select(1.,1.35,id==20u);
  pos+=vec3((q.x*cos(a)-q.y*sin(a))*r,frame.laser.w-select(6.,16.,id==20u),(-q.x*sin(a)-q.y*cos(a))*r);
  o.value=blue*frame.cloud.x*select(.8,.55,id==20u);
 }
 o.clip=camera.view_projection*vec4(pos,1.);
 return o;
}
