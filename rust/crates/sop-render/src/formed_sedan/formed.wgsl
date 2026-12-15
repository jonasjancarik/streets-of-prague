// Source car.ts + webgpu/vehicles.ts coachwork/coachglass material semantics.
// NativeSunHemi: actual shared sun/hemi/cloud/fog, and the Source car
// environment atlas (car.ts carCoat: coachPaint x finish, coachGlass x 1).
// No probe (High). Actual shared local lamp lookup; HDR, no OETF.
// Three187 GGX/clearcoat portions MIT: rust/licenses/three-LICENSE.txt.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
struct Pose {model:mat4x4<f32>,paint:vec4<f32>,doors:vec4<f32>,roll:vec4<f32>,level:vec4<f32>,shift:vec4<f32>,controls:vec4<f32>,blows:DentRows};
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<storage,read> cars:array<Pose>;
@group(1) @binding(1) var<uniform> weather:vec4<f32>;
@group(2) @binding(0) var registration:texture_2d<f32>;
@group(2) @binding(1) var registration_sampler:sampler;
@group(2) @binding(2) var instruments:texture_2d<f32>;
@group(2) @binding(3) var instruments_sampler:sampler;
@group(2) @binding(4) var upholstery:texture_2d<f32>;
@group(2) @binding(5) var upholstery_sampler:sampler;
struct SharedLight {sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,sky_ref:vec4<f32>,street_ref:vec4<f32>,cloud:vec4<f32>,control:vec4<f32>};
@group(3) @binding(0) var<uniform> light:SharedLight;
@group(3) @binding(1) var dfg:texture_2d<f32>;
@group(3) @binding(2) var dfg_sampler:sampler;
@group(3) @binding(3) var clouds:texture_2d<f32>;
@group(3) @binding(4) var cloud_sampler:sampler;
fn cloud_at(world:vec3<f32>)->f32{return base_cloud_lit(textureSampleLevel(clouds,cloud_sampler,base_cloud_uv(world.xz,light.cloud.xy,light.cloud.w),0.).r,light.cloud.z);}
fn swing(p:vec2<f32>,tag:f32,doors:vec4<f32>)->vec2<f32>{
 if(tag<.5||tag>4.5){return p;}var a=-doors.x;
 if(tag>=1.5){a=doors.y;}if(tag>=2.5){a=-doors.z;}if(tag>=3.5){a=doors.w;}
 let c=cos(a);let s=sin(a);return vec2(p.x*c+p.y*s,p.y*c-p.x*s);
}
fn wheel(p:vec3<f32>,h:vec3<f32>,roll:vec4<f32>)->vec3<f32>{
 let phase=normalize(roll.xy);var xy=p.xy;
 if(h.z>=-1.){xy=vec2(phase.x*p.x-phase.y*p.y,phase.y*p.x+phase.x*p.y);}
 let steer=roll.z-2.*floor((roll.z+1.)*.5);let c=sqrt(max(0.,1.-steer*steer));
 if(h.x>0.){return vec3(c*xy.x+steer*p.z,xy.y,c*p.z-steer*xy.x);}return vec3(xy,p.z);
}
fn level(p:vec3<f32>,q:vec4<f32>)->vec3<f32>{return p+2.*cross(q.xyz,cross(q.xyz,p)+q.w*p);}
fn view_normal(n:vec3<f32>)->vec3<f32>{
 let x=normalize(vec3(camera.view_projection[0][0],camera.view_projection[1][0],camera.view_projection[2][0]));
 let y=normalize(vec3(camera.view_projection[0][1],camera.view_projection[1][1],camera.view_projection[2][1]));
 return vec3(dot(x,n),dot(y,n),dot(normalize(cross(x,y)),n));
}
struct Out{
 @builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,
 @location(2) color:vec3<f32>,@location(3) plate:vec2<f32>,@location(4) surface:vec4<f32>, // lit, finish, engine, local_y; same smooth interpolation
 @location(6) dial:vec3<f32>,@location(7) impact:vec4<f32>,
 @location(9) geometry_normal:vec3<f32>,@location(10) @interpolate(flat) glass_hidden:u32,@location(11) depth:f32,
 @location(12) coat:f32,@location(13) @interpolate(flat) car_area:u32,@location(14) wear_local:vec3<f32>,@location(15) wear_original:vec3<f32>,
};
@vertex fn vs_main(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(5) hinge:vec3<f32>,@location(6) painted:f32,@builtin(instance_index) index:u32)->Out{
 let car=cars[index];var o:Out;var p=position;var n=normal;
 if hinge.z>=0. {n=dent_normal(p,n,index);p+=dent_move(p,index);}
 o.impact=impact_vertex(position,normal,color,painted,p-position,true,index);
 let own=f32(u32(floor(painted))%16u);let lamp=floor(own*.5+.01);
 o.color=color*mix(vec3(1.),car.paint.rgb,own-2.*lamp);o.surface.x=0.;
 if(lamp>.5){let flags=u32(car.paint.w);let tail=f32((flags/32u)%4u);o.surface.x=select(select(tail*.45,1.5,tail>1.5),f32((flags/16u)%2u),lamp<2.5);if((flags/u32(exp2(lamp-1.)))%2u>0u){o.surface.x=-1.;}}
 let brightness=dot(color,vec3(.3,.59,.11));o.glass_hidden=u32(car.controls.w);
 // car.ts vWheelCoat (trim, wheels, hinge 12+) and the kind of area (paint.w).
 let glazed=brightness<.04&&color.b>color.r*1.25;o.coat=select(1.,mix(.08,1.,smoothstep(.035,.17,brightness)),own==0.&&!glazed);
 if(hinge.z<0.){o.coat=mix(.045,.45,smoothstep(.045,.24,brightness));}if(hinge.z>11.5){o.coat=.065;}
 o.car_area=(u32(car.paint.w)/256u)%8u;
 o.surface.y=round(fract(painted)*16.);o.plate=vec2(-1.);o.dial=hinge;o.surface.z=length(car.roll.xy*select(1.,car.controls.y,car.controls.x>.5));o.surface.w=position.y;
 if(hinge.z>4.5&&hinge.z<11.5){let slot=hinge.z-5.;let digit=select(f32(u32(floor(abs(car.roll.w)/pow(10.,clamp(6.-slot,0.,5.))))%10u),10.,slot==1.);o.plate=vec2((digit+.02+.96*hinge.x)/16.,.02+.96*hinge.y);}
 if(hinge.z<0.){
  o.surface.y=select(4.,2.,brightness>.068);
  let axle=vec3(hinge.x,-hinge.z-select(0.,2.,hinge.z< -1.),hinge.y);
  n=dent_normal(axle,n,index);p=axle+dent_wheel(axle,index)+wheel(p-axle,hinge,car.roll);n=wheel(n,hinge,car.roll);
  if(hinge.z> -1.){p.y=max(0.,p.y-(1.-smoothstep(0.,.045,p.y))*.010);}
  p.y+=sign(-hinge.x*hinge.y)*.0025*floor((car.roll.z+1.)*.5);
  if(car.roll.w<0.){let pivot=vec3(0.,.44,0.);p=pivot+level(p-pivot,car.level)+car.shift.xyz;n=level(n,car.level);}
 }
 let moved=swing(p.xz-hinge.xy,hinge.z,car.doors)+hinge.xy;p=vec3(moved.x,p.y,moved.y);
 let rotated=swing(n.xz,hinge.z,car.doors);n=vec3(rotated.x,n.y,rotated.y);
 let world=car.model*vec4(p,1.);o.world=world.xyz;o.normal=(car.model*vec4(n,0.)).xyz;
 o.wear_local=position;o.wear_original=color;o.geometry_normal=view_normal(o.normal);o.clip=camera.view_projection*world;o.depth=o.clip.w;return o;
}
fn ggx(f0:vec3<f32>,rough:f32,n:vec3<f32>,v:vec3<f32>,l:vec3<f32>)->vec3<f32>{
 let h=normalize(l+v);let nl=clamp(dot(n,l),0.,1.);let nv=clamp(dot(n,v),0.,1.);let nh=clamp(dot(n,h),0.,1.);let vh=clamp(dot(v,h),0.,1.);
 let a=rough*rough;let a2=a*a;let d=a2/(3.141592654*pow(1.-nh*nh*(1.-a2),2.));
 let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);return source_fresnel(f0,1.,vh)*(.5/max(gv+gl,1e-6))*d;
}
fn physical(c:vec3<f32>,n:vec3<f32>,v:vec3<f32>,world:vec3<f32>,code:f32,geometry_rough:f32)->vec3<f32>{
 let wet=weather.x;let enamel=code==1.;let metal=code==2.;let fabric=code==3.;let optic=code==5.;
 let r=select(select(select(select(.68,.20,optic),.91,fabric),.28,metal),mix(.34,.23,wet),enamel);
 let rough=min(max(r,.045)+geometry_rough,1.);let metallic=select(select(.015,.72,metal),.28,enamel);
 let cc=select(select(0.,.38,optic),.86,enamel);let ccrough=min(max(mix(.18,.12,wet),.045)+geometry_rough,1.);
 let dielectric=vec3(.04);let f0=mix(dielectric,c,metallic);let diffuse=c*(1.-metallic);let nv=clamp(dot(n,v),0.,1.);
 let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,nv),0.).rg;let radiance=light.radiance.xyz*cloud_at(world);
 let hemi=base_hemi(n,light.sky.xyz,light.ground.xyz);
 var out=source_direct_diffuse(n,v,light.sun.xyz,radiance,diffuse,dielectric,1.)+source_direct_specular(n,light.sun.xyz,radiance,ggx(f0,rough,n,v,light.sun.xyz),source_direct_compensation(fab,f0))+source_indirect_diffuse(hemi,diffuse,source_single_scatter(fab,dielectric,1.),source_multi_scatter(fab,dielectric,1.));
 // No environment radiance is fabricated. Only actual sun contributes to the
 // Source clearcoat direct lobe; environment/sky coat is added after physical().
 let coat=max(dot(n,light.sun.xyz),0.)*radiance*ggx(vec3(.04),ccrough,n,v,light.sun.xyz);
 out=out*(vec3(1.)-cc*source_fresnel(vec3(.04),1.,nv))+coat*cc;return out;
}
fn shade(i:Out,front:bool,glass:bool)->vec4<f32>{
 let n=normalize(select(-i.normal,i.normal,front));let v=normalize(camera.eye.xyz-i.world);
 let g=normalize(i.geometry_normal);let dxy=max(abs(dpdx(g)),abs(dpdy(g)));let geometry_rough=max(max(dxy.x,dxy.y),dxy.z);
 let plateuv=vec2(i.plate.x,1.-i.plate.y);let px=dpdx(plateuv);let py=dpdy(plateuv);let dx=dpdx(i.dial.xy);let dy=dpdy(i.dial.xy);
 var c=i.color;
 if(i.plate.x>=0.){c*=textureSampleGrad(registration,registration_sampler,plateuv,px,py).rgb;}
 if(!glass&&i.dial.z>13.5&&i.dial.z<15.5){
  var art=textureSampleGrad(instruments,instruments_sampler,i.dial.xy,dx,dy).rgb;
  if(i.dial.z<14.5){let p=vec2(i.dial.x*512.-256.,(1.-i.dial.y)*256.-78.);let angle=(clamp(i.surface.z-2.,0.,1.)*268.+136.)*(3.141592654/180.);let d=vec2(cos(angle),sin(angle));let needle=1.-smoothstep(.7,2.,length(p-d*clamp(dot(p,d),3.,51.)));art=mix(art,vec3(.71,.16,.063),needle);}else{art=mix(vec3(.014,.021,.025),art,step(1.5,i.surface.z));}
  c*=art;
 }else if(!glass&&i.dial.z>15.5&&i.dial.z<16.5){c*=textureSampleGrad(upholstery,upholstery_sampler,i.dial.xy,dx,dy).r*1.32+.35;}
 let hit=impact_finish(c,i.wear_local,i.impact,glass);c=hit.rgb;
 if(i.surface.x<-.5){c=vec3(.05,.05,.055);}
 let snow=smoothstep(.75,.95,n.y)*smoothstep(.1,.6,weather.y)*.6;c=mix(c,vec3(.8,.82,.86),snow);
 c*=mix(1.,.85,weather.x*smoothstep(.35,.9,n.y));
 c=source_car_wear(c,i.wear_local,i.world,i.wear_original,n,1.);
 // carCoat before the glass/paint branch (uniform control flow for its mips).
 let code=round(i.surface.y);
 let finish=select(select(select(select(i.coat,.085,code==6.),.065,code==4.),.018,code==3.),1.,glass);
 let lamp=source_lamp_base(i.world,n,true,false);
 let mirrored=finish*source_coach_reflection(car_coat(c,n,v,lamp,f32(i.car_area)),n,v,i.world,glass||code==1.,glass);
 var lit:vec3<f32>;var alpha=1.;
 if(glass){lit=base_lambert(c,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),cloud_at(i.world),1.)+base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(.22),45.,cloud_at(i.world));let code=round(i.surface.y);let cover=step(7.5,code);let rear=select(0.,.18,code==7.);let grazing=pow(1.-abs(dot(n,v)),3.);alpha=mix(.39+smoothstep(1.22,1.41,i.surface.w)*.15+rear,.085,cover)+grazing*mix(.32,.26,cover);}else{lit=physical(c,n,v,i.world,round(i.surface.y),geometry_rough);}
 lit+=i.color*max(i.surface.x,0.)*1.6+mirrored+c*source_lamp_diffuse(lamp,n);return formed_fog(vec4(lit,select(alpha,impact_alpha(alpha,hit.a),glass)),i.depth);
}
@fragment fn fs_opaque(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return shade(i,front,false);}
@fragment fn fs_glazing(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{let color=shade(i,front,true);if(i.glass_hidden!=0u){discard;}return color;}
