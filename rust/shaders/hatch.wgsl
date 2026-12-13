// Source car.ts close-car hinges, wheel/plate markers and material parameters.
// Native ambient/sun approximation; weather, coat environment, dents and shadows
// have no live inputs here and are separate qualification gates.
struct Camera { view_projection:mat4x4<f32>, eye:vec4<f32> };
struct Hatch { model:mat4x4<f32>, paint:vec4<f32>, doors:vec4<f32>, roll:vec4<f32>, level:vec4<f32>, shift:vec4<f32> };
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<uniform> car:Hatch;
@group(1) @binding(1) var registration:texture_2d<f32>;
@group(1) @binding(2) var registration_sampler:sampler;
fn swing(p:vec2<f32>, tag:f32)->vec2<f32> {
 if(tag<.5 || tag>4.5) {return p;}
 var a=-car.doors.x;
 if(tag>=1.5){a=car.doors.y;} if(tag>=2.5){a=-car.doors.z;} if(tag>=3.5){a=car.doors.w;}
 let c=cos(a);let s=sin(a);return vec2(p.x*c+p.y*s,p.y*c-p.x*s);
}
fn roll_wheel(p:vec3<f32>,hinge:vec3<f32>)->vec3<f32> {
 var spun=p.xy;
 if(hinge.z>=-1.){spun=vec2(car.roll.x*p.x-car.roll.y*p.y,car.roll.y*p.x+car.roll.x*p.y);}
 let steer=car.roll.z-2.*floor((car.roll.z+1.)*.5);let c=sqrt(max(0.,1.-steer*steer));
 if(hinge.x>0.){return vec3(c*spun.x+steer*p.z,spun.y,-steer*spun.x+c*p.z);} return vec3(spun,p.z);
}
fn wheel_level(p:vec3<f32>)->vec3<f32> {return p+2.*cross(car.level.xyz,cross(car.level.xyz,p)+car.level.w*p);}
struct Output {
 // Keep the composed transform below intact. Vulkan reassociation can put
 // the inner door lining in front of the paint kilometres from the origin.
 @invariant @builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,
 @location(2) color:vec3<f32>,@location(3) plate:vec2<f32>,@location(4) coat:f32,@location(5) lit:f32,
};
@vertex fn vs_main(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(5) hinge:vec3<f32>,@location(6) painted:f32)->Output {
 var p=position;var n=normal;var out:Output;
 let own=f32(u32(floor(painted))%16u);let lamp=floor(own*.5+.01);
 out.color=color*mix(vec3(1.),car.paint.rgb,own-2.*lamp);out.lit=0.;
 if(lamp>.5){let flags=u32(car.paint.w);let tail=f32((flags/32u)%4u);out.lit=select(select(tail*.45,1.5,tail>1.5),f32((flags/16u)%2u),lamp<2.5);
  if((flags/u32(exp2(lamp-1.)))%2u>0u){out.lit=-1.;out.color=vec3(.05,.05,.055);}}
 let brightness=dot(color,vec3(.3,.59,.11));let glazed=brightness<.04 && color.b>color.r*1.25;
 out.coat=select(1.,mix(.08,1.,smoothstep(.035,.17,brightness)),own==0. && !glazed);out.plate=vec2(-1.);
 if(hinge.z>4.5 && hinge.z<11.5){let slot=hinge.z-5.;let digit=select(f32(u32(floor(abs(car.roll.w)/pow(10.,min(5.,6.-slot))))%10u),10.,slot==1.);
  out.plate=vec2((digit+.02+.96*hinge.x)/16.,.02+.96*hinge.y);}
 if(hinge.z<0.){
  let axle=vec3(hinge.x,-hinge.z-select(0.,2.,hinge.z< -1.),hinge.y);
  p=axle+roll_wheel(p-axle,hinge);n=roll_wheel(n,hinge);
  p.y+=sign(-hinge.x*hinge.y)*.0025*floor((car.roll.z+1.)*.5);
  if(car.roll.w<0.){let pivot=vec3(0.,.44,0.);p=pivot+wheel_level(p-pivot)+car.shift.xyz;n=wheel_level(n);}
  out.coat=mix(.045,.45,smoothstep(.045,.24,brightness));
 }
 if(hinge.z>11.5){out.coat=.065;}
 p=vec3(hinge.x+swing(p.xz-hinge.xy,hinge.z).x,p.y,hinge.y+swing(p.xz-hinge.xy,hinge.z).y);
 n=vec3(swing(n.xz,hinge.z).x,n.y,swing(n.xz,hinge.z).y);
 let world=car.model*vec4(p,1.);out.world=world.xyz;out.normal=(car.model*vec4(n,0.)).xyz;
 // Keep sub-centimetre cabin layers ordered far from the map origin. Transform
 // local positions with one composed matrix; retain world for lighting/fog.
 out.clip=(camera.view_projection*car.model)*vec4(p,1.);
 if (u32(car.paint.w)&128u)!=0u{let baked=color*mix(vec3(1.),car.paint.rgb,select(0.,1.,own==1.));let g=.02+.05*(baked.r+baked.g+baked.b)/3.;out.color=vec3(g,g,g*1.05);out.lit=-2.;out.coat=mix(.08,1.,smoothstep(.035,.17,g));if hinge.z<0.{out.coat=mix(.045,.45,smoothstep(.045,.24,g));}if hinge.z>11.5{out.coat=.065;}}return out;
}
fn light(in:Output,front:bool,plate_color:vec3<f32>,coat:f32)->vec3<f32>{
 let diffuse=in.color*plate_color;let n=normalize(select(-in.normal,in.normal,front));let sun=normalize(vec3(-.4,.8,.3));
 let eye=normalize(camera.eye.xyz-in.world);let half_vector=normalize(sun+eye);let ndl=max(dot(n,sun),0.);
 // Three bsdfs/common: normalized Blinn-Phong and optimized Schlick, .22/45.
 let dot_vh=clamp(dot(eye,half_vector),0.,1.);let fresnel=exp2((-5.55473*dot_vh-6.98316)*dot_vh);
 let f=.22*(1.-fresnel)+fresnel;
 let specular=f*coat*((45.+2.)/(8.*3.141592654))*pow(clamp(dot(n,half_vector),0.,1.),45.)*.52*ndl;
 return diffuse*(.48+.52*ndl)+vec3(specular)+diffuse*max(in.lit,0.)*1.6;
}
@fragment fn fs_opaque(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let uv=vec2(in.plate.x,1.-in.plate.y);let dx=dpdx(uv);let dy=dpdy(uv);var plate_color=vec3(1.);
 if(in.plate.x>=0.){plate_color=textureSampleGrad(registration,registration_sampler,uv,dx,dy).rgb;}
 return vec4(light(in,front,plate_color,in.coat),1.);
}
@fragment fn fs_glazing(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return vec4(light(in,front,vec3(1.),1.),select(.7,1.,in.lit< -1.5));}
